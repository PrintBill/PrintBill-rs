//! Background companion: `PrintBill.exe --companion`.
//!
//! The same program without a window. It waits for finished Bambu Studio slices
//! (see `bambu.rs`) and stores them, also while PrintBill itself is closed. It
//! runs in the user's own session, because Bambu Studio's working folder and
//! the PrintBill data belong to that user; a Windows service could not see them.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Recovery::RegisterApplicationRestart;
use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcess, SetPriorityClass, BELOW_NORMAL_PRIORITY_CLASS,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIIF_WARNING, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::bambu::{self, Watcher};
use crate::db::Db;
use crate::i18n::Lang;
use crate::paths::{Paths, APP_VERSION};
use crate::settings::AppSettings;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const RUN_VALUE: &str = "PrintBill Companion";

const TRAY_MESSAGE: u32 = WM_APP + 1;
const BALLOON_CLICKED: u32 = WM_USER + 5;
const MENU_OPEN: usize = 1;
const MENU_STOP: usize = 2;

static WINDOW: AtomicIsize = AtomicIsize::new(0);
/// Position in `Lang::ALL`; the tray menu runs on another thread than the import.
static LANGUAGE: AtomicUsize = AtomicUsize::new(1);
static STOP: AtomicBool = AtomicBool::new(false);
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// A copy with its own data folder (tests) gets its own companion.
fn instance_name() -> String {
    match std::env::var("PRINTBILL_DATA_DIR") {
        Ok(dir) if !dir.trim().is_empty() => {
            use sha2::Digest;
            format!("PrintBill.Companion.{}", &hex::encode(sha2::Sha256::digest(dir.trim().as_bytes()))[..12])
        }
        _ => "PrintBill.Companion".to_string(),
    }
}

fn status_file(paths: &Paths) -> PathBuf {
    paths.logs().join("companion.json")
}

// -- control, used by the app and the installer --------------------------

fn find_window() -> HWND {
    let class = wide(&instance_name());
    unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) }
}

pub fn is_running() -> bool {
    !find_window().is_null()
}

/// Ask the companion to finish its current slice and close.
pub fn stop() -> bool {
    let end = Instant::now() + Duration::from_secs(10);
    while is_running() {
        if Instant::now() > end {
            return false;
        }
        unsafe { PostMessageW(find_window(), WM_CLOSE, 0, 0) };
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

pub fn start() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    std::process::Command::new(&exe)
        .arg("--companion")
        .current_dir(exe.parent().unwrap_or(Path::new(".")))
        .creation_flags(DETACHED_PROCESS)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Development builds and test data folders never touch the Windows startup.
fn manages_autostart() -> bool {
    !cfg!(debug_assertions) && std::env::var_os("PRINTBILL_DATA_DIR").is_none()
}

fn autostart_command() -> String {
    format!("\"{}\" --companion", std::env::current_exe().unwrap_or_default().display())
}

fn registered_command() -> Option<String> {
    let mut buffer = [0u16; 1024];
    let mut size = std::mem::size_of_val(&buffer) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), wide(RUN_VALUE).as_ptr(), RRF_RT_REG_SZ,
            std::ptr::null_mut(), buffer.as_mut_ptr().cast(), &mut size,
        )
    };
    (result == 0).then(|| String::from_utf16_lossy(&buffer[..(size as usize / 2).saturating_sub(1)]))
}

/// The user can switch startup apps off in Task Manager; respect and show that.
pub fn autostart_blocked_by_windows() -> bool {
    let mut buffer = [0u8; 64];
    let mut size = buffer.len() as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER, wide(APPROVED_KEY).as_ptr(), wide(RUN_VALUE).as_ptr(), RRF_RT_REG_BINARY,
            std::ptr::null_mut(), buffer.as_mut_ptr().cast(), &mut size,
        )
    };
    result == 0 && buffer[0] & 1 == 1
}

pub fn autostart_registered() -> bool {
    registered_command().is_some_and(|command| command.eq_ignore_ascii_case(&autostart_command()))
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    let (key, name) = (wide(RUN_KEY), wide(RUN_VALUE));
    let result = if on {
        let command = wide(&autostart_command());
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ,
                command.as_ptr().cast(), (command.len() * 2) as u32,
            )
        }
    } else if registered_command().is_some() {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) }
    } else {
        0
    };
    if result == 0 { Ok(()) } else { Err(std::io::Error::from_raw_os_error(result as i32).to_string()) }
}

/// Bring the companion in line with the settings. Also repairs the startup
/// entry after PrintBill moved and replaces a companion of another version.
pub fn sync(settings: &AppSettings, paths: &Paths) -> Result<(), String> {
    if manages_autostart() {
        let wanted = settings.bambu_enabled && settings.bambu_autostart;
        if wanted != autostart_registered() {
            set_autostart(wanted)?;
        }
    }
    // Extra windows for screenshots and tests must not start background work.
    if std::env::var_os("PRINTBILL_MULTI_INSTANCE").is_some() {
        return Ok(());
    }
    if is_running() && (!settings.bambu_enabled || Status::read(paths).version != APP_VERSION) {
        stop();
    }
    if settings.bambu_enabled && !is_running() {
        start()?;
    }
    Ok(())
}

// -- status shown in the settings ----------------------------------------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub version: String,
    pub started: String,
    pub error: String,
}

impl Status {
    pub fn read(paths: &Paths) -> Self {
        let value: serde_json::Value = std::fs::read_to_string(status_file(paths))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let text = |key: &str| value[key].as_str().unwrap_or("").to_string();
        Self { version: text("version"), started: text("started"), error: text("error") }
    }

    fn write(&self, paths: &Paths) {
        let value = serde_json::json!({ "version": self.version, "started": self.started, "error": self.error });
        let _ = std::fs::write(status_file(paths), value.to_string());
    }
}

// -- the background process ----------------------------------------------

pub fn run() {
    let name = wide(&instance_name());
    unsafe {
        let mutex = CreateMutexW(std::ptr::null(), 1, name.as_ptr());
        if !mutex.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
        // Windows restarts the companion if it ever crashes.
        RegisterApplicationRestart(wide("--companion").as_ptr(), 0);
        let _ = TASKBAR_CREATED.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));

        let instance = GetModuleHandleW(std::ptr::null());
        let mut class: WNDCLASSW = std::mem::zeroed();
        class.lpfnWndProc = Some(window_proc);
        class.hInstance = instance;
        class.lpszClassName = name.as_ptr();
        RegisterClassW(&class);
        let window = CreateWindowExW(
            0, name.as_ptr(), wide("PrintBill Companion").as_ptr(), 0, 0, 0, 0, 0,
            std::ptr::null_mut(), std::ptr::null_mut(), instance, std::ptr::null(),
        );
        if window.is_null() {
            return;
        }
        WINDOW.store(window as isize, Ordering::SeqCst);
        tray(NIM_ADD, None);
        let worker = std::thread::spawn(work);
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        STOP.store(true, Ordering::SeqCst);
        worker.thread().unpark();
        let _ = worker.join();
        tray(NIM_DELETE, None);
        DestroyWindow(window);
    }
}

fn language() -> Lang {
    Lang::ALL[LANGUAGE.load(Ordering::SeqCst)]
}

fn tray(action: u32, balloon: Option<(&str, &str, bool)>) {
    fn copy(target: &mut [u16], text: &str) {
        let limit = target.len() - 1;
        for (slot, unit) in target[..limit].iter_mut().zip(text.encode_utf16()) {
            *slot = unit;
        }
    }
    unsafe {
        let mut data: NOTIFYICONDATAW = std::mem::zeroed();
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = WINDOW.load(Ordering::SeqCst) as HWND;
        data.uID = 1;
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = TRAY_MESSAGE;
        // Resource 1 is the program icon.
        data.hIcon = LoadImageW(
            GetModuleHandleW(std::ptr::null()), 1 as *const u16, IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), LR_SHARED,
        );
        copy(&mut data.szTip, language().pick("PrintBill volgt Bambu Studio", "PrintBill is watching Bambu Studio"));
        if let Some((title, text, warning)) = balloon {
            data.uFlags |= NIF_INFO;
            data.dwInfoFlags = if warning { NIIF_WARNING } else { NIIF_INFO };
            copy(&mut data.szInfoTitle, title);
            copy(&mut data.szInfo, text);
        }
        Shell_NotifyIconW(action, &data);
    }
}

fn open_app() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).spawn();
    }
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        TRAY_MESSAGE => match l as u32 {
            WM_LBUTTONUP | BALLOON_CLICKED => open_app(),
            WM_RBUTTONUP | WM_CONTEXTMENU => {
                let menu = CreatePopupMenu();
                let open = wide(language().pick("PrintBill openen", "Open PrintBill"));
                let stop = wide(language().pick("Stoppen met volgen", "Stop watching"));
                AppendMenuW(menu, MF_STRING, MENU_OPEN, open.as_ptr());
                AppendMenuW(menu, MF_STRING, MENU_STOP, stop.as_ptr());
                SetMenuDefaultItem(menu, MENU_OPEN as u32, 0);
                let mut point = std::mem::zeroed();
                GetCursorPos(&mut point);
                // Required by Windows, or the menu stays open on an outside click.
                SetForegroundWindow(window);
                let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, point.x, point.y, 0, window, std::ptr::null());
                DestroyMenu(menu);
                match chosen as usize {
                    MENU_OPEN => open_app(),
                    MENU_STOP => PostQuitMessage(0),
                    _ => {}
                }
            }
            _ => {}
        },
        WM_CLOSE => PostQuitMessage(0),
        // Explorer restarted, so the icon has to be added again.
        _ if TASKBAR_CREATED.get() == Some(&message) => tray(NIM_ADD, None),
        _ => return DefWindowProcW(window, message, w, l),
    }
    0
}

/// Time stamps of the database, to read the settings only after a change.
fn database_stamp(paths: &Paths) -> [Option<SystemTime>; 2] {
    let file = paths.db_file();
    let wal = file.with_extension("db-wal");
    [file, wal].map(|path| path.metadata().and_then(|meta| meta.modified()).ok())
}

fn work() {
    let paths = Paths::new();
    let _ = std::fs::create_dir_all(paths.logs());
    let _ = std::fs::create_dir_all(paths.queue());
    let log = |text: &str| paths.log_line(&format!("companion: {text}"));
    log(&format!("started, version {APP_VERSION}, watching {}", bambu::watch_root().display()));
    let mut status = Status { version: APP_VERSION.to_string(), started: crate::format::now_iso(), error: String::new() };
    status.write(&paths);

    let mut settings = AppSettings::defaults(&paths);
    let mut watcher = Watcher::new(bambu::watch_root(), SystemTime::now());
    let mut stamp = None;
    let mut retry_at = Instant::now();
    while !STOP.load(Ordering::SeqCst) {
        let current = database_stamp(&paths);
        if current[0].is_some() && stamp != Some(current) {
            match Db::open(&paths.db_file()) {
                Ok(db) => {
                    settings = AppSettings::defaults(&paths);
                    settings.load(&db);
                    let lang = Lang::from_code(&settings.ui_language);
                    LANGUAGE.store(Lang::ALL.iter().position(|l| *l == lang).unwrap_or(1), Ordering::SeqCst);
                    crate::format::set_context(lang, settings.currency());
                    watcher.since = UNIX_EPOCH + Duration::from_secs(bambu::active_since(&db) as u64);
                    drop(db);
                    stamp = Some(database_stamp(&paths));
                }
                Err(error) => report(&paths, &mut status, &error),
            }
        }
        if !settings.bambu_enabled {
            log("the integration is turned off");
            break;
        }
        let (lines, ready) = watcher.poll(&paths);
        for line in lines {
            log(&line);
        }
        if ready || Instant::now() >= retry_at {
            retry_at = Instant::now() + Duration::from_secs(30);
            match bambu::drain_queue(&paths, &watcher) {
                Ok(results) => {
                    report(&paths, &mut status, "");
                    for item in results {
                        log(&format!("{}: {} ({})", item.status, item.title, item.message));
                        if settings.bambu_notify {
                            notify(&item);
                        }
                    }
                }
                Err(error) => report(&paths, &mut status, &error),
            }
        }
        std::thread::park_timeout(Duration::from_secs(1));
    }
    log("stopped");
    unsafe { PostMessageW(WINDOW.load(Ordering::SeqCst) as HWND, WM_CLOSE, 0, 0) };
}

fn report(paths: &Paths, status: &mut Status, error: &str) {
    if status.error != error {
        status.error = error.to_string();
        status.write(paths);
        if !error.is_empty() {
            paths.log_line(&format!("companion: error: {error}"));
        }
    }
}

fn notify(item: &bambu::Handled) {
    // PrintBill reports it itself when it is on screen.
    let app = unsafe { FindWindowW(std::ptr::null(), wide("PrintBill").as_ptr()) };
    if !app.is_null() && unsafe { IsIconic(app) } == 0 {
        return;
    }
    let lang = language();
    let heading = match item.status {
        "imported" => lang.pick("Print toegevoegd", "Print added"),
        "updated" => lang.pick("Print bijgewerkt", "Print updated"),
        "review" => lang.pick("Slice wacht op jouw keuze", "Slice needs your decision"),
        _ => lang.pick("Slice kon niet worden geïmporteerd", "Slice could not be imported"),
    };
    let text = format!("{}\n{}", item.title, crate::i18n::error_text(&item.message, lang));
    tray(NIM_MODIFY, Some((heading, &text, !matches!(item.status, "imported" | "updated"))));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes the real startup entry for a moment, so it only runs on request:
    /// cargo test startup_entry -- --ignored
    #[test]
    #[ignore]
    fn startup_entry_can_be_switched_on_and_off() {
        assert!(registered_command().is_none(), "an entry already exists; leave it alone");
        set_autostart(true).unwrap();
        let command = registered_command();
        set_autostart(false).unwrap();
        assert_eq!(command, Some(autostart_command()));
        assert!(registered_command().is_none());
    }
}
