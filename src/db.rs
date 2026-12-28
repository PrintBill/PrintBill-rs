//! SQLite storage. The schema and the numbering are compatible with PrintBill
//! 1.5, so an existing database keeps working.

use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{Datelike, Local};
use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::models::*;

pub type DbResult<T> = Result<T, String>;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS filament_profiles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    brand TEXT NOT NULL DEFAULT '',
    material TEXT NOT NULL DEFAULT '',
    color_hex TEXT NOT NULL DEFAULT '#808080',
    purchase_price_cents INTEGER NOT NULL DEFAULT 0,
    roll_weight_g REAL NOT NULL DEFAULT 1000,
    remaining_g REAL,
    tray_info_idx TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    filament_id TEXT NOT NULL DEFAULT '',
    price_set INTEGER NOT NULL DEFAULT 0,
    auto_created INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_filament_tray ON filament_profiles(tray_info_idx);

CREATE TABLE IF NOT EXISTS projects (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    school TEXT NOT NULL DEFAULT '',
    class_name TEXT NOT NULL DEFAULT '',
    project_number TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '',
    project_date TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS invoices (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    document_number TEXT NOT NULL UNIQUE,
    invoice_type TEXT NOT NULL DEFAULT 'single',
    pdf_layout TEXT NOT NULL DEFAULT 'multi_page',
    created_at TEXT NOT NULL,
    user_name TEXT NOT NULL DEFAULT '',
    school TEXT NOT NULL DEFAULT '',
    class_name TEXT NOT NULL DEFAULT '',
    customer_type TEXT NOT NULL DEFAULT '',
    customer_company_name TEXT NOT NULL DEFAULT '',
    customer_first_name TEXT NOT NULL DEFAULT '',
    customer_last_name TEXT NOT NULL DEFAULT '',
    customer_address TEXT NOT NULL DEFAULT '',
    customer_postal_code TEXT NOT NULL DEFAULT '',
    customer_city TEXT NOT NULL DEFAULT '',
    customer_country TEXT NOT NULL DEFAULT '',
    project_id INTEGER REFERENCES projects(id) ON DELETE SET NULL,
    project_name TEXT NOT NULL DEFAULT '',
    print_count INTEGER NOT NULL DEFAULT 0,
    total_grams REAL NOT NULL DEFAULT 0,
    total_time_seconds INTEGER NOT NULL DEFAULT 0,
    material_cost_cents INTEGER NOT NULL DEFAULT 0,
    energy_cost_cents INTEGER NOT NULL DEFAULT 0,
    machine_cost_cents INTEGER NOT NULL DEFAULT 0,
    extra_cost_cents INTEGER NOT NULL DEFAULT 0,
    total_cents INTEGER NOT NULL DEFAULT 0,
    pdf_path TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    include_material INTEGER NOT NULL DEFAULT 1,
    include_electricity INTEGER NOT NULL DEFAULT 0,
    include_machine INTEGER NOT NULL DEFAULT 0,
    include_extra INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'definitief',
    updated_at TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS prints (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    imported_at TEXT NOT NULL,
    printer_model TEXT NOT NULL DEFAULT '',
    file_path TEXT NOT NULL DEFAULT '',
    file_hash TEXT NOT NULL,
    plate_count INTEGER NOT NULL DEFAULT 1,
    quantity INTEGER NOT NULL DEFAULT 1,
    print_time_seconds INTEGER NOT NULL DEFAULT 0,
    thumbnail_path TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'new',
    project_id INTEGER REFERENCES projects(id) ON DELETE SET NULL,
    notes TEXT NOT NULL DEFAULT '',
    source_type TEXT NOT NULL DEFAULT 'sliced',
    slicer_version TEXT NOT NULL DEFAULT '',
    material_cost_cents INTEGER NOT NULL DEFAULT 0,
    energy_cost_cents INTEGER NOT NULL DEFAULT 0,
    machine_cost_cents INTEGER NOT NULL DEFAULT 0,
    extra_cost_cents INTEGER NOT NULL DEFAULT 0,
    extra_cost_description TEXT NOT NULL DEFAULT '',
    total_cost_cents INTEGER NOT NULL DEFAULT 0,
    energy_kwh REAL NOT NULL DEFAULT 0,
    electricity_price_cents_per_kwh INTEGER NOT NULL DEFAULT 0,
    printer_power_watts INTEGER NOT NULL DEFAULT 0,
    machine_rate_cents_per_hour INTEGER NOT NULL DEFAULT 0,
    invoice_id INTEGER REFERENCES invoices(id) ON DELETE SET NULL,
    paid_at TEXT,
    selected_from_status TEXT NOT NULL DEFAULT '',
    warnings_json TEXT NOT NULL DEFAULT '[]',
    metadata_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_prints_status ON prints(status);
CREATE INDEX IF NOT EXISTS idx_prints_date ON prints(imported_at);
CREATE INDEX IF NOT EXISTS idx_prints_project ON prints(project_id);
CREATE INDEX IF NOT EXISTS idx_prints_hash ON prints(file_hash);

CREATE TABLE IF NOT EXISTS print_filaments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    print_id INTEGER NOT NULL REFERENCES prints(id) ON DELETE CASCADE,
    profile_id INTEGER REFERENCES filament_profiles(id) ON DELETE SET NULL,
    name TEXT NOT NULL DEFAULT '',
    filament_type TEXT NOT NULL DEFAULT '',
    brand TEXT NOT NULL DEFAULT '',
    color_hex TEXT NOT NULL DEFAULT '#808080',
    grams REAL NOT NULL DEFAULT 0,
    meters REAL NOT NULL DEFAULT 0,
    price_per_kg_cents INTEGER NOT NULL DEFAULT 0,
    material_cost_cents INTEGER NOT NULL DEFAULT 0,
    tray_info_idx TEXT NOT NULL DEFAULT '',
    filament_id TEXT NOT NULL DEFAULT '',
    profile_name TEXT NOT NULL DEFAULT '',
    ams_info TEXT NOT NULL DEFAULT '',
    price_set INTEGER NOT NULL DEFAULT 1,
    position INTEGER NOT NULL DEFAULT 1,
    linked_manually INTEGER NOT NULL DEFAULT 0,
    raw_json TEXT NOT NULL DEFAULT '{}'
);
CREATE INDEX IF NOT EXISTS idx_print_filaments_print ON print_filaments(print_id);

CREATE TABLE IF NOT EXISTS invoice_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    invoice_id INTEGER NOT NULL REFERENCES invoices(id) ON DELETE CASCADE,
    print_id INTEGER REFERENCES prints(id) ON DELETE SET NULL,
    position INTEGER NOT NULL DEFAULT 1,
    quantity INTEGER NOT NULL DEFAULT 1,
    print_name TEXT NOT NULL DEFAULT '',
    project_name TEXT NOT NULL DEFAULT '',
    printer_model TEXT NOT NULL DEFAULT '',
    filament_summary TEXT NOT NULL DEFAULT '',
    filaments_json TEXT NOT NULL DEFAULT '[]',
    total_grams REAL NOT NULL DEFAULT 0,
    print_time_seconds INTEGER NOT NULL DEFAULT 0,
    material_cost_cents INTEGER NOT NULL DEFAULT 0,
    energy_cost_cents INTEGER NOT NULL DEFAULT 0,
    machine_cost_cents INTEGER NOT NULL DEFAULT 0,
    extra_cost_cents INTEGER NOT NULL DEFAULT 0,
    total_cents INTEGER NOT NULL DEFAULT 0,
    thumbnail_path TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS idx_invoice_items_invoice ON invoice_items(invoice_id);

CREATE TABLE IF NOT EXISTS document_counters (
    prefix TEXT NOT NULL,
    year INTEGER NOT NULL,
    last_number INTEGER NOT NULL,
    PRIMARY KEY (prefix, year)
);

CREATE TABLE IF NOT EXISTS import_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    created_at TEXT NOT NULL,
    file_name TEXT NOT NULL DEFAULT '',
    file_hash TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL,
    message TEXT NOT NULL DEFAULT '',
    print_id INTEGER REFERENCES prints(id) ON DELETE SET NULL
);
CREATE INDEX IF NOT EXISTS idx_import_events_date ON import_events(created_at);

CREATE TABLE IF NOT EXISTS invoice_versions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    invoice_id INTEGER NOT NULL REFERENCES invoices(id) ON DELETE CASCADE,
    pdf_path TEXT NOT NULL DEFAULT '',
    label TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_invoice_versions_invoice ON invoice_versions(invoice_id);
"#;

const PRINT_SELECT: &str = r#"
SELECT p.*, pr.name AS project_name, i.document_number AS invoice_number,
       (SELECT GROUP_CONCAT(DISTINCT pf.filament_type)
          FROM print_filaments pf WHERE pf.print_id = p.id) AS materials,
       (SELECT COALESCE(SUM(pf.grams), 0)
          FROM print_filaments pf WHERE pf.print_id = p.id) AS total_grams
FROM prints p
LEFT JOIN projects pr ON pr.id = p.project_id
LEFT JOIN invoices i ON i.id = p.invoice_id
"#;

#[derive(Clone, Debug, Default)]
pub struct PrintFilters {
    pub search: String,
    pub material: String,
    pub project_id: Option<i64>,
    pub status: String,
    pub limit: Option<i64>,
}

pub struct Db {
    pub conn: Connection,
    pub path: PathBuf,
}

impl Db {
    pub fn open(path: &Path) -> DbResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("Map aanmaken mislukt: {e}"))?;
        }
        let conn = Connection::open(path).map_err(|e| format!("Database openen mislukt: {e}"))?;
        let _: String = conn
            .query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))
            .unwrap_or_else(|_| "wal".to_string());
        conn.busy_timeout(Duration::from_secs(30))
            .map_err(|e| format!("Database instellen mislukt: {e}"))?;
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA synchronous = NORMAL;")
            .map_err(|e| format!("Database instellen mislukt: {e}"))?;
        let db = Self { conn, path: path.to_path_buf() };
        db.initialize()?;
        Ok(db)
    }

    /// Flush the write-ahead log so a later installer or restart sees every
    /// committed setting, print and statement.
    pub fn checkpoint(&self) -> DbResult<()> {
        self.conn
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
            .map_err(|e| format!("Database opslaan mislukt: {e}"))
    }

    fn initialize(&self) -> DbResult<()> {
        let version: i64 = self
            .conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap_or(0);
        if version > crate::db_more::SCHEMA_VERSION {
            return Err("De database is gemaakt met een nieuwere versie van PrintBill.".to_string());
        }
        // The app and the companion open the database often; an up-to-date
        // schema needs no work and no write lock.
        if version == crate::db_more::SCHEMA_VERSION {
            return Ok(());
        }
        self.conn
            .execute_batch(SCHEMA)
            .map_err(|e| format!("Database initialiseren mislukt: {e}"))?;

        let additions: [(&str, &str, &str); 23] = [
            ("filament_profiles", "filament_id", "TEXT NOT NULL DEFAULT ''"),
            ("filament_profiles", "price_set", "INTEGER NOT NULL DEFAULT 0"),
            ("filament_profiles", "auto_created", "INTEGER NOT NULL DEFAULT 0"),
            ("print_filaments", "filament_id", "TEXT NOT NULL DEFAULT ''"),
            ("print_filaments", "profile_name", "TEXT NOT NULL DEFAULT ''"),
            ("print_filaments", "ams_info", "TEXT NOT NULL DEFAULT ''"),
            ("print_filaments", "price_set", "INTEGER NOT NULL DEFAULT 1"),
            ("invoices", "include_material", "INTEGER NOT NULL DEFAULT 1"),
            ("invoices", "include_electricity", "INTEGER NOT NULL DEFAULT 1"),
            ("invoices", "include_machine", "INTEGER NOT NULL DEFAULT 1"),
            ("invoices", "include_extra", "INTEGER NOT NULL DEFAULT 1"),
            ("invoices", "status", "TEXT NOT NULL DEFAULT 'definitief'"),
            ("invoices", "updated_at", "TEXT NOT NULL DEFAULT ''"),
            ("invoices", "pdf_layout", "TEXT NOT NULL DEFAULT 'multi_page'"),
            ("invoices", "customer_type", "TEXT NOT NULL DEFAULT ''"),
            ("invoices", "customer_company_name", "TEXT NOT NULL DEFAULT ''"),
            ("invoices", "customer_first_name", "TEXT NOT NULL DEFAULT ''"),
            ("invoices", "customer_last_name", "TEXT NOT NULL DEFAULT ''"),
            ("invoices", "customer_address", "TEXT NOT NULL DEFAULT ''"),
            ("invoices", "customer_postal_code", "TEXT NOT NULL DEFAULT ''"),
            ("invoices", "customer_city", "TEXT NOT NULL DEFAULT ''"),
            ("invoices", "customer_country", "TEXT NOT NULL DEFAULT ''"),
            ("prints", "selected_from_status", "TEXT NOT NULL DEFAULT ''"),
        ];
        for (table, column, definition) in additions {
            self.ensure_column(table, column, definition)?;
        }
        self.ensure_column("prints", "quantity", "INTEGER NOT NULL DEFAULT 1")?;
        self.ensure_column("invoice_items", "quantity", "INTEGER NOT NULL DEFAULT 1")?;

        if version < 2 {
            self.conn.execute_batch(
                "UPDATE filament_profiles SET price_set = 1 WHERE purchase_price_cents > 0;
                 UPDATE filament_profiles SET filament_id = tray_info_idx
                   WHERE filament_id = '' AND tray_info_idx <> '';
                 UPDATE print_filaments SET price_set = CASE WHEN price_per_kg_cents > 0 THEN 1 ELSE 0 END;
                 UPDATE print_filaments SET filament_id = tray_info_idx
                   WHERE filament_id = '' AND tray_info_idx <> '';",
            ).ok();
        }
        self.upgrade_print_hashes()?;

        self.conn
            .execute_batch("PRAGMA user_version = 8")
            .map_err(|e| format!("Database bijwerken mislukt: {e}"))?;
        crate::db_more::migrate(self)?;
        Ok(())
    }

    /// PrintBill 2.0.1 and older had a UNIQUE constraint on the file hash.
    /// That blocked a second print of the same file. Rebuild the table so the
    /// same 3MF file can be imported again as a new print.
    fn upgrade_print_hashes(&self) -> DbResult<()> {
        let unique: bool = self
            .conn
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type='table' AND name='prints'",
                [],
                |row| row.get::<_, String>(0),
            )
            .map(|sql| sql.to_uppercase().contains("FILE_HASH TEXT NOT NULL UNIQUE"))
            .unwrap_or(false);
        if !unique {
            return Ok(());
        }
        self.conn
            .execute_batch(
                r#"
PRAGMA foreign_keys = OFF;
PRAGMA legacy_alter_table = ON;
BEGIN;
ALTER TABLE prints RENAME TO prints_legacy;
CREATE TABLE prints (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    imported_at TEXT NOT NULL,
    printer_model TEXT NOT NULL DEFAULT '',
    file_path TEXT NOT NULL DEFAULT '',
    file_hash TEXT NOT NULL,
    plate_count INTEGER NOT NULL DEFAULT 1,
    quantity INTEGER NOT NULL DEFAULT 1,
    print_time_seconds INTEGER NOT NULL DEFAULT 0,
    thumbnail_path TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'new',
    project_id INTEGER REFERENCES projects(id) ON DELETE SET NULL,
    notes TEXT NOT NULL DEFAULT '',
    source_type TEXT NOT NULL DEFAULT 'sliced',
    slicer_version TEXT NOT NULL DEFAULT '',
    material_cost_cents INTEGER NOT NULL DEFAULT 0,
    energy_cost_cents INTEGER NOT NULL DEFAULT 0,
    machine_cost_cents INTEGER NOT NULL DEFAULT 0,
    extra_cost_cents INTEGER NOT NULL DEFAULT 0,
    extra_cost_description TEXT NOT NULL DEFAULT '',
    total_cost_cents INTEGER NOT NULL DEFAULT 0,
    energy_kwh REAL NOT NULL DEFAULT 0,
    electricity_price_cents_per_kwh INTEGER NOT NULL DEFAULT 0,
    printer_power_watts INTEGER NOT NULL DEFAULT 0,
    machine_rate_cents_per_hour INTEGER NOT NULL DEFAULT 0,
    invoice_id INTEGER REFERENCES invoices(id) ON DELETE SET NULL,
    paid_at TEXT,
    selected_from_status TEXT NOT NULL DEFAULT '',
    warnings_json TEXT NOT NULL DEFAULT '[]',
    metadata_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
INSERT INTO prints (id, name, imported_at, printer_model, file_path, file_hash, plate_count,
    quantity, print_time_seconds, thumbnail_path, status, project_id, notes, source_type,
    slicer_version, material_cost_cents, energy_cost_cents, machine_cost_cents, extra_cost_cents,
    extra_cost_description, total_cost_cents, energy_kwh, electricity_price_cents_per_kwh,
    printer_power_watts, machine_rate_cents_per_hour, invoice_id, paid_at, selected_from_status,
    warnings_json, metadata_json, created_at, updated_at)
SELECT id, name, imported_at, printer_model, file_path, file_hash, plate_count,
    COALESCE(quantity, 1), print_time_seconds, thumbnail_path, status, project_id, notes, source_type,
    slicer_version, material_cost_cents, energy_cost_cents, machine_cost_cents, extra_cost_cents,
    extra_cost_description, total_cost_cents, energy_kwh, electricity_price_cents_per_kwh,
    printer_power_watts, machine_rate_cents_per_hour, invoice_id, paid_at,
    COALESCE(selected_from_status, ''), warnings_json, metadata_json, created_at, updated_at
FROM prints_legacy;
DROP TABLE prints_legacy;
CREATE INDEX IF NOT EXISTS idx_prints_status ON prints(status);
CREATE INDEX IF NOT EXISTS idx_prints_date ON prints(imported_at);
CREATE INDEX IF NOT EXISTS idx_prints_project ON prints(project_id);
CREATE INDEX IF NOT EXISTS idx_prints_hash ON prints(file_hash);
COMMIT;
PRAGMA legacy_alter_table = OFF;
PRAGMA foreign_keys = ON;
"#,
            )
            .map_err(|e| format!("Database bijwerken mislukt: {e}"))?;
        Ok(())
    }

    fn ensure_column(&self, table: &str, column: &str, definition: &str) -> DbResult<()> {
        let exists: bool = self
            .conn
            .prepare(&format!("PRAGMA table_info({table})"))
            .and_then(|mut stmt| {
                let rows = stmt.query_map([], |row| row.get::<_, String>(1))?;
                let mut found = false;
                for name in rows.flatten() {
                    if name == column {
                        found = true;
                    }
                }
                Ok(found)
            })
            .unwrap_or(false);
        if !exists {
            self.conn
                .execute(&format!("ALTER TABLE {table} ADD COLUMN {column} {definition}"), [])
                .map_err(|e| format!("Kolom {column} toevoegen mislukt: {e}"))?;
        }
        Ok(())
    }

    // -- settings ----------------------------------------------------
    pub fn all_settings(&self) -> std::collections::HashMap<String, String> {
        let mut map = std::collections::HashMap::new();
        if let Ok(mut stmt) = self.conn.prepare("SELECT key, value FROM settings") {
            if let Ok(rows) = stmt.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            }) {
                for row in rows.flatten() {
                    map.insert(row.0, row.1);
                }
            }
        }
        map
    }

    /// Remove all PrintBill data from the database: prints, projects,
    /// filaments, statements, counters, import log and settings. Files on disk
    /// such as PDFs and backups stay in place.
    pub fn reset_all(&self) -> DbResult<()> {
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        for table in [
            "filament_stock_usage",
            "filament_purchases",
            "custom_costs",
            "order_items",
            "orders",
            "quote_items",
            "quotes",
            "clients",
            "printers",
            "electricity_profiles",
            "print_filaments",
            "invoice_items",
            "invoice_versions",
            "prints",
            "invoices",
            "projects",
            "filament_profiles",
            "document_counters",
            "import_events",
            "slice_jobs",
            "settings",
        ] {
            tx.execute(&format!("DELETE FROM {table}"), [])
                .map_err(|e| format!("Tabel {table} legen mislukt: {e}"))?;
        }
        let _ = tx.execute("DELETE FROM sqlite_sequence", []);
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn set_settings(&self, values: &[(String, String)]) -> Result<(), String> {
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        for (key, value) in values {
            tx.execute(
                "INSERT INTO settings(key, value) VALUES(?, ?)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())
    }

    /// Move stored absolute paths from an old data folder to the new one.
    pub fn rebase_paths(&self, old_root: &str, new_root: &str) -> DbResult<()> {
        let old = old_root.trim_end_matches(|c| c == '\\' || c == '/');
        let new = new_root.trim_end_matches(|c| c == '\\' || c == '/');
        if old.is_empty() || new.is_empty() || old.eq_ignore_ascii_case(new) {
            return Ok(());
        }
        let columns = [
            ("prints", "thumbnail_path"),
            ("prints", "file_path"),
            ("invoices", "pdf_path"),
            ("invoice_items", "thumbnail_path"),
            ("invoice_versions", "pdf_path"),
        ];
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        for (table, column) in columns {
            tx.execute(
                &format!(
                    "UPDATE {table} SET {column} = ?2 || substr({column}, length(?1) + 1)
                     WHERE substr({column}, 1, length(?1)) = ?1"
                ),
                params![old, new],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.execute(
            "UPDATE settings SET value = ?2 || substr(value, length(?1) + 1)
             WHERE substr(value, 1, length(?1)) = ?1",
            params![old, new],
        )
        .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())
    }

    // -- filament profiles -------------------------------------------
    pub fn list_filaments(&self, search: &str) -> Vec<FilamentProfile> {
        let mut sql = "SELECT * FROM filament_profiles".to_string();
        let like = format!("%{}%", search.trim());
        let mut params: Vec<String> = Vec::new();
        if !search.trim().is_empty() {
            sql.push_str(
                " WHERE name LIKE ?1 OR brand LIKE ?1 OR material LIKE ?1 OR color_hex LIKE ?1
                  OR filament_id LIKE ?1 OR tray_info_idx LIKE ?1",
            );
            params.push(like);
        }
        sql.push_str(" ORDER BY brand COLLATE NOCASE, material COLLATE NOCASE, name COLLATE NOCASE");
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(&sql) {
            if let Ok(rows) = stmt.query_map(rusqlite::params_from_iter(params.iter()), row_to_profile) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    pub fn get_filament(&self, id: i64) -> Option<FilamentProfile> {
        self.conn
            .query_row("SELECT * FROM filament_profiles WHERE id = ?1", [id], row_to_profile)
            .optional()
            .ok()
            .flatten()
    }

    pub fn add_filament(&self, profile: &FilamentProfile) -> DbResult<i64> {
        let stamp = crate::format::now_iso();
        self.conn
            .execute(
                "INSERT INTO filament_profiles(name, brand, material, color_hex, purchase_price_cents,
                 roll_weight_g, remaining_g, tray_info_idx, notes, filament_id, price_set, auto_created,
                 status, purchase_date, created_at, updated_at) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                params![
                    profile.name.trim(),
                    profile.brand.trim(),
                    profile.material.trim().to_uppercase(),
                    profile.color_hex,
                    profile.purchase_price_cents,
                    profile.roll_weight_g,
                    profile.remaining_g,
                    profile.tray_info_idx.trim(),
                    profile.notes,
                    if profile.filament_id.trim().is_empty() {
                        profile.tray_info_idx.trim().to_string()
                    } else {
                        profile.filament_id.trim().to_string()
                    },
                    if profile.price_set || profile.purchase_price_cents > 0 { 1 } else { 0 },
                    if profile.auto_created { 1 } else { 0 },
                    if profile.status.trim().is_empty() { "active" } else { profile.status.trim() },
                    profile.purchase_date.trim(),
                    stamp,
                    stamp
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn update_filament(&self, profile: &FilamentProfile) -> DbResult<()> {
        let Some(id) = profile.id else {
            return Err("Filamentprofiel heeft geen id.".to_string());
        };
        self.conn
            .execute(
                "UPDATE filament_profiles SET name=?, brand=?, material=?, color_hex=?,
                 purchase_price_cents=?, roll_weight_g=?, remaining_g=?, tray_info_idx=?, notes=?,
                 filament_id=?, price_set=?, auto_created=?, status=?, purchase_date=?, updated_at=? WHERE id=?",
                params![
                    profile.name.trim(),
                    profile.brand.trim(),
                    profile.material.trim().to_uppercase(),
                    profile.color_hex,
                    profile.purchase_price_cents,
                    profile.roll_weight_g,
                    profile.remaining_g,
                    profile.tray_info_idx.trim(),
                    profile.notes,
                    if profile.filament_id.trim().is_empty() {
                        profile.tray_info_idx.trim().to_string()
                    } else {
                        profile.filament_id.trim().to_string()
                    },
                    if profile.price_set || profile.purchase_price_cents > 0 { 1 } else { 0 },
                    if profile.auto_created { 1 } else { 0 },
                    if profile.status.trim().is_empty() { "active" } else { profile.status.trim() },
                    profile.purchase_date.trim(),
                    crate::format::now_iso(),
                    id
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_filament(&self, id: i64) -> DbResult<()> {
        self.conn
            .execute("DELETE FROM filament_profiles WHERE id = ?1", [id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn find_filament_by_tray(&self, tray: &str, color: &str, material: &str) -> Option<FilamentProfile> {
        if tray.trim().is_empty() {
            return None;
        }
        let color = normalize_color(color);
        let mut sql = "SELECT * FROM filament_profiles WHERE (lower(tray_info_idx)=lower(?1) OR lower(filament_id)=lower(?1))".to_string();
        let mut values: Vec<&dyn rusqlite::ToSql> = vec![&tray];
        if !material.trim().is_empty() {
            sql.push_str(" AND lower(material)=lower(?)");
            values.push(&material);
        }
        // The colour is part of the filament identity. A different colour is a
        // different filament and must get its own profile and price popup.
        sql.push_str(" AND upper(color_hex)=upper(?)");
        values.push(&color);
        sql.push_str(" ORDER BY id LIMIT 1");
        let mut stmt = self.conn.prepare(&sql).ok()?;
        stmt.query_row(rusqlite::params_from_iter(values), row_to_profile).optional().ok().flatten()
    }

    pub fn find_filament_by_attributes(&self, material: &str, color: &str, brand: &str) -> Option<FilamentProfile> {
        if material.trim().is_empty() {
            return None;
        }
        let color = normalize_color(color);
        let mut sql = "SELECT * FROM filament_profiles WHERE lower(material)=lower(?1) AND upper(color_hex)=upper(?2)".to_string();
        if !brand.trim().is_empty() {
            sql.push_str(" AND lower(brand)=lower(?3)");
        }
        sql.push_str(" ORDER BY id LIMIT 1");
        let mut stmt = self.conn.prepare(&sql).ok()?;
        let mut values: Vec<&dyn rusqlite::ToSql> = vec![&material, &color];
        if !brand.trim().is_empty() {
            values.push(&brand);
        }
        stmt.query_row(rusqlite::params_from_iter(values), row_to_profile).optional().ok().flatten()
    }

    pub fn find_filament_for_import(
        &self,
        tray: &str,
        material: &str,
        color: &str,
        brand: &str,
        name: &str,
    ) -> Option<FilamentProfile> {
        let color = normalize_color(color);
        if let Some(profile) = self.find_filament_by_tray(tray, &color, material) {
            return Some(profile);
        }
        if !material.trim().is_empty() {
            if let Some(profile) = self.find_filament_by_attributes(material, &color, brand) {
                return Some(profile);
            }
        }
        if !brand.trim().is_empty() && !name.trim().is_empty() {
            let sql = "SELECT * FROM filament_profiles WHERE lower(brand)=lower(?1) AND lower(name)=lower(?2) AND upper(color_hex)=upper(?3) ORDER BY id LIMIT 1";
            if let Ok(mut stmt) = self.conn.prepare(sql) {
                if let Ok(Some(profile)) = stmt
                    .query_row(params![brand, name, color], row_to_profile)
                    .optional()
                {
                    return Some(profile);
                }
            }
        }
        None
    }

    // -- prints ------------------------------------------------------
    pub fn has_file_hash(&self, hash: &str) -> bool {
        self.conn
            .query_row("SELECT 1 FROM prints WHERE file_hash = ?1", [hash], |r| r.get::<_, i64>(0))
            .optional()
            .ok()
            .flatten()
            .is_some()
    }

    pub fn has_imported_hash(&self, hash: &str) -> bool {
        if hash.is_empty() {
            return false;
        }
        self.conn
            .query_row(
                "SELECT 1 FROM import_events WHERE file_hash = ?1 AND status = 'imported' LIMIT 1",
                [hash],
                |r| r.get::<_, i64>(0),
            )
            .optional()
            .ok()
            .flatten()
            .is_some()
    }

    pub fn insert_print(&self, job: &PrintJob, filaments: &[FilamentUsage]) -> DbResult<i64> {
        let stamp = crate::format::now_iso();
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO prints(name, imported_at, printer_model, file_path, file_hash, plate_count,
             quantity, print_time_seconds, thumbnail_path, status, project_id, notes, source_type,
             slicer_version, material_cost_cents, energy_cost_cents, machine_cost_cents, extra_cost_cents,
             extra_cost_description, total_cost_cents, energy_kwh, electricity_price_cents_per_kwh,
             printer_power_watts, machine_rate_cents_per_hour, invoice_id, paid_at, warnings_json,
             metadata_json, created_at, updated_at, printer_id, electricity_profile_id, custom_cost_cents)
             VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            params![
                if job.name.trim().is_empty() { "Naamloze print" } else { job.name.trim() },
                if job.imported_at.is_empty() { stamp.clone() } else { job.imported_at.clone() },
                job.printer_model,
                job.file_path,
                job.file_hash,
                job.plate_count.max(1),
                job.quantity.max(1),
                job.print_time_seconds,
                job.thumbnail_path,
                job.status,
                job.project_id,
                job.notes,
                job.source_type,
                job.slicer_version,
                job.material_cost_cents,
                job.energy_cost_cents,
                job.machine_cost_cents,
                job.extra_cost_cents,
                job.extra_cost_description,
                job.total_cost_cents,
                job.energy_kwh,
                job.electricity_price_cents_per_kwh,
                job.printer_power_watts,
                job.machine_rate_cents_per_hour,
                job.invoice_id,
                if job.paid_at.is_empty() { None } else { Some(job.paid_at.clone()) },
                serde_json::to_string(&job.warnings).unwrap_or_else(|_| "[]".to_string()),
                serde_json::to_string(&job.metadata).unwrap_or_else(|_| "{}".to_string()),
                stamp,
                stamp,
                job.printer_id,
                job.electricity_profile_id,
                job.custom_cost_cents.max(0)
            ],
        )
        .map_err(|e| {
            if e.to_string().to_uppercase().contains("UNIQUE") {
                "Dit bestand is al eerder geïmporteerd.".to_string()
            } else {
                format!("De print kon niet worden opgeslagen: {e}")
            }
        })?;
        let id = tx.last_insert_rowid();
        insert_filament_rows(&tx, id, filaments)?;
        tx.commit().map_err(|e| e.to_string())?;
        let _ = self.reconcile_print_stock(id);
        Ok(id)
    }

    pub fn save_print(&self, job: &PrintJob, filaments: &[FilamentUsage]) -> DbResult<()> {
        let Some(id) = job.id else {
            return Err("Print heeft geen id.".to_string());
        };
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        let existing: Option<(Option<i64>, String)> = tx
            .query_row(
                "SELECT invoice_id, status FROM prints WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((invoice_id, existing_status)) = existing else {
            return Err("De print bestaat niet meer.".to_string());
        };
        let status = if invoice_id.is_some() { "paid".to_string() } else { job.status.clone() };
        let status = if ["new", "unpaid", "selected", "paid"].contains(&status.as_str()) {
            status
        } else {
            existing_status
        };
        tx.execute(
            "UPDATE prints SET name=?, printer_model=?, project_id=?, notes=?, status=?,
             print_time_seconds=?, plate_count=?, quantity=?, extra_cost_cents=?, extra_cost_description=?,
             material_cost_cents=?, energy_cost_cents=?, machine_cost_cents=?, total_cost_cents=?,
             energy_kwh=?, electricity_price_cents_per_kwh=?, printer_power_watts=?,
             machine_rate_cents_per_hour=?, warnings_json=?, metadata_json=?,
             selected_from_status=?, printer_id=?, electricity_profile_id=?, custom_cost_cents=?, updated_at=? WHERE id=?",
            params![
                if job.name.trim().is_empty() { "Naamloze print".to_string() } else { job.name.trim().to_string() },
                job.printer_model,
                job.project_id,
                job.notes,
                status,
                job.print_time_seconds,
                job.plate_count.max(1),
                job.quantity.max(1),
                job.extra_cost_cents,
                job.extra_cost_description,
                job.material_cost_cents,
                job.energy_cost_cents,
                job.machine_cost_cents,
                job.total_cost_cents,
                job.energy_kwh,
                job.electricity_price_cents_per_kwh,
                job.printer_power_watts,
                job.machine_rate_cents_per_hour,
                serde_json::to_string(&job.warnings).unwrap_or_else(|_| "[]".to_string()),
                serde_json::to_string(&job.metadata).unwrap_or_else(|_| "{}".to_string()),
                if job.status == "selected" && invoice_id.is_none() { job.selected_from_status.clone() } else { String::new() },
                job.printer_id,
                job.electricity_profile_id,
                job.custom_cost_cents.max(0),
                crate::format::now_iso(),
                id
            ],
        )
        .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM print_filaments WHERE print_id = ?1", [id])
            .map_err(|e| e.to_string())?;
        insert_filament_rows(&tx, id, filaments)?;
        tx.commit().map_err(|e| e.to_string())?;
        let _ = self.reconcile_print_stock(id);
        Ok(())
    }

    pub fn get_print(&self, id: i64) -> Option<PrintJob> {
        let mut job = self
            .conn
            .query_row(&format!("{PRINT_SELECT} WHERE p.id = ?1"), [id], row_to_print)
            .optional()
            .ok()
            .flatten()?;
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT * FROM print_filaments WHERE print_id = ?1 ORDER BY position, id",
        ) {
            if let Ok(rows) = stmt.query_map([id], row_to_usage) {
                job.filaments = rows.flatten().collect();
            }
        }
        Some(job)
    }

    pub fn list_prints(&self, filters: &PrintFilters) -> Vec<PrintJob> {
        let mut sql = PRINT_SELECT.to_string();
        let mut where_parts: Vec<String> = Vec::new();
        let mut values: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        if !filters.search.trim().is_empty() {
            let like = format!("%{}%", filters.search.trim());
            where_parts.push(
                "(p.name LIKE ? OR p.notes LIKE ? OR p.file_path LIKE ? OR COALESCE(pr.name,'') LIKE ? OR COALESCE(i.document_number,'') LIKE ?)".to_string(),
            );
            for _ in 0..5 {
                values.push(Box::new(like.clone()));
            }
        }
        if !filters.material.trim().is_empty() {
            where_parts.push(
                "EXISTS (SELECT 1 FROM print_filaments pf WHERE pf.print_id = p.id AND lower(pf.filament_type)=lower(?))".to_string(),
            );
            values.push(Box::new(filters.material.clone()));
        }
        if let Some(project) = filters.project_id {
            if project == -1 {
                where_parts.push("p.project_id IS NULL".to_string());
            } else {
                where_parts.push("p.project_id = ?".to_string());
                values.push(Box::new(project));
            }
        }
        if filters.status == "open" {
            where_parts.push("p.status IN ('new','unpaid','selected') AND p.invoice_id IS NULL".to_string());
        } else if !filters.status.is_empty() {
            where_parts.push("p.status = ?".to_string());
            values.push(Box::new(filters.status.clone()));
        }
        if !where_parts.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&where_parts.join(" AND "));
        }
        sql.push_str(" ORDER BY p.imported_at DESC, p.id DESC");
        if let Some(limit) = filters.limit {
            sql.push_str(&format!(" LIMIT {}", limit.max(0)));
        }
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(&sql) {
            let refs: Vec<&dyn rusqlite::ToSql> = values.iter().map(|v| v.as_ref()).collect();
            if let Ok(rows) = stmt.query_map(rusqlite::params_from_iter(refs), row_to_print) {
                out = rows.flatten().collect();
            }
        }
        // One query for all rows is faster than one query per print.
        let mut colors: std::collections::HashMap<i64, Vec<(String, f64)>> = std::collections::HashMap::new();
        if let Ok(mut stmt) =
            self.conn.prepare("SELECT print_id, color_hex, grams FROM print_filaments ORDER BY print_id, position, id")
        {
            if let Ok(rows) = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?))) {
                for (print, color, grams) in rows.flatten() {
                    colors.entry(print).or_default().push((color, grams));
                }
            }
        }
        for job in &mut out {
            job.colors = job.id.and_then(|id| colors.remove(&id)).unwrap_or_default();
        }
        out
    }

    /// Weight per colour of all prints that still have to be settled.
    pub fn open_colors(&self) -> Vec<(String, f64)> {
        let Ok(mut stmt) = self.conn.prepare(
            "SELECT upper(f.color_hex), SUM(f.grams * p.quantity) AS total FROM print_filaments f
             JOIN prints p ON p.id = f.print_id
             WHERE p.invoice_id IS NULL AND p.status IN ('new','unpaid','selected')
             GROUP BY upper(f.color_hex) HAVING total > 0 ORDER BY total DESC",
        ) else {
            return Vec::new();
        };
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?))).map(|rows| rows.flatten().collect());
        rows.unwrap_or_default()
    }

    pub fn open_print_count(&self) -> i64 {
        self.conn
            .query_row(
                "SELECT COALESCE(SUM(quantity),0) FROM prints WHERE invoice_id IS NULL AND status IN ('new','unpaid','selected')",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0)
    }

    pub fn open_print_ids(&self) -> Vec<i64> {
        let mut ids = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare("SELECT id FROM prints WHERE invoice_id IS NULL ORDER BY id") {
            if let Ok(rows) = stmt.query_map([], |row| row.get(0)) {
                ids = rows.flatten().collect();
            }
        }
        ids
    }

    pub fn open_print_ids_for_profile(&self, profile_id: i64) -> Vec<i64> {
        let mut ids = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT DISTINCT p.id FROM prints p JOIN print_filaments pf ON pf.print_id=p.id
             WHERE p.invoice_id IS NULL AND pf.profile_id=?1 ORDER BY p.id",
        ) {
            if let Ok(rows) = stmt.query_map([profile_id], |row| row.get(0)) {
                ids = rows.flatten().collect();
            }
        }
        ids
    }

    pub fn update_print_status(&self, id: i64, status: &str) -> DbResult<()> {
        if !["new", "unpaid", "selected", "paid"].contains(&status) {
            return Err(format!("Onbekende printstatus: {status}"));
        }
        let row: Option<(String, Option<i64>, String)> = self
            .conn
            .query_row(
                "SELECT status, invoice_id, selected_from_status FROM prints WHERE id=?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((current, invoice_id, selected_from)) = row else {
            return Err("De print bestaat niet meer.".to_string());
        };
        if invoice_id.is_some() && status != "paid" {
            return Err("Een afgerekende print kan niet worden teruggezet.".to_string());
        }
        let (next, from) = next_status(&current, status, &selected_from);
        self.conn
            .execute(
                "UPDATE prints SET status=?, selected_from_status=?, updated_at=? WHERE id=?",
                params![next, from, crate::format::now_iso(), id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn set_prints_status(&self, ids: &[i64], status: &str) -> DbResult<()> {
        if ids.is_empty() {
            return Ok(());
        }
        if !["new", "unpaid", "selected", "paid"].contains(&status) {
            return Err(format!("Onbekende printstatus: {status}"));
        }
        let placeholders = ids.iter().map(|_| "?").collect::<Vec<_>>().join(",");
        let sql = format!(
            "SELECT id, status, selected_from_status FROM prints WHERE id IN ({placeholders}) AND invoice_id IS NULL"
        );
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        let mut updates: Vec<(String, String, i64)> = Vec::new();
        {
            let mut stmt = tx.prepare(&sql).map_err(|e| e.to_string())?;
            let refs: Vec<&dyn rusqlite::ToSql> = ids.iter().map(|id| id as &dyn rusqlite::ToSql).collect();
            let rows = stmt
                .query_map(rusqlite::params_from_iter(refs), |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                })
                .map_err(|e| e.to_string())?;
            for row in rows.flatten() {
                let (next, from) = next_status(&row.1, status, &row.2);
                updates.push((next, from, row.0));
            }
        }
        for (next, from, id) in updates {
            tx.execute(
                "UPDATE prints SET status=?, selected_from_status=?, updated_at=? WHERE id=?",
                params![next, from, crate::format::now_iso(), id],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn set_print_quantity(&self, id: i64, quantity: i64) -> DbResult<i64> {
        let value = quantity.clamp(1, 999);
        let invoice: Option<Option<i64>> = self
            .conn
            .query_row("SELECT invoice_id FROM prints WHERE id=?1", [id], |row| row.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
        let Some(invoice) = invoice else {
            return Err("De print bestaat niet meer.".to_string());
        };
        if invoice.is_some() {
            return Err("Deze print hoort bij een afgeronde afrekening en kan niet meer worden aangepast.".to_string());
        }
        self.conn
            .execute(
                "UPDATE prints SET quantity=?, updated_at=? WHERE id=?",
                params![value, crate::format::now_iso(), id],
            )
            .map_err(|e| e.to_string())?;
        Ok(value)
    }

    pub fn delete_print(&self, id: i64) -> DbResult<String> {
        let row: Option<(Option<i64>, String)> = self
            .conn
            .query_row(
                "SELECT invoice_id, thumbnail_path FROM prints WHERE id=?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((invoice_id, thumbnail)) = row else {
            return Ok(String::new());
        };
        if invoice_id.is_some() {
            return Err("Deze print hoort bij een afgerekend document en kan niet worden verwijderd.".to_string());
        }
        let _ = self.release_print_stock(id);
        self.conn.execute("DELETE FROM prints WHERE id=?1", [id]).map_err(|e| e.to_string())?;
        // Repeated prints and statements can share one picture.
        let shared: bool = self
            .conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM prints WHERE thumbnail_path=?1)
                     OR EXISTS(SELECT 1 FROM invoice_items WHERE thumbnail_path=?1)",
                [&thumbnail],
                |row| row.get(0),
            )
            .unwrap_or(true);
        Ok(if shared { String::new() } else { thumbnail })
    }

    pub fn material_types(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT DISTINCT filament_type FROM print_filaments WHERE filament_type <> '' ORDER BY filament_type COLLATE NOCASE",
        ) {
            if let Ok(rows) = stmt.query_map([], |row| row.get(0)) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    // -- projects ----------------------------------------------------
    pub fn list_projects(&self, search: &str) -> Vec<Project> {
        let mut sql = "SELECT pr.*,
            (SELECT COALESCE(SUM(p.quantity),0) FROM prints p WHERE p.project_id=pr.id) AS print_count,
            (SELECT COALESCE(SUM(p.total_cost_cents*p.quantity),0) FROM prints p WHERE p.project_id=pr.id) AS total_cost_cents,
            (SELECT COALESCE(SUM(pf.grams*p2.quantity),0) FROM print_filaments pf JOIN prints p2 ON p2.id=pf.print_id WHERE p2.project_id=pr.id) AS total_grams
            FROM projects pr".to_string();
        let like = format!("%{}%", search.trim());
        let mut values: Vec<String> = Vec::new();
        if !search.trim().is_empty() {
            sql.push_str(" WHERE pr.name LIKE ?1 OR pr.school LIKE ?1 OR pr.class_name LIKE ?1 OR pr.project_number LIKE ?1 OR pr.description LIKE ?1");
            values.push(like);
        }
        sql.push_str(" ORDER BY pr.name COLLATE NOCASE, pr.id");
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(&sql) {
            if let Ok(rows) = stmt.query_map(rusqlite::params_from_iter(values.iter()), row_to_project) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    pub fn get_project(&self, id: i64) -> Option<Project> {
        self.conn
            .query_row("SELECT * FROM projects WHERE id=?1", [id], row_to_project)
            .optional()
            .ok()
            .flatten()
    }

    pub fn add_project(&self, project: &Project) -> DbResult<i64> {
        let stamp = crate::format::now_iso();
        self.conn
            .execute(
                "INSERT INTO projects(name, school, class_name, project_number, description, project_date, notes,
                 created_at, updated_at) VALUES (?,?,?,?,?,?,?,?,?)",
                params![
                    project.name.trim(),
                    project.school,
                    project.class_name,
                    project.project_number,
                    project.description,
                    project.project_date,
                    project.notes,
                    stamp,
                    stamp
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn update_project(&self, project: &Project) -> DbResult<()> {
        let Some(id) = project.id else {
            return Err("Project heeft geen id.".to_string());
        };
        self.conn
            .execute(
                "UPDATE projects SET name=?, school=?, class_name=?, project_number=?, description=?,
                 project_date=?, notes=?, updated_at=? WHERE id=?",
                params![
                    project.name.trim(),
                    project.school,
                    project.class_name,
                    project.project_number,
                    project.description,
                    project.project_date,
                    project.notes,
                    crate::format::now_iso(),
                    id
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_project(&self, id: i64) -> DbResult<()> {
        self.conn.execute("DELETE FROM projects WHERE id=?1", [id]).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn project_prints(&self, id: i64) -> Vec<PrintJob> {
        self.list_prints(&PrintFilters { project_id: Some(id), ..Default::default() })
    }

    // -- invoices ----------------------------------------------------
    pub fn allocate_document_number(&self, prefix: &str) -> DbResult<String> {
        let year = Local::now().year();
        let prefix = crate::format::normalize_prefix(prefix);
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        let last: i64 = tx
            .query_row(
                "SELECT last_number FROM document_counters WHERE prefix=?1 AND year=?2",
                params![prefix, year],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .unwrap_or(0);
        let number = last + 1;
        tx.execute(
            "INSERT INTO document_counters(prefix, year, last_number) VALUES (?,?,?)
             ON CONFLICT(prefix, year) DO UPDATE SET last_number=excluded.last_number",
            params![prefix, year, number],
        )
        .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(format!("{prefix}-{year}-{number:03}"))
    }

    pub fn create_invoice(&self, invoice: &Invoice, items: &[InvoiceItem], print_ids: &[i64]) -> DbResult<i64> {
        if items.is_empty() {
            return Err("Een afrekening moet minimaal één print bevatten.".to_string());
        }
        let stamp = if invoice.created_at.is_empty() {
            crate::format::now_iso()
        } else {
            invoice.created_at.clone()
        };
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        for id in print_ids {
            let existing: Option<Option<i64>> = tx
                .query_row("SELECT invoice_id FROM prints WHERE id=?1", [id], |row| row.get(0))
                .optional()
                .map_err(|e| e.to_string())?;
            match existing {
                None => return Err("Eén van de geselecteerde prints bestaat niet meer.".to_string()),
                Some(Some(_)) => return Err("Eén van de geselecteerde prints is al aan een afrekening gekoppeld.".to_string()),
                Some(None) => {}
            }
        }
        tx.execute(
            "INSERT INTO invoices(document_number, invoice_type, pdf_layout, created_at, user_name, school,
             class_name, customer_type, customer_company_name, customer_first_name, customer_last_name,
             customer_address, customer_postal_code, customer_city, customer_country,
             project_id, project_name, print_count, total_grams, total_time_seconds,
             material_cost_cents, energy_cost_cents, machine_cost_cents, extra_cost_cents, total_cents,
             pdf_path, notes, include_material, include_electricity, include_machine, include_extra,
             status, updated_at, payment_status, amount_paid_cents, due_date, paid_date, vat_rate_bp, vat_inclusive,
             language, currency_code, client_id, order_id, quote_id)
             VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            params![
                invoice.document_number,
                invoice.invoice_type,
                if invoice.pdf_layout.is_empty() { "multi_page" } else { &invoice.pdf_layout },
                stamp,
                invoice.user_name,
                invoice.school,
                invoice.class_name,
                invoice.customer_type,
                invoice.customer_company_name,
                invoice.customer_first_name,
                invoice.customer_last_name,
                invoice.customer_address,
                invoice.customer_postal_code,
                invoice.customer_city,
                invoice.customer_country,
                invoice.project_id,
                invoice.project_name,
                invoice.print_count,
                invoice.total_grams,
                invoice.total_time_seconds,
                invoice.material_cost_cents,
                invoice.energy_cost_cents,
                invoice.machine_cost_cents,
                invoice.extra_cost_cents,
                invoice.total_cents,
                invoice.pdf_path,
                invoice.notes,
                1,
                if invoice.include_electricity { 1 } else { 0 },
                if invoice.include_machine { 1 } else { 0 },
                if invoice.include_extra { 1 } else { 0 },
                if invoice.status.is_empty() { "definitief" } else { &invoice.status },
                stamp,
                if invoice.payment_status.is_empty() { "open" } else { invoice.payment_status.as_str() },
                invoice.amount_paid_cents.max(0),
                invoice.due_date,
                invoice.paid_date,
                invoice.vat_rate_bp.max(0),
                if invoice.vat_inclusive { 1 } else { 0 },
                invoice.language,
                invoice.currency_code,
                invoice.client_id,
                invoice.order_id,
                invoice.quote_id
            ],
        )
        .map_err(|e| {
            if e.to_string().to_uppercase().contains("UNIQUE") {
                "Dit documentnummer bestaat al. Probeer opnieuw.".to_string()
            } else {
                format!("De afrekening kon niet worden opgeslagen: {e}")
            }
        })?;
        let invoice_id = tx.last_insert_rowid();
        insert_invoice_items(&tx, invoice_id, items)?;
        if !print_ids.is_empty() {
            let placeholders = print_ids.iter().map(|_| "?").collect::<Vec<_>>().join(",");
            let sql = format!(
                "UPDATE prints SET status='paid', invoice_id=?, paid_at=?, selected_from_status='', updated_at=? WHERE id IN ({placeholders})"
            );
            let mut values: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(invoice_id), Box::new(stamp.clone()), Box::new(stamp)];
            for id in print_ids {
                values.push(Box::new(*id));
            }
            tx.execute(&sql, rusqlite::params_from_iter(values.iter().map(|v| v.as_ref())))
                .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(invoice_id)
    }

    pub fn list_invoices(&self, search: &str) -> Vec<Invoice> {
        let mut sql = "SELECT * FROM invoices".to_string();
        let like = format!("%{}%", search.trim());
        let mut values: Vec<String> = Vec::new();
        if !search.trim().is_empty() {
            sql.push_str(
                " WHERE document_number LIKE ?1 OR user_name LIKE ?1 OR school LIKE ?1 OR class_name LIKE ?1 OR customer_company_name LIKE ?1 OR customer_first_name LIKE ?1 OR customer_last_name LIKE ?1 OR customer_address LIKE ?1 OR customer_city LIKE ?1 OR project_name LIKE ?1",
            );
            values.push(like);
        }
        sql.push_str(" ORDER BY created_at DESC, id DESC");
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(&sql) {
            if let Ok(rows) = stmt.query_map(rusqlite::params_from_iter(values.iter()), row_to_invoice) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    pub fn get_invoice(&self, id: i64) -> Option<Invoice> {
        let mut invoice = self
            .conn
            .query_row("SELECT * FROM invoices WHERE id=?1", [id], row_to_invoice)
            .optional()
            .ok()
            .flatten()?;
        invoice.items = self.invoice_items(id);
        Some(invoice)
    }

    pub fn invoice_items(&self, invoice_id: i64) -> Vec<InvoiceItem> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT * FROM invoice_items WHERE invoice_id=?1 ORDER BY position, id",
        ) {
            if let Ok(rows) = stmt.query_map([invoice_id], row_to_invoice_item) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    pub fn invoice_count(&self) -> i64 {
        self.conn
            .query_row("SELECT COUNT(*) FROM invoices", [], |row| row.get(0))
            .unwrap_or(0)
    }

    pub fn update_invoice(&self, invoice: &Invoice, items: &[InvoiceItem], pdf_path: &str) -> DbResult<()> {
        let Some(id) = invoice.id else {
            return Err("De afrekening heeft geen id.".to_string());
        };
        if items.is_empty() {
            return Err("Een afrekening moet minimaal één print bevatten.".to_string());
        }
        let stamp = crate::format::now_iso();
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        let previous: Option<String> = tx
            .query_row("SELECT pdf_path FROM invoices WHERE id=?1", [id], |row| row.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
        let Some(previous) = previous else {
            return Err("De afrekening bestaat niet meer.".to_string());
        };
        if !previous.is_empty() && previous != pdf_path {
            tx.execute(
                "INSERT INTO invoice_versions(invoice_id, pdf_path, label, created_at) VALUES (?,?,?,?)",
                params![id, previous, "vorige PDF-versie", stamp],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.execute("DELETE FROM invoice_items WHERE invoice_id=?1", [id])
            .map_err(|e| e.to_string())?;
        insert_invoice_items(&tx, id, items)?;
        tx.execute(
            "UPDATE invoices SET invoice_type=?, pdf_layout=?, user_name=?, school=?, class_name=?,
             customer_type=?, customer_company_name=?, customer_first_name=?, customer_last_name=?,
             customer_address=?, customer_postal_code=?, customer_city=?, customer_country=?,
             project_id=?, project_name=?, print_count=?,
             total_grams=?, total_time_seconds=?, material_cost_cents=?, energy_cost_cents=?, machine_cost_cents=?,
             extra_cost_cents=?, total_cents=?, pdf_path=?, notes=?, include_material=?, include_electricity=?,
             include_machine=?, include_extra=?, status=?, updated_at=?, payment_status=?, amount_paid_cents=?,
             due_date=?, paid_date=?, vat_rate_bp=?, vat_inclusive=?, language=?, currency_code=?, client_id=?, order_id=?, quote_id=? WHERE id=?",
            params![
                if invoice.invoice_type.is_empty() { "single" } else { &invoice.invoice_type },
                if invoice.pdf_layout.is_empty() { "multi_page" } else { &invoice.pdf_layout },
                invoice.user_name,
                invoice.school,
                invoice.class_name,
                invoice.customer_type,
                invoice.customer_company_name,
                invoice.customer_first_name,
                invoice.customer_last_name,
                invoice.customer_address,
                invoice.customer_postal_code,
                invoice.customer_city,
                invoice.customer_country,
                invoice.project_id,
                invoice.project_name,
                invoice.print_count,
                invoice.total_grams,
                invoice.total_time_seconds,
                invoice.material_cost_cents,
                invoice.energy_cost_cents,
                invoice.machine_cost_cents,
                invoice.extra_cost_cents,
                invoice.total_cents,
                pdf_path,
                invoice.notes,
                1,
                if invoice.include_electricity { 1 } else { 0 },
                if invoice.include_machine { 1 } else { 0 },
                if invoice.include_extra { 1 } else { 0 },
                if invoice.status.is_empty() { "definitief" } else { &invoice.status },
                stamp,
                if invoice.payment_status.is_empty() { "open" } else { invoice.payment_status.as_str() },
                invoice.amount_paid_cents.max(0),
                invoice.due_date,
                invoice.paid_date,
                invoice.vat_rate_bp.max(0),
                if invoice.vat_inclusive { 1 } else { 0 },
                invoice.language,
                invoice.currency_code,
                invoice.client_id,
                invoice.order_id,
                invoice.quote_id,
                id
            ],
        )
        .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn delete_invoice(&self, id: i64, release_prints: bool) -> DbResult<()> {
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        let exists: Option<i64> = tx
            .query_row("SELECT id FROM invoices WHERE id=?1", [id], |row| row.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
        if exists.is_none() {
            return Err("De afrekening bestaat niet meer.".to_string());
        }
        if release_prints {
            tx.execute(
                "UPDATE prints SET status='unpaid', invoice_id=NULL, paid_at='', updated_at=? WHERE invoice_id=?",
                params![crate::format::now_iso(), id],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.execute("DELETE FROM invoices WHERE id=?1", [id]).map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn duplicate_invoice(&self, id: i64, number: &str) -> DbResult<i64> {
        let Some(source) = self.get_invoice(id) else {
            return Err("De afrekening bestaat niet meer.".to_string());
        };
        let stamp = crate::format::now_iso();
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO invoices(document_number, invoice_type, pdf_layout, created_at, user_name, school,
             class_name, customer_type, customer_company_name, customer_first_name, customer_last_name,
             customer_address, customer_postal_code, customer_city, customer_country,
             project_id, project_name, print_count, total_grams, total_time_seconds,
             material_cost_cents, energy_cost_cents, machine_cost_cents, extra_cost_cents, total_cents,
             pdf_path, notes, include_material, include_electricity, include_machine, include_extra,
             status, updated_at, payment_status, amount_paid_cents, due_date, paid_date, vat_rate_bp, vat_inclusive,
             language, currency_code, client_id, order_id, quote_id)
             VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            params![
                number, source.invoice_type, source.pdf_layout, stamp, "", "", "",
                "", "", "", "", "", "", "", "", source.project_id,
                source.project_name, source.print_count, source.total_grams, source.total_time_seconds,
                source.material_cost_cents, source.energy_cost_cents, source.machine_cost_cents,
                source.extra_cost_cents, source.total_cents, "",
                source.notes, 1,
                if source.include_electricity { 1 } else { 0 },
                if source.include_machine { 1 } else { 0 },
                if source.include_extra { 1 } else { 0 },
                "concept", stamp, "open", 0, "", "", source.vat_rate_bp,
                if source.vat_inclusive { 1 } else { 0 },
                source.language, source.currency_code, source.client_id, source.order_id, source.quote_id
            ],
        )
        .map_err(|e| e.to_string())?;
        let new_id = tx.last_insert_rowid();
        let copies: Vec<InvoiceItem> = source
            .items
            .iter()
            .map(|item| InvoiceItem {
                print_id: None,
                ..item.clone()
            })
            .collect();
        insert_invoice_items(&tx, new_id, &copies)?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(new_id)
    }

    pub fn invoice_versions(&self, id: i64) -> Vec<(String, String)> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT pdf_path, created_at FROM invoice_versions WHERE invoice_id=?1 ORDER BY created_at DESC, id DESC",
        ) {
            if let Ok(rows) = stmt.query_map([id], |row| Ok((row.get(0)?, row.get(1)?))) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    // -- dashboard ---------------------------------------------------
    pub fn dashboard_stats(&self) -> DashboardStats {
        let mut stats = DashboardStats::default();
        if let Ok((prints, cost, unpaid, new_count, selected, paid)) = self.conn.query_row(
            "SELECT COALESCE(SUM(quantity),0),
                    COALESCE(SUM(total_cost_cents*quantity),0),
                    COALESCE(SUM(CASE WHEN status IN ('new','unpaid','selected') THEN total_cost_cents*quantity ELSE 0 END),0),
                    COALESCE(SUM(CASE WHEN status='new' THEN quantity ELSE 0 END),0),
                    COALESCE(SUM(CASE WHEN status='selected' THEN quantity ELSE 0 END),0),
                    COALESCE(SUM(CASE WHEN status='paid' THEN quantity ELSE 0 END),0)
             FROM prints",
            [],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, i64>(5)?,
                ))
            },
        ) {
            stats.print_count = prints;
            stats.total_cost_cents = cost;
            stats.unpaid_cents = unpaid;
            stats.new_count = new_count;
            stats.selected_count = selected;
            stats.paid_count = paid;
        }
        stats.total_grams = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(pf.grams*p.quantity),0) FROM print_filaments pf JOIN prints p ON p.id=pf.print_id",
                [],
                |row| row.get::<_, f64>(0),
            )
            .unwrap_or(0.0);
        stats.invoice_count = self.invoice_count();
        stats
    }

    // -- import log --------------------------------------------------
    pub fn add_import_event(&self, status: &str, file_name: &str, hash: &str, message: &str, print_id: Option<i64>) {
        let _ = self.conn.execute(
            "INSERT INTO import_events(created_at, file_name, file_hash, status, message, print_id) VALUES (?,?,?,?,?,?)",
            params![crate::format::now_iso(), file_name, hash, status, message, print_id],
        );
    }

    pub fn import_events(&self, limit: i64) -> Vec<ImportEvent> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT id, created_at, file_name, status, message FROM import_events ORDER BY id DESC LIMIT ?1",
        ) {
            if let Ok(rows) = stmt.query_map([limit.max(1)], |row| {
                Ok(ImportEvent {
                    id: row.get(0)?,
                    created_at: row.get(1)?,
                    file_name: row.get(2)?,
                    status: row.get(3)?,
                    message: row.get(4)?,
                })
            }) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    // -- maintenance -------------------------------------------------
    pub fn backup_to(&self, destination: &Path) -> DbResult<()> {
        if let Some(parent) = destination.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let temp = destination.with_extension("db.tmp");
        let _ = std::fs::remove_file(&temp);
        let _ = self.conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
        self.conn
            .execute("VACUUM INTO ?1", [temp.display().to_string()])
            .map_err(|e| format!("Back-up maken mislukt: {e}"))?;
        std::fs::rename(&temp, destination).map_err(|e| format!("Back-up opslaan mislukt: {e}"))?;
        Ok(())
    }

    pub fn integrity_check(&self) -> (bool, String) {
        let mut problems: Vec<String> = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare("PRAGMA integrity_check") {
            if let Ok(rows) = stmt.query_map([], |row| row.get::<_, String>(0)) {
                for value in rows.flatten() {
                    if value != "ok" {
                        problems.push(value);
                    }
                }
            }
        }
        if problems.is_empty() {
            (true, "De database is intact.".to_string())
        } else {
            (false, problems.join("; "))
        }
    }

    pub fn size_bytes(&self) -> u64 {
        let mut total = 0;
        for suffix in ["", "-wal", "-shm"] {
            if let Ok(meta) = std::fs::metadata(format!("{}{suffix}", self.path.display())) {
                total += meta.len();
            }
        }
        total
    }
}

fn normalize_color(value: &str) -> String {
    let text = value.trim().trim_start_matches('#');
    if text.len() >= 6 {
        format!("#{}", &text[..6].to_uppercase())
    } else if !text.is_empty() {
        format!("#{}", text.to_uppercase())
    } else {
        String::new()
    }
}

pub fn next_status(current: &str, target: &str, selected_from: &str) -> (String, String) {
    if target == "selected" {
        if current == "selected" {
            return (target.to_string(), selected_from.to_string());
        }
        let previous = if current == "new" || current == "unpaid" { current } else { "" };
        return (target.to_string(), previous.to_string());
    }
    if target == "paid" {
        return (target.to_string(), String::new());
    }
    if current == "selected" && (selected_from == "new" || selected_from == "unpaid") {
        return (selected_from.to_string(), String::new());
    }
    (target.to_string(), String::new())
}

fn insert_filament_rows(conn: &Connection, print_id: i64, filaments: &[FilamentUsage]) -> DbResult<()> {
    for (position, usage) in filaments.iter().enumerate() {
        conn.execute(
            "INSERT INTO print_filaments(print_id, profile_id, name, filament_type, brand, color_hex,
             grams, meters, price_per_kg_cents, material_cost_cents, tray_info_idx, filament_id,
             profile_name, ams_info, price_set, position, linked_manually, raw_json)
             VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            params![
                print_id,
                usage.profile_id,
                usage.name,
                usage.filament_type,
                usage.brand,
                usage.color_hex,
                usage.grams,
                usage.meters,
                usage.price_per_kg_cents,
                usage.material_cost_cents,
                usage.tray_info_idx,
                if usage.filament_id.is_empty() { usage.tray_info_idx.clone() } else { usage.filament_id.clone() },
                usage.profile_name,
                usage.ams_info,
                if usage.price_set { 1 } else { 0 },
                position as i64 + 1,
                if usage.linked_manually { 1 } else { 0 },
                if usage.raw_json.is_empty() { "{}".to_string() } else { usage.raw_json.clone() }
            ],
        )
        .map_err(|e| format!("Filament opslaan mislukt: {e}"))?;
    }
    Ok(())
}

fn insert_invoice_items(conn: &Connection, invoice_id: i64, items: &[InvoiceItem]) -> DbResult<()> {
    for (position, item) in items.iter().enumerate() {
        conn.execute(
            "INSERT INTO invoice_items(invoice_id, print_id, position, quantity, print_name, project_name,
             printer_model, filament_summary, filaments_json, total_grams, print_time_seconds,
             material_cost_cents, energy_cost_cents, machine_cost_cents, extra_cost_cents, total_cents,
             thumbnail_path) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            params![
                invoice_id,
                item.print_id,
                position as i64 + 1,
                item.quantity.max(1),
                item.print_name,
                item.project_name,
                item.printer_model,
                item.filament_summary,
                item.filaments_json,
                item.total_grams,
                item.print_time_seconds,
                item.material_cost_cents,
                item.energy_cost_cents,
                item.machine_cost_cents,
                item.extra_cost_cents,
                item.total_cents,
                item.thumbnail_path
            ],
        )
        .map_err(|e| format!("Afrekeningsregel opslaan mislukt: {e}"))?;
    }
    Ok(())
}

fn row_to_profile(row: &Row<'_>) -> rusqlite::Result<FilamentProfile> {
    Ok(FilamentProfile {
        id: Some(row.get("id")?),
        name: row.get("name")?,
        brand: row.get("brand")?,
        material: row.get("material")?,
        color_hex: row.get("color_hex")?,
        purchase_price_cents: row.get("purchase_price_cents")?,
        roll_weight_g: row.get("roll_weight_g")?,
        remaining_g: row.get("remaining_g").ok(),
        tray_info_idx: row.get("tray_info_idx")?,
        notes: row.get("notes")?,
        filament_id: row.get("filament_id").unwrap_or_default(),
        price_set: row.get::<_, i64>("price_set").unwrap_or(0) != 0,
        auto_created: row.get::<_, i64>("auto_created").unwrap_or(0) != 0,
        status: row.get::<_, String>("status").unwrap_or_else(|_| "active".to_string()),
        purchase_date: row.get::<_, String>("purchase_date").unwrap_or_default(),
    })
}

fn row_to_usage(row: &Row<'_>) -> rusqlite::Result<FilamentUsage> {
    Ok(FilamentUsage {
        id: Some(row.get("id")?),
        print_id: row.get("print_id").ok(),
        profile_id: row.get("profile_id").ok(),
        name: row.get("name")?,
        filament_type: row.get("filament_type")?,
        brand: row.get("brand")?,
        color_hex: row.get("color_hex")?,
        grams: row.get("grams")?,
        meters: row.get("meters")?,
        price_per_kg_cents: row.get("price_per_kg_cents")?,
        material_cost_cents: row.get("material_cost_cents")?,
        tray_info_idx: row.get("tray_info_idx")?,
        filament_id: row.get("filament_id").unwrap_or_default(),
        profile_name: row.get("profile_name").unwrap_or_default(),
        ams_info: row.get("ams_info").unwrap_or_default(),
        price_set: row.get::<_, i64>("price_set").unwrap_or(1) != 0,
        position: row.get("position")?,
        linked_manually: row.get::<_, i64>("linked_manually").unwrap_or(0) != 0,
        raw_json: row.get("raw_json").unwrap_or_else(|_| "{}".to_string()),
    })
}

fn row_to_print(row: &Row<'_>) -> rusqlite::Result<PrintJob> {
    let warnings: Vec<String> = row
        .get::<_, String>("warnings_json")
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let metadata: serde_json::Value = row
        .get::<_, String>("metadata_json")
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(serde_json::Value::Null);
    Ok(PrintJob {
        colors: Vec::new(),
        id: Some(row.get("id")?),
        name: row.get("name")?,
        imported_at: row.get("imported_at")?,
        printer_model: row.get("printer_model")?,
        file_path: row.get("file_path")?,
        file_hash: row.get("file_hash")?,
        plate_count: row.get("plate_count")?,
        quantity: row.get::<_, i64>("quantity").unwrap_or(1).max(1),
        print_time_seconds: row.get("print_time_seconds")?,
        thumbnail_path: row.get("thumbnail_path")?,
        status: row.get("status")?,
        project_id: row.get("project_id").ok(),
        notes: row.get("notes")?,
        source_type: row.get("source_type")?,
        slicer_version: row.get("slicer_version")?,
        material_cost_cents: row.get("material_cost_cents")?,
        energy_cost_cents: row.get("energy_cost_cents")?,
        machine_cost_cents: row.get("machine_cost_cents")?,
        extra_cost_cents: row.get("extra_cost_cents")?,
        extra_cost_description: row.get("extra_cost_description")?,
        total_cost_cents: row.get("total_cost_cents")?,
        energy_kwh: row.get("energy_kwh")?,
        electricity_price_cents_per_kwh: row.get("electricity_price_cents_per_kwh")?,
        printer_power_watts: row.get("printer_power_watts")?,
        machine_rate_cents_per_hour: row.get("machine_rate_cents_per_hour")?,
        printer_id: row.get("printer_id").ok(),
        electricity_profile_id: row.get("electricity_profile_id").ok(),
        custom_cost_cents: row.get::<_, Option<i64>>("custom_cost_cents").ok().flatten().unwrap_or(0),
        invoice_id: row.get("invoice_id").ok(),
        paid_at: row.get::<_, Option<String>>("paid_at").ok().flatten().unwrap_or_default(),
        selected_from_status: row.get("selected_from_status").unwrap_or_default(),
        warnings,
        metadata,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
        filaments: Vec::new(),
        project_name: row.get::<_, Option<String>>("project_name").ok().flatten().unwrap_or_default(),
        materials_summary: row.get::<_, Option<String>>("materials").ok().flatten().unwrap_or_default(),
        total_grams: row.get::<_, Option<f64>>("total_grams").ok().flatten().unwrap_or(0.0),
        invoice_number: row.get::<_, Option<String>>("invoice_number").ok().flatten().unwrap_or_default(),
    })
}

fn row_to_project(row: &Row<'_>) -> rusqlite::Result<Project> {
    Ok(Project {
        id: Some(row.get("id")?),
        name: row.get("name")?,
        school: row.get("school")?,
        class_name: row.get("class_name")?,
        project_number: row.get("project_number")?,
        description: row.get("description")?,
        project_date: row.get("project_date")?,
        notes: row.get("notes")?,
        print_count: row.get::<_, Option<i64>>("print_count").ok().flatten().unwrap_or(0),
        total_grams: row.get::<_, Option<f64>>("total_grams").ok().flatten().unwrap_or(0.0),
        total_cost_cents: row.get::<_, Option<i64>>("total_cost_cents").ok().flatten().unwrap_or(0),
    })
}

fn row_to_invoice(row: &Row<'_>) -> rusqlite::Result<Invoice> {
    Ok(Invoice {
        id: Some(row.get("id")?),
        document_number: row.get("document_number")?,
        invoice_type: row.get("invoice_type")?,
        pdf_layout: row.get::<_, Option<String>>("pdf_layout").ok().flatten().unwrap_or_else(|| "multi_page".to_string()),
        created_at: row.get("created_at")?,
        user_name: row.get("user_name")?,
        school: row.get("school")?,
        class_name: row.get("class_name")?,
        customer_type: row.get::<_, Option<String>>("customer_type").ok().flatten().unwrap_or_default(),
        customer_company_name: row.get::<_, Option<String>>("customer_company_name").ok().flatten().unwrap_or_default(),
        customer_first_name: row.get::<_, Option<String>>("customer_first_name").ok().flatten().unwrap_or_default(),
        customer_last_name: row.get::<_, Option<String>>("customer_last_name").ok().flatten().unwrap_or_default(),
        customer_address: row.get::<_, Option<String>>("customer_address").ok().flatten().unwrap_or_default(),
        customer_postal_code: row.get::<_, Option<String>>("customer_postal_code").ok().flatten().unwrap_or_default(),
        customer_city: row.get::<_, Option<String>>("customer_city").ok().flatten().unwrap_or_default(),
        customer_country: row.get::<_, Option<String>>("customer_country").ok().flatten().unwrap_or_default(),
        project_id: row.get("project_id").ok(),
        project_name: row.get("project_name")?,
        print_count: row.get("print_count")?,
        total_grams: row.get("total_grams")?,
        total_time_seconds: row.get("total_time_seconds")?,
        material_cost_cents: row.get("material_cost_cents")?,
        energy_cost_cents: row.get("energy_cost_cents")?,
        machine_cost_cents: row.get("machine_cost_cents")?,
        extra_cost_cents: row.get("extra_cost_cents")?,
        total_cents: row.get("total_cents")?,
        pdf_path: row.get("pdf_path")?,
        notes: row.get("notes")?,
        status: row.get::<_, Option<String>>("status").ok().flatten().unwrap_or_else(|| "definitief".to_string()),
        updated_at: row.get::<_, Option<String>>("updated_at").ok().flatten().unwrap_or_default(),
        include_electricity: row.get::<_, Option<i64>>("include_electricity").ok().flatten().unwrap_or(0) != 0,
        include_machine: row.get::<_, Option<i64>>("include_machine").ok().flatten().unwrap_or(0) != 0,
        include_extra: row.get::<_, Option<i64>>("include_extra").ok().flatten().unwrap_or(0) != 0,
        payment_status: row.get::<_, Option<String>>("payment_status").ok().flatten().unwrap_or_else(|| "open".to_string()),
        amount_paid_cents: row.get::<_, Option<i64>>("amount_paid_cents").ok().flatten().unwrap_or(0),
        due_date: row.get::<_, Option<String>>("due_date").ok().flatten().unwrap_or_default(),
        paid_date: row.get::<_, Option<String>>("paid_date").ok().flatten().unwrap_or_default(),
        vat_rate_bp: row.get::<_, Option<i64>>("vat_rate_bp").ok().flatten().unwrap_or(0),
        vat_inclusive: row.get::<_, Option<i64>>("vat_inclusive").ok().flatten().unwrap_or(0) != 0,
        language: row.get::<_, Option<String>>("language").ok().flatten().unwrap_or_default(),
        currency_code: row.get::<_, Option<String>>("currency_code").ok().flatten().unwrap_or_default(),
        client_id: row.get("client_id").ok(),
        order_id: row.get("order_id").ok(),
        quote_id: row.get("quote_id").ok(),
        items: Vec::new(),
    })
}

fn row_to_invoice_item(row: &Row<'_>) -> rusqlite::Result<InvoiceItem> {
    Ok(InvoiceItem {
        id: Some(row.get("id")?),
        invoice_id: row.get("invoice_id").ok(),
        print_id: row.get("print_id").ok(),
        position: row.get("position")?,
        quantity: row.get::<_, i64>("quantity").unwrap_or(1).max(1),
        print_name: row.get("print_name")?,
        project_name: row.get("project_name")?,
        printer_model: row.get("printer_model")?,
        filament_summary: row.get("filament_summary")?,
        filaments_json: row.get("filaments_json")?,
        total_grams: row.get("total_grams")?,
        print_time_seconds: row.get("print_time_seconds")?,
        material_cost_cents: row.get("material_cost_cents")?,
        energy_cost_cents: row.get("energy_cost_cents")?,
        machine_cost_cents: row.get("machine_cost_cents")?,
        extra_cost_cents: row.get("extra_cost_cents")?,
        total_cents: row.get("total_cents")?,
        thumbnail_path: row.get("thumbnail_path")?,
    })
}

#[cfg(test)]
mod import_match_tests {
    use super::*;

    #[test]
    fn new_colour_does_not_reuse_a_profile_with_another_colour() {
        let dir = std::env::temp_dir().join(format!("printbill-db-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Db::open(&dir.join("printbill.db")).unwrap();
        let profile = FilamentProfile {
            name: "PLA Basic".to_string(),
            brand: "Bambu Lab".to_string(),
            material: "PLA".to_string(),
            color_hex: "#8E9089".to_string(),
            purchase_price_cents: 2000,
            roll_weight_g: 1000.0,
            tray_info_idx: "GFA00".to_string(),
            filament_id: "GFA00".to_string(),
            price_set: true,
            ..Default::default()
        };
        let id = db.add_filament(&profile).unwrap();

        // Same tray and material, but a colour that is not configured yet.
        assert!(db
            .find_filament_for_import("GFA00", "PLA", "#475944", "Bambu Lab", "PLA Basic")
            .is_none());
        // An unset colour must also create a new profile instead of silently
        // reusing another colour.
        assert!(db
            .find_filament_for_import("GFA00", "PLA", "#808080", "Bambu Lab", "PLA Basic")
            .is_none());
        // The exact same colour still matches the existing profile.
        let found = db
            .find_filament_for_import("GFA00", "PLA", "#8E9089", "Bambu Lab", "PLA Basic")
            .expect("same colour should match");
        assert_eq!(found.id, Some(id));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn report_parts_never_exceed_the_total() {
        let dir = std::env::temp_dir().join(format!("printbill-report-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Db::open(&dir.join("printbill.db")).unwrap();
        // Same print twice: once with electricity in its total, once without.
        for (hash, day, total) in [("a", "2026-03-04", 130), ("b", "2026-03-04", 120), ("c", "2026-05-01", 130)] {
            db.conn
                .execute(
                    "INSERT INTO prints(name, file_hash, imported_at, created_at, updated_at, quantity, material_cost_cents, energy_cost_cents, machine_cost_cents, extra_cost_cents, total_cost_cents)
                     VALUES('x', ?1, ?2 || ' 10:00:00', ?2, ?2, 2, 100, 10, 0, 20, ?3)",
                    params![hash, day, total],
                )
                .unwrap();
        }
        let sum = db.period_summary("2026-01-01", "2026-12-31");
        assert_eq!((sum.print_count, sum.material_cents, sum.energy_cents, sum.total_cents), (6, 600, 40, 760));
        let days = db.prints_per_day("2026-01-01", "2026-12-31");
        assert_eq!(days.get("2026-03-04"), Some(&(4, 500)));
        assert_eq!(days.len(), 2);
        assert_eq!(db.costs_by_project("2026-01-01", "2026-12-31"), vec![(String::new(), 6, 760)]);
        assert_eq!(db.recent_months(7).len(), 7);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
