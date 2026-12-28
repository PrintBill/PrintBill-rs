//! Folder structure of PrintBill. The program lives in Program Files; the
//! writable data lives in the user profile, like a normal Windows app.

use std::path::{Path, PathBuf};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Data folder of PrintBill 1.x and 2.0.0. It is copied once to the new
/// location and then left in place as a safety copy.
pub const LEGACY_DIR: &str = r"C:\PrintBill";

/// Written after a successful migration. A removed database must never
/// trigger a new copy from the old folder, or deleted prints would return.
pub const MIGRATION_MARKER: &str = ".printbill_migrated";

/// Written by the app and by the installer to mark a real installation.
pub const INSTALL_MARKER: &str = ".printbill_installed";

pub fn data_dir() -> PathBuf {
    if let Ok(value) = std::env::var("PRINTBILL_DATA_DIR") {
        if !value.trim().is_empty() {
            return PathBuf::from(value.trim());
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local).join("PrintBill");
    }
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        return PathBuf::from(profile)
            .join("AppData")
            .join("Local")
            .join("PrintBill");
    }
    PathBuf::from(LEGACY_DIR)
}

pub struct Paths {
    pub base: PathBuf,
}

impl Paths {
    pub fn new() -> Self {
        Self { base: data_dir() }
    }

    /// Use the normal data folder. If it is empty and the old `C:\PrintBill`
    /// folder has a database, copy the old data there first. If the copy fails,
    /// keep using the old folder so that no data is lost.
    pub fn with_migration() -> Self {
        let mut paths = Self::new();
        if std::env::var_os("PRINTBILL_DATA_DIR").is_some() {
            return paths;
        }
        let legacy = PathBuf::from(LEGACY_DIR);
        if paths.base == legacy {
            return paths;
        }
        let marker = paths.base.join(MIGRATION_MARKER);
        if marker.exists() {
            return paths;
        }
        if paths.db_file().exists() {
            // The database is already in the new folder.
            let _ = std::fs::write(&marker, b"1");
            return paths;
        }
        if paths.incoming().exists() || paths.processed().exists() || paths.archive().exists() {
            // The data folder is in use, but the database was removed on
            // purpose. Do not copy the old data back.
            let _ = std::fs::write(&marker, b"1");
            return paths;
        }
        if !legacy.join("Database").join("printbill.db").exists() {
            return paths;
        }
        match migrate_from(&legacy, &paths.base) {
            Ok(()) => {
                let _ = std::fs::write(&marker, b"1");
            }
            Err(error) => {
                eprintln!(
                    "Gegevens verplaatsen naar {} mislukt: {error}. C:\\PrintBill blijft in gebruik.",
                    paths.base.display()
                );
                paths.base = legacy;
            }
        }
        paths
    }

    /// True when the data folder already holds user files but the database is
    /// missing. Starting with a new empty database would hide those files, so
    /// the app refuses to start and leaves everything untouched.
    pub fn has_user_data_without_database(&self) -> bool {
        if self.db_file().exists() {
            return false;
        }
        [
            self.incoming(),
            self.processed(),
            self.invoices(),
            self.archive(),
            self.backups(),
        ]
        .iter()
        .any(|folder| folder_has_files(folder))
    }

    pub fn incoming(&self) -> PathBuf {
        self.base.join("Incoming")
    }

    pub fn processed(&self) -> PathBuf {
        self.base.join("Processed")
    }

    pub fn invoices(&self) -> PathBuf {
        self.base.join("Invoices")
    }

    pub fn archive(&self) -> PathBuf {
        self.base.join("Archive")
    }

    pub fn thumbnails(&self) -> PathBuf {
        self.archive().join("Thumbnails")
    }

    pub fn database_dir(&self) -> PathBuf {
        self.base.join("Database")
    }

    pub fn logs(&self) -> PathBuf {
        self.base.join("Logs")
    }

    /// Captured Bambu Studio slices that still have to be imported.
    pub fn queue(&self) -> PathBuf {
        self.base.join("Queue")
    }

    pub fn backups(&self) -> PathBuf {
        self.base.join("Backups")
    }

    pub fn db_file(&self) -> PathBuf {
        self.database_dir().join("printbill.db")
    }

    pub fn folders(&self) -> Vec<PathBuf> {
        vec![
            self.incoming(),
            self.processed(),
            self.invoices(),
            self.archive(),
            self.thumbnails(),
            self.database_dir(),
            self.logs(),
            self.backups(),
            self.queue(),
        ]
    }

    pub fn ensure(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.base)?;
        for folder in self.folders() {
            std::fs::create_dir_all(folder)?;
        }
        let probe = self.base.join(".printbill_write_test");
        std::fs::write(&probe, b"ok")?;
        let _ = std::fs::remove_file(probe);
        let _ = std::fs::write(self.base.join(INSTALL_MARKER), b"1");
        Ok(())
    }

    /// Append a short line to Logs/app.log. Logging must never break the app.
    pub fn log_line(&self, message: &str) {
        use std::io::Write;
        let _ = std::fs::create_dir_all(self.logs());
        let path = self.logs().join("app.log");
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(
                file,
                "{} {}",
                chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
                message
            );
        }
    }

    pub fn is_inside(&self, path: &Path) -> bool {
        let base = self.base.canonicalize().unwrap_or_else(|_| self.base.clone());
        let target = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        target.starts_with(base)
    }
}

fn folder_has_files(path: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(path) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let path = entry.path();
        if path.is_dir() {
            folder_has_files(&path)
        } else {
            true
        }
    })
}

fn migrate_from(from: &Path, to: &Path) -> std::io::Result<()> {
    let parent = to
        .parent()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "Geen bovenliggende map"))?;
    std::fs::create_dir_all(parent)?;
    let staging = parent.join("PrintBill.migrating");
    let _ = std::fs::remove_dir_all(&staging);
    copy_tree(from, &staging)?;
    if to.exists() {
        // A folder without a database can hold an empty structure or a log.
        // Merge the old data into it instead of failing the migration.
        copy_tree(&staging, to)?;
        std::fs::remove_dir_all(&staging)?;
    } else {
        std::fs::rename(&staging, to)?;
    }
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == ".printbill_write_test" {
            continue;
        }
        let source = entry.path();
        let target = to.join(&name);
        if entry.file_type()?.is_dir() {
            copy_tree(&source, &target)?;
        } else {
            std::fs::copy(&source, &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_database_with_user_files_is_detected() {
        let base = std::env::temp_dir().join(format!("printbill-paths-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let paths = Paths { base: base.clone() };
        std::fs::create_dir_all(paths.processed()).unwrap();
        std::fs::create_dir_all(paths.incoming()).unwrap();
        assert!(!paths.has_user_data_without_database());

        std::fs::write(paths.processed().join("print.3mf"), b"data").unwrap();
        assert!(paths.has_user_data_without_database());

        std::fs::create_dir_all(paths.database_dir()).unwrap();
        std::fs::write(paths.db_file(), b"database").unwrap();
        assert!(!paths.has_user_data_without_database());
        let _ = std::fs::remove_dir_all(&base);
    }
}
