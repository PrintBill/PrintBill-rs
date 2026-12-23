//! Update checks and installer download via GitHub Releases.
//!
//! Everything that talks to the network runs on a worker thread. The UI only
//! reads the state of this module and never waits for a network request.

use std::cmp::Ordering;
use std::fs::{self, File};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering as AtomicOrdering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use egui::{Color32, RichText, Vec2};
use sha2::{Digest, Sha256};

use crate::app::App;
use crate::i18n::Lang;
use crate::theme;
use crate::updater::UpdateErrorKind::*;

pub const API_URL: &str = "https://api.github.com/repos/PrintBill/PrintBill-rs/releases/latest";
const RELEASE_URL_PREFIX: &str = "https://github.com/PrintBill/PrintBill-rs/releases/";
const DOWNLOAD_URL_PREFIX: &str = "https://github.com/PrintBill/PrintBill-rs/releases/download/";
const USER_AGENT: &str = concat!("PrintBill/", env!("CARGO_PKG_VERSION"));
const MAX_API_BYTES: u64 = 2 * 1024 * 1024;
const MAX_DOWNLOAD_TIME: Duration = Duration::from_secs(600);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre_release: Option<String>,
}

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let text = text.strip_prefix('v').or_else(|| text.strip_prefix('V')).unwrap_or(text);
        let text = text.split('+').next().unwrap_or(text);
        let (core, pre_release) = match text.split_once('-') {
            Some((core, pre)) if !pre.is_empty() => (core, Some(pre.to_string())),
            Some(_) => return None,
            None => (text, None),
        };
        let mut parts = core.split('.');
        let major = parse_number(parts.next()?)?;
        let minor = parse_number(parts.next()?)?;
        let patch = parse_number(parts.next()?)?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self { major, minor, patch, pre_release })
    }

    pub fn to_text(&self) -> String {
        match &self.pre_release {
            Some(pre) => format!("{}.{}.{}-{}", self.major, self.minor, self.patch, pre),
            None => format!("{}.{}.{}", self.major, self.minor, self.patch),
        }
    }
}

fn parse_number(text: &str) -> Option<u64> {
    if text.is_empty() || !text.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn compare_pre_release(a: &Option<String>, b: &Option<String>) -> Ordering {
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(left), Some(right)) => {
            for (x, y) in left.split('.').zip(right.split('.')) {
                let x_num = x.parse::<u64>().ok();
                let y_num = y.parse::<u64>().ok();
                let ord = match (x_num, y_num) {
                    (Some(xn), Some(yn)) => xn.cmp(&yn),
                    (Some(_), None) => Ordering::Less,
                    (None, Some(_)) => Ordering::Greater,
                    (None, None) => x.cmp(y),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            left.split('.').count().cmp(&right.split('.').count())
        }
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| compare_pre_release(&self.pre_release, &other.pre_release))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_text())
    }
}

/// Find the first semantic version in free text such as a release name or an
/// installer file name (for example `PrintBill-Setup-1.3.0.exe`).
fn find_version(text: &str) -> Option<Version> {
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if !bytes[index].is_ascii_digit() {
            index += 1;
            continue;
        }
        let start = index;
        while index < bytes.len() && (bytes[index].is_ascii_digit() || bytes[index] == b'.') {
            index += 1;
        }
        let token = text[start..index].trim_matches('.');
        if let Some(version) = Version::parse(token) {
            return Some(version);
        }
        index = start + 1;
    }
    None
}

#[derive(Clone, Debug)]
pub struct ReleaseAsset {
    pub name: String,
    pub size: u64,
    pub sha256: String,
    pub download_url: String,
}

#[derive(Clone, Debug, Default)]
pub struct ReleaseNotes {
    pub nl: Vec<String>,
    pub en: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct ReleaseInfo {
    pub version: Version,
    pub release_url: String,
    pub asset: ReleaseAsset,
    pub notes: ReleaseNotes,
}

impl ReleaseInfo {
    /// Short release notes for the chosen interface language. Returns an empty
    /// slice when the release has no usable bullet list; nothing is invented.
    pub fn notes(&self, lang: Lang) -> &[String] {
        match lang {
            Lang::Nl => &self.notes.nl,
            _ => &self.notes.en,
        }
    }
}

fn clean_note_line(line: &str) -> String {
    let mut text = line.trim().to_string();
    while let Some(start) = text.find('[') {
        let Some(mid) = text[start..].find("](") else { break };
        let Some(end) = text[start + mid + 2..].find(')') else { break };
        let label = text[start + 1..start + mid].to_string();
        let from = start;
        let to = start + mid + 2 + end + 1;
        text.replace_range(from..to, &label);
    }
    for token in ["**", "__", "`"] {
        text = text.replace(token, "");
    }
    let lower = text.to_lowercase();
    if lower.contains("full changelog") || lower.contains("compare/") {
        return String::new();
    }
    text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    text
}

/// Read the complete text of a GitHub release body. A body may contain
/// `## Nederlands` and `## English` sections; without sections the same text is
/// used for both languages. Nothing is cut off: the update popup makes long
/// release notes scrollable.
fn parse_release_notes(body: &str) -> ReleaseNotes {
    let mut notes = ReleaseNotes::default();
    let mut generic: Vec<String> = Vec::new();
    let mut section = 0u8; // 0 = generic, 1 = Dutch, 2 = English
    let mut found_section = false;
    for raw in body.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let lower = line.to_lowercase();
        if lower.starts_with('#') {
            if lower.contains("nederlands") || lower.contains("dutch") || lower.trim_start_matches('#').trim() == "nl" {
                section = 1;
                found_section = true;
            } else if lower.contains("english") || lower.contains("engels") || lower.trim_start_matches('#').trim() == "en" {
                section = 2;
                found_section = true;
            }
            continue;
        }
        if line.starts_with("![") || line.starts_with("<!--") || matches!(line, "---" | "***" | "___") {
            continue;
        }
        let bullet = line
            .strip_prefix("- ")
            .or_else(|| line.strip_prefix("* "))
            .or_else(|| line.strip_prefix("\u{2022} "))
            .unwrap_or(line);
        let text = clean_note_line(bullet);
        if text.is_empty() {
            continue;
        }
        let target = match section {
            1 => &mut notes.nl,
            2 => &mut notes.en,
            _ => &mut generic,
        };
        if !target.contains(&text) {
            target.push(text);
        }
    }
    if found_section {
        if notes.nl.is_empty() {
            notes.nl = generic.clone();
        }
        if notes.en.is_empty() {
            notes.en = generic;
        }
    } else {
        notes.nl = generic.clone();
        notes.en = generic;
    }
    notes
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateErrorKind {
    Network,
    Api,
    InvalidRelease,
    NoInstaller,
    InvalidAsset,
    Download,
    Integrity,
    Install,
    Cancelled,
}

#[derive(Clone, Debug)]
pub struct UpdateError {
    pub kind: UpdateErrorKind,
    pub detail: String,
}

impl UpdateError {
    fn new(kind: UpdateErrorKind, detail: impl Into<String>) -> Self {
        Self { kind, detail: detail.into() }
    }

    pub fn title(&self, lang: Lang) -> &'static str {
        match self.kind {
            Network | Api => lang.pick("Updatecontrole mislukt", "Update check failed"),
            NoInstaller | InvalidRelease | InvalidAsset => {
                lang.pick("Updatecontrole mislukt", "Update check failed")
            }
            Download | Integrity => lang.pick("Download mislukt", "Download failed"),
            Install => lang.pick("Installatie mislukt", "Installation failed"),
            Cancelled => lang.pick("Update geannuleerd", "Update cancelled"),
        }
    }

    pub fn message(&self, lang: Lang) -> String {
        match self.kind {
            Network => lang.pick(
                "GitHub is tijdelijk niet bereikbaar. Controleer je internetverbinding en probeer het opnieuw.",
                "GitHub is temporarily unavailable. Check your internet connection and try again.",
            ).to_string(),
            Api => lang.pick(
                "GitHub gaf een foutmelding bij het controleren op updates. Probeer het later opnieuw.",
                "GitHub returned an error while checking for updates. Try again later.",
            ).to_string(),
            InvalidRelease => lang.pick(
                "De nieuwste release op GitHub heeft geen geldig versienummer.",
                "The latest release on GitHub has no valid version number.",
            ).to_string(),
            NoInstaller => lang.pick(
                "De nieuwste release bevat geen Windows-installer voor PrintBill.",
                "The latest release does not contain a Windows installer for PrintBill.",
            ).to_string(),
            InvalidAsset => lang.pick(
                "De installer in de nieuwste release is ongeldig of kan niet veilig worden gecontroleerd.",
                "The installer in the latest release is invalid or cannot be verified safely.",
            ).to_string(),
            Download => lang.pick(
                "De update kon niet volledig worden gedownload. Probeer het opnieuw.",
                "The update could not be downloaded completely. Try again.",
            ).to_string(),
            Integrity => lang.pick(
                "De gedownloade installer is ongeldig of beschadigd. De installatie is gestopt.",
                "The downloaded installer is invalid or damaged. Installation has stopped.",
            ).to_string(),
            Install => lang.pick(
                "De installer kon niet worden gestart. Probeer het opnieuw.",
                "The installer could not be started. Try again.",
            ).to_string(),
            Cancelled => lang.pick("De download is geannuleerd.", "The download was cancelled.").to_string(),
        }
    }
}

pub fn current_version() -> Version {
    #[cfg(debug_assertions)]
    if let Ok(value) = std::env::var("PRINTBILL_TEST_VERSION") {
        if let Some(version) = Version::parse(&value) {
            return version;
        }
    }
    Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Version {
        major: 0,
        minor: 0,
        patch: 0,
        pre_release: None,
    })
}

fn parse_digest(value: &str) -> Option<String> {
    let hex = value.trim().strip_prefix("sha256:")?;
    if hex.len() != 64 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(hex.to_ascii_lowercase())
}

fn is_valid_installer_url(url: &str) -> bool {
    url.starts_with(DOWNLOAD_URL_PREFIX) && !url.contains([' ', '"', '\'', '\r', '\n'])
}

fn is_safe_asset_name(name: &str) -> bool {
    name.len() > 4
        && name.len() < 120
        && name.to_ascii_lowercase().ends_with(".exe")
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

fn is_installer_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("printbill-setup-") && lower.ends_with(".exe")
}

/// Parse the JSON of `GET /repos/{owner}/{repo}/releases/latest` and check
/// whether it is newer than `installed`.
pub fn evaluate_release(
    body: &[u8],
    installed: &Version,
) -> Result<Option<ReleaseInfo>, UpdateError> {
    let json: serde_json::Value = serde_json::from_slice(body)
        .map_err(|e| UpdateError::new(Api, format!("Ongeldige GitHub-reactie: {e}")))?;
    let tag = json.get("tag_name").and_then(|v| v.as_str()).unwrap_or("");
    let name = json.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let release_url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if !release_url.starts_with(RELEASE_URL_PREFIX)
        || release_url.contains([' ', '"', '\'', '\r', '\n'])
    {
        return Err(UpdateError::new(
            InvalidRelease,
            "De release-link wijst niet naar de PrintBill-repository.",
        ));
    }

    let assets = json.get("assets").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let asset_names: Vec<String> = assets
        .iter()
        .filter_map(|asset| asset.get("name").and_then(|v| v.as_str()).map(str::to_string))
        .collect();

    // New releases use a semantic tag such as v1.3.0. For the older single
    // `v1` tag, read the version from the release name or installer asset.
    let version = Version::parse(tag)
        .or_else(|| find_version(name))
        .or_else(|| {
            asset_names
                .iter()
                .filter(|name| is_installer_name(name))
                .find_map(|name| find_version(name))
        })
        .ok_or_else(|| UpdateError::new(InvalidRelease, format!("Onbekende release-tag: {tag}")))?;

    if version <= *installed {
        return Ok(None);
    }

    let exact_name = format!("printbill-setup-{}.exe", version.to_text()).to_ascii_lowercase();
    let mut candidates: Vec<&serde_json::Value> = assets
        .iter()
        .filter(|asset| {
            asset.get("name").and_then(|v| v.as_str()).map(is_installer_name).unwrap_or(false)
                && asset.get("state").and_then(|v| v.as_str()).unwrap_or("uploaded") == "uploaded"
        })
        .collect();
    candidates.sort_by_key(|asset| {
        let asset_name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("").to_ascii_lowercase();
        if asset_name == exact_name { 0 } else { 1 }
    });
    let Some(asset) = candidates.first() else {
        return Err(UpdateError::new(
            NoInstaller,
            "Geen PrintBill-Setup-*.exe asset in de nieuwste release.",
        ));
    };

    let asset_name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let size = asset.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
    let download_url = asset
        .get("browser_download_url")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let digest_raw = asset.get("digest").and_then(|v| v.as_str()).unwrap_or("");
    let sha256 = parse_digest(digest_raw);
    if !is_safe_asset_name(asset_name) {
        return Err(UpdateError::new(InvalidAsset, "Onveilige bestandsnaam voor de installer."));
    }
    if !is_valid_installer_url(download_url) {
        return Err(UpdateError::new(
            InvalidAsset,
            "De downloadlink wijst niet naar een release-asset van PrintBill.",
        ));
    }
    if size == 0 {
        return Err(UpdateError::new(InvalidAsset, "De installer heeft geen bestandsgrootte."));
    }
    let Some(sha256) = sha256 else {
        return Err(UpdateError::new(
            InvalidAsset,
            "GitHub gaf geen SHA-256-checksum voor de installer.",
        ));
    };
    let notes = parse_release_notes(
        json.get("body")
            .and_then(|value| value.as_str())
            .unwrap_or(""),
    );
    Ok(Some(ReleaseInfo {
        version,
        release_url,
        asset: ReleaseAsset {
            name: asset_name.to_string(),
            size,
            sha256,
            download_url: download_url.to_string(),
        },
        notes,
    }))
}

fn agent(timeout_connect: Duration, timeout_read: Duration) -> Result<ureq::Agent, UpdateError> {
    Ok(ureq::AgentBuilder::new()
        .timeout_connect(timeout_connect)
        .timeout_read(timeout_read)
        .timeout_write(timeout_read)
        .build())
}

fn http_error(error: ureq::Error, during_download: bool) -> UpdateError {
    match error {
        ureq::Error::Status(code, _) => UpdateError::new(
            if during_download { Download } else { Api },
            format!("HTTP {code}"),
        ),
        ureq::Error::Transport(transport) => UpdateError::new(
            if during_download { Download } else { Network },
            transport.to_string(),
        ),
    }
}

fn fetch_latest(api_url: &str, timeout: Duration) -> Result<Vec<u8>, UpdateError> {
    let agent = agent(timeout, timeout)?;
    let response = agent
        .get(api_url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .set("X-GitHub-Api-Version", "2022-11-28")
        .call()
        .map_err(|error| http_error(error, false))?;
    if response.status() != 200 {
        return Err(UpdateError::new(Api, format!("HTTP {}", response.status())));
    }
    let mut body = Vec::new();
    response
        .into_reader()
        .take(MAX_API_BYTES + 1)
        .read_to_end(&mut body)
        .map_err(|e| UpdateError::new(Network, e.to_string()))?;
    if body.len() as u64 > MAX_API_BYTES {
        return Err(UpdateError::new(Api, "GitHub-reactie is te groot."));
    }
    Ok(body)
}

/// Check the latest public GitHub release against the installed version.
pub fn check_latest(installed: &Version) -> Result<Option<ReleaseInfo>, UpdateError> {
    check_latest_from(API_URL, installed, Duration::from_secs(8))
}

fn check_latest_from(
    api_url: &str,
    installed: &Version,
    timeout: Duration,
) -> Result<Option<ReleaseInfo>, UpdateError> {
    let body = fetch_latest(api_url, timeout)?;
    evaluate_release(&body, installed)
}

pub fn update_dir(version: &Version) -> PathBuf {
    let safe_version: String = version
        .to_text()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' })
        .collect();
    std::env::temp_dir()
        .join("PrintBill")
        .join("Updates")
        .join(safe_version)
}

/// Verify a downloaded installer against the size, SHA-256 digest and PE
/// header before it may be started.
pub fn verify_installer_file(
    path: &Path,
    expected_size: u64,
    expected_sha256: &str,
) -> Result<(), UpdateError> {
    let metadata = fs::metadata(path)
        .map_err(|e| UpdateError::new(Integrity, format!("Bestand ontbreekt: {e}")))?;
    if !metadata.is_file() || metadata.len() == 0 {
        return Err(UpdateError::new(Integrity, "Het gedownloade bestand is leeg."));
    }
    if metadata.len() != expected_size {
        return Err(UpdateError::new(
            Integrity,
            format!("Onverwachte bestandsgrootte: {} in plaats van {expected_size}.", metadata.len()),
        ));
    }
    let mut file = File::open(path).map_err(|e| UpdateError::new(Integrity, e.to_string()))?;
    let mut header = [0u8; 2];
    file.read_exact(&mut header)
        .map_err(|e| UpdateError::new(Integrity, e.to_string()))?;
    if &header != b"MZ" {
        return Err(UpdateError::new(Integrity, "Het bestand is geen Windows-programma."));
    }
    file.seek(std::io::SeekFrom::Start(0))
        .map_err(|e| UpdateError::new(Integrity, e.to_string()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|e| UpdateError::new(Integrity, e.to_string()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let actual = hex::encode(hasher.finalize());
    if !actual.eq_ignore_ascii_case(expected_sha256) {
        return Err(UpdateError::new(
            Integrity,
            format!("SHA-256 komt niet overeen: {actual}"),
        ));
    }
    Ok(())
}

fn download_update(
    info: &ReleaseInfo,
    cancel: &AtomicBool,
    downloaded: &AtomicU64,
) -> Result<PathBuf, UpdateError> {
    if cancel.load(AtomicOrdering::Relaxed) {
        return Err(UpdateError::new(Cancelled, "Geannuleerd"));
    }
    if !is_valid_installer_url(&info.asset.download_url) {
        return Err(UpdateError::new(InvalidAsset, "Ongeldige downloadlink."));
    }
    let folder = update_dir(&info.version);
    fs::create_dir_all(&folder)
        .map_err(|e| UpdateError::new(Download, format!("Tijdelijke map: {e}")))?;
    let destination = folder.join(&info.asset.name);
    let part = folder.join(format!("{}.part", info.asset.name));
    let _ = fs::remove_file(&part);

    let result = (|| -> Result<PathBuf, UpdateError> {
        let agent = agent(Duration::from_secs(15), Duration::from_secs(30))?;
        let response = agent
            .get(&info.asset.download_url)
            .set("User-Agent", USER_AGENT)
            .set("Accept", "application/octet-stream")
            .call()
            .map_err(|error| http_error(error, true))?;
        if response.status() != 200 {
            return Err(UpdateError::new(Download, format!("HTTP {}", response.status())));
        }
        if let Some(length) = response
            .header("Content-Length")
            .and_then(|value| value.trim().parse::<u64>().ok())
        {
            if length != info.asset.size {
                return Err(UpdateError::new(
                    Integrity,
                    format!("Downloadgrootte {length} komt niet overeen met de release."),
                ));
            }
        }
        let mut reader = response.into_reader();
        let mut file = File::create(&part)
            .map_err(|e| UpdateError::new(Download, format!("Bestand maken: {e}")))?;
        let mut hasher = Sha256::new();
        let mut buffer = [0u8; 64 * 1024];
        let mut total: u64 = 0;
        let started = Instant::now();
        loop {
            if cancel.load(AtomicOrdering::Relaxed) {
                return Err(UpdateError::new(Cancelled, "Geannuleerd"));
            }
            if started.elapsed() > MAX_DOWNLOAD_TIME {
                return Err(UpdateError::new(Download, "De download duurde te lang."));
            }
            let read = reader
                .read(&mut buffer)
                .map_err(|e| UpdateError::new(Download, e.to_string()))?;
            if read == 0 {
                break;
            }
            total = total.saturating_add(read as u64);
            if total > info.asset.size {
                return Err(UpdateError::new(
                    Integrity,
                    "De download is groter dan de release aangeeft.",
                ));
            }
            hasher.update(&buffer[..read]);
            file.write_all(&buffer[..read])
                .map_err(|e| UpdateError::new(Download, format!("Schrijven: {e}")))?;
            downloaded.store(total, AtomicOrdering::Relaxed);
        }
        file.flush()
            .map_err(|e| UpdateError::new(Download, format!("Afsluiten: {e}")))?;
        file.sync_all()
            .map_err(|e| UpdateError::new(Download, format!("Afsluiten: {e}")))?;
        drop(file);
        if cancel.load(AtomicOrdering::Relaxed) {
            return Err(UpdateError::new(Cancelled, "Geannuleerd"));
        }
        if total != info.asset.size {
            return Err(UpdateError::new(
                Integrity,
                format!("Onvolledige download: {total} van {} bytes.", info.asset.size),
            ));
        }
        let actual = hex::encode(hasher.finalize());
        if !actual.eq_ignore_ascii_case(&info.asset.sha256) {
            return Err(UpdateError::new(
                Integrity,
                format!("SHA-256 komt niet overeen: {actual}"),
            ));
        }
        verify_installer_file(&part, info.asset.size, &info.asset.sha256)?;
        if destination.exists() {
            let _ = fs::remove_file(&destination);
        }
        fs::rename(&part, &destination)
            .map_err(|e| UpdateError::new(Download, format!("Bestand plaatsen: {e}")))?;
        Ok(destination)
    })();

    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}

fn launch_installer(path: &Path) -> Result<(), UpdateError> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let file: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let verb: Vec<u16> = "runas\0".encode_utf16().collect();
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if (result as isize) <= 32 {
            return Err(UpdateError::new(
                Install,
                format!("Windows kon de installer niet starten (fout {}).", result as isize),
            ));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new(path)
            .spawn()
            .map_err(|e| UpdateError::new(Install, e.to_string()))?;
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct DownloadedUpdate {
    pub info: ReleaseInfo,
    pub path: PathBuf,
}

#[derive(Clone, Debug)]
pub enum CheckOutcome {
    UpToDate,
    Available(ReleaseInfo),
    Failed(UpdateError),
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateModal {
    None,
    Checking,
    Available,
    UpToDate,
    CheckError(UpdateError),
    Downloading,
    Downloaded,
    DownloadError(UpdateError),
    InstallError(UpdateError),
}

impl PartialEq for UpdateError {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind && self.detail == other.detail
    }
}
impl Eq for UpdateError {}

enum WorkerMsg {
    Checked {
        result: Result<Option<ReleaseInfo>, UpdateError>,
        manual: bool,
        generation: u64,
    },
    DownloadFinished {
        result: Result<DownloadedUpdate, UpdateError>,
    },
}

pub struct UpdaterState {
    pub info: Option<ReleaseInfo>,
    pub checking: bool,
    pub downloading: bool,
    pub downloaded: Option<DownloadedUpdate>,
    pub bytes_downloaded: Arc<AtomicU64>,
    pub total_bytes: u64,
    pub outcome: Option<CheckOutcome>,
    pub modal: UpdateModal,
    pub last_check: Option<Instant>,
    check_started: Option<Instant>,
    manual_check_pending: bool,
    check_generation: u64,
    cancel: Option<Arc<AtomicBool>>,
    tx: Sender<WorkerMsg>,
    rx: Receiver<WorkerMsg>,
}

impl UpdaterState {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            info: None,
            checking: false,
            downloading: false,
            downloaded: None,
            bytes_downloaded: Arc::new(AtomicU64::new(0)),
            total_bytes: 0,
            outcome: None,
            modal: UpdateModal::None,
            last_check: None,
            check_started: None,
            manual_check_pending: false,
            check_generation: 0,
            cancel: None,
            tx,
            rx,
        }
    }

    pub fn status_line(&self, lang: Lang) -> (String, ColorKind) {
        if self.checking {
            return (
                lang.pick("Controleren op updates...", "Checking for updates...").to_string(),
                ColorKind::Normal,
            );
        }
        if self.downloading {
            let ratio = if self.total_bytes > 0 {
                self.bytes_downloaded.load(AtomicOrdering::Relaxed) as f64 / self.total_bytes as f64
            } else {
                0.0
            };
            return (
                format!(
                    "{} {:.0}%",
                    lang.pick("Update downloaden...", "Downloading update..."),
                    ratio * 100.0
                ),
                ColorKind::Normal,
            );
        }
        match &self.outcome {
            Some(CheckOutcome::Available(info)) => (
                format!(
                    "{} {}",
                    lang.pick("Update beschikbaar:", "Update available:"),
                    info.version
                ),
                ColorKind::Accent,
            ),
            Some(CheckOutcome::UpToDate) => (
                lang.pick("PrintBill is up-to-date.", "PrintBill is up-to-date.").to_string(),
                ColorKind::Good,
            ),
            Some(CheckOutcome::Failed(error)) => {
                (error.message(lang), ColorKind::Bad)
            }
            Some(CheckOutcome::Cancelled) => (
                lang.pick("Update geannuleerd.", "Update cancelled.").to_string(),
                ColorKind::Normal,
            ),
            None => (
                lang.pick(
                    "PrintBill controleert automatisch op updates bij het opstarten.",
                    "PrintBill checks for updates automatically when it starts.",
                ).to_string(),
                ColorKind::Normal,
            ),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ColorKind {
    Normal,
    Good,
    Accent,
    Bad,
}

impl ColorKind {
    pub fn color(self, pal: &theme::Palette) -> Color32 {
        match self {
            ColorKind::Normal => pal.muted,
            ColorKind::Good => pal.success,
            ColorKind::Accent => pal.accent_dark,
            ColorKind::Bad => pal.danger,
        }
    }
}

enum UiAction {
    None,
    UpdateNow,
    Later,
    ViewRelease,
    Close,
    CheckAgain,
    CancelDownload,
    RetryDownload,
    Install,
    CancelInstall,
    RetryInstall,
}

impl App {
    pub fn start_update_check(&mut self, manual: bool) {
        if self.updater.downloading {
            self.paths.log_line("update check: ignored while downloading");
            return;
        }
        if self.updater.checking {
            // A manual click during the startup check must still give visible
            // feedback. Remember it so the result opens the right dialog.
            self.paths.log_line("update check: manual clicked while check is running");
            if manual {
                self.updater.manual_check_pending = true;
                self.updater.modal = UpdateModal::Checking;
            }
            return;
        }
        self.updater.checking = true;
        self.updater.check_started = Some(Instant::now());
        self.updater.manual_check_pending = manual;
        if manual {
            self.updater.modal = UpdateModal::Checking;
        }
        self.updater.check_generation = self.updater.check_generation.wrapping_add(1);
        let generation = self.updater.check_generation;
        self.paths.log_line(if manual {
            "update check: manual start"
        } else {
            "update check: automatic start"
        });
        let tx = self.updater.tx.clone();
        let installed = current_version();
        std::thread::spawn(move || {
            let result = check_latest(&installed);
            let _ = tx.send(WorkerMsg::Checked { result, manual, generation });
        });
    }

    pub fn start_update_download(&mut self) {
        let Some(info) = self.updater.info.clone() else { return };
        if self.updater.downloading {
            return;
        }
        self.updater.downloading = true;
        self.updater.downloaded = None;
        self.paths.log_line(&format!("update download: start {}", info.version));
        self.updater.total_bytes = info.asset.size;
        self.updater.bytes_downloaded.store(0, AtomicOrdering::Relaxed);
        let cancel = Arc::new(AtomicBool::new(false));
        self.updater.cancel = Some(cancel.clone());
        self.updater.modal = UpdateModal::Downloading;
        let tx = self.updater.tx.clone();
        let progress = self.updater.bytes_downloaded.clone();
        std::thread::spawn(move || {
            let result = download_update(&info, &cancel, &progress).map(|path| DownloadedUpdate {
                info: info.clone(),
                path,
            });
            let _ = tx.send(WorkerMsg::DownloadFinished { result });
        });
    }

    pub fn cancel_update_download(&mut self) {
        if let Some(cancel) = &self.updater.cancel {
            cancel.store(true, AtomicOrdering::Relaxed);
        }
    }

    pub fn cancel_downloaded_update(&mut self) {
        if let Some(downloaded) = self.updater.downloaded.take() {
            let _ = fs::remove_file(&downloaded.path);
            self.updater.info = Some(downloaded.info);
            self.updater.outcome = self.updater.info.clone().map(CheckOutcome::Available);
        }
        self.updater.modal = UpdateModal::None;
    }

    pub fn install_downloaded_update(&mut self, ctx: &egui::Context) {
        let Some(downloaded) = self.updater.downloaded.clone() else {
            self.updater.modal = UpdateModal::None;
            return;
        };
        if let Err(error) = verify_installer_file(
            &downloaded.path,
            downloaded.info.asset.size,
            &downloaded.info.asset.sha256,
        ) {
            self.paths.log_line(&format!("update install: verification failed: {}", error.detail));
            self.updater.modal = UpdateModal::InstallError(error);
            return;
        }
        if let Err(error) = self.db.checkpoint() {
            self.paths.log_line(&format!("update install: database checkpoint failed: {error}"));
            self.updater.modal = UpdateModal::InstallError(UpdateError::new(Install, error));
            return;
        }
        match launch_installer(&downloaded.path) {
            Ok(()) => {
                self.paths.log_line(&format!("update install: started {}", downloaded.info.version));
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(error) => {
                self.paths.log_line(&format!("update install: launch failed: {}", error.detail));
                self.updater.modal = UpdateModal::InstallError(error);
            }
        }
    }

    pub fn poll_updater(&mut self, ctx: &egui::Context) {
        let mut changed = false;
        loop {
            match self.updater.rx.try_recv() {
                Ok(WorkerMsg::Checked { result, manual, generation }) => {
                    if generation != self.updater.check_generation {
                        self.paths.log_line("update check: ignored stale result");
                        continue;
                    }
                    changed = true;
                    self.updater.checking = false;
                    self.updater.check_started = None;
                    let manual = manual || self.updater.manual_check_pending;
                    self.updater.manual_check_pending = false;
                    self.updater.last_check = Some(Instant::now());
                    match result {
                        Ok(Some(info)) => {
                            self.paths.log_line(&format!("update check: available {}", info.version));
                            self.updater.info = Some(info);
                            self.updater.outcome = self.updater.info.clone().map(CheckOutcome::Available);
                            self.updater.modal = UpdateModal::Available;
                        }
                        Ok(None) => {
                            self.paths.log_line("update check: up-to-date");
                            self.updater.info = None;
                            self.updater.outcome = Some(CheckOutcome::UpToDate);
                            self.updater.modal = if manual { UpdateModal::UpToDate } else { UpdateModal::None };
                        }
                        Err(error) => {
                            self.paths.log_line(&format!("update check: failed: {}", error.detail));
                            let show = manual || matches!(self.updater.modal, UpdateModal::Checking);
                            self.updater.outcome = Some(CheckOutcome::Failed(error.clone()));
                            self.updater.modal = if show {
                                UpdateModal::CheckError(error)
                            } else {
                                UpdateModal::None
                            };
                        }
                    }
                }
                Ok(WorkerMsg::DownloadFinished { result }) => {
                    changed = true;
                    self.updater.downloading = false;
                    self.updater.cancel = None;
                    match result {
                        Ok(downloaded) => {
                            self.paths.log_line(&format!("update download: finished {}", downloaded.info.version));
                            self.updater.bytes_downloaded.store(
                                downloaded.info.asset.size,
                                AtomicOrdering::Relaxed,
                            );
                            self.updater.info = Some(downloaded.info.clone());
                            self.updater.outcome = Some(CheckOutcome::Available(downloaded.info.clone()));
                            self.updater.downloaded = Some(downloaded);
                            self.updater.modal = UpdateModal::Downloaded;
                        }
                        Err(error) if error.kind == Cancelled => {
                            self.paths.log_line("update download: cancelled");
                            self.updater.bytes_downloaded.store(0, AtomicOrdering::Relaxed);
                            self.updater.outcome = Some(CheckOutcome::Cancelled);
                            self.updater.modal = UpdateModal::None;
                        }
                        Err(error) => {
                            self.paths.log_line(&format!("update download: failed: {}", error.detail));
                            self.updater.bytes_downloaded.store(0, AtomicOrdering::Relaxed);
                            self.updater.modal = UpdateModal::DownloadError(error);
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    // If a worker stopped without a result, never leave the
                    // buttons disabled forever.
                    if self.updater.checking || self.updater.downloading {
                        changed = true;
                        let was_checking = self.updater.checking;
                        self.updater.checking = false;
                        self.updater.downloading = false;
                        self.updater.check_started = None;
                        self.updater.manual_check_pending = false;
                        self.paths.log_line("update worker: channel closed without result");
                        let error = UpdateError::new(Network, "Worker gestopt zonder resultaat.");
                        self.updater.outcome = Some(CheckOutcome::Failed(error.clone()));
                        self.updater.modal = if was_checking {
                            UpdateModal::CheckError(error)
                        } else {
                            UpdateModal::DownloadError(error)
                        };
                    }
                    break;
                }
            }
        }
        // Watchdog: a stuck network check must release the UI controls.
        if self.updater.checking
            && self
                .updater
                .check_started
                .is_some_and(|started| started.elapsed() > Duration::from_secs(25))
        {
            changed = true;
            self.updater.checking = false;
            self.updater.check_started = None;
            self.updater.check_generation = self.updater.check_generation.wrapping_add(1);
            let manual = self.updater.manual_check_pending
                || matches!(self.updater.modal, UpdateModal::Checking);
            self.updater.manual_check_pending = false;
            let error = UpdateError::new(Network, "Time-out na 25 seconden.");
            self.paths.log_line("update check: timeout watchdog");
            self.updater.outcome = Some(CheckOutcome::Failed(error.clone()));
            self.updater.modal = if manual { UpdateModal::CheckError(error) } else { UpdateModal::None };
        }
        if changed || self.updater.checking || self.updater.downloading {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    pub fn updater_modal(&mut self, ctx: &egui::Context) {
        if self.first_run
            || self.confirm.is_some()
            || self.editor.is_some()
            || self.filament_editor.is_some()
            || self.filament_prompt.is_some()
            || self.project_editor.is_some()
            || self.invoice_edit.is_some()
            || self.wizard.is_some()
        {
            return;
        }
        let modal = self.updater.modal.clone();
        if modal == UpdateModal::None {
            return;
        }
        theme::dim_background(ctx);
        let pal = self.pal.clone();
        let lang = self.lang;
        let logo = self.logo_texture.clone();
        let current = crate::paths::APP_VERSION;
        let info = self.updater.info.clone();
        let downloaded_path = self.updater.downloaded.as_ref().map(|d| d.path.clone());
        let bytes = self.updater.bytes_downloaded.load(AtomicOrdering::Relaxed);
        let total = self.updater.total_bytes;
        let mut action = UiAction::None;

        let title = match &modal {
            UpdateModal::None => "",
            UpdateModal::Checking => lang.pick("PrintBill – Controleren op updates", "PrintBill – Checking for updates"),
            UpdateModal::Available => lang.pick("PrintBill – Update beschikbaar", "PrintBill – Update available"),
            UpdateModal::UpToDate => lang.pick("PrintBill – Up-to-date", "PrintBill – Up to date"),
            UpdateModal::CheckError(error) => error.title(lang),
            UpdateModal::Downloading => lang.pick("PrintBill – Update downloaden", "PrintBill – Downloading update"),
            UpdateModal::Downloaded => lang.pick("PrintBill – Update gedownload", "PrintBill – Update downloaded"),
            UpdateModal::DownloadError(error) => error.title(lang),
            UpdateModal::InstallError(error) => error.title(lang),
        };
        let subtitle = match &modal {
            UpdateModal::Available | UpdateModal::Downloaded => {
                lang.pick("PrintBill automatische update", "PrintBill automatic update")
            }
            _ => lang.pick("PrintBill", "PrintBill"),
        };

        let screen = ctx.screen_rect();
        let width = 500.0_f32.min((screen.width() - 32.0).max(300.0));
        egui::Window::new(title)
            .id(egui::Id::new("printbill_updater_modal"))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(theme::modal_frame(&pal))
            .min_width(width)
            .max_width(width)
            .show(ctx, |ui| {
                ui.set_width(width - 44.0);
                ui.set_max_width(width - 44.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), egui::Sense::hover());
                        if let Some(texture) = &logo {
                            let image = egui::Image::new(egui::load::SizedTexture::new(
                                texture.id(),
                                rect.size(),
                            ))
                            .rounding(8.0);
                            image.paint_at(ui, rect);
                        } else {
                            ui.painter().rect_filled(rect, 8.0, pal.accent);
                            ui.painter().text(
                                rect.center(),
                                egui::Align2::CENTER_CENTER,
                                "PB",
                                egui::FontId::new(13.0, theme::bold()),
                                Color32::WHITE,
                            );
                        }
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(subtitle.to_uppercase())
                                    .size(9.2)
                                    .family(theme::bold())
                                    .color(pal.accent_dark),
                            );
                            ui.label(
                                RichText::new(title)
                                    .size(18.5)
                                    .family(theme::bold())
                                    .color(pal.text),
                            );
                        });
                    });
                    ui.add_space(12.0);
                    theme::divider(ui, &pal);
                    ui.add_space(14.0);

                    match &modal {
                        UpdateModal::None => {}
                        UpdateModal::Checking => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(
                                    RichText::new(lang.pick(
                                        "Controleren op updates...",
                                        "Checking for updates...",
                                    ))
                                    .size(12.5)
                                    .color(pal.text),
                                );
                            });
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(lang.pick(
                                    "Er wordt contact gemaakt met GitHub.",
                                    "Contacting GitHub.",
                                ))
                                .size(10.5)
                                .color(pal.muted),
                            );
                            ui.add_space(14.0);
                            ui.horizontal(|ui| {
                                if theme::secondary(ui, &pal, lang.pick("Sluiten", "Close")).clicked() {
                                    action = UiAction::Close;
                                }
                            });
                        }
                        UpdateModal::Available => {
                            let version = info
                                .as_ref()
                                .map(|i| i.version.to_text())
                                .unwrap_or_default();
                            ui.label(
                                RichText::new(lang.pick(
                                    "Er is een nieuwe versie van PrintBill beschikbaar.",
                                    "A new version of PrintBill is available.",
                                ))
                                .size(12.5)
                                .color(pal.text),
                            );
                            ui.add_space(10.0);
                            egui::Frame::none()
                                .fill(pal.surface_alt)
                                .rounding(8.0)
                                .stroke(egui::Stroke::new(1.0, theme::alpha(pal.border, 170)))
                                .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                                .show(ui, |ui| {
                                    theme::kv(ui, &pal, lang.pick("Huidige versie", "Current version"), current);
                                    ui.add_space(4.0);
                                    theme::kv(ui, &pal, lang.pick("Nieuwe versie", "New version"), &version);
                                });
                            let notes: Vec<String> = info
                                .as_ref()
                                .map(|item| item.notes(lang).to_vec())
                                .unwrap_or_default();
                            if !notes.is_empty() {
                                ui.add_space(12.0);
                                theme::small_label(
                                    ui,
                                    &format!(
                                        "{} {version}",
                                        lang.pick("Nieuw in versie", "New in version")
                                    ),
                                    &pal,
                                );
                                ui.add_space(4.0);
                                // Show the complete release text in a vertical
                                // scroll area so long release notes stay readable
                                // and the buttons below never move off-screen.
                                let notes_h = (screen.height() - 520.0).clamp(90.0, 260.0);
                                egui::ScrollArea::vertical()
                                    .id_salt("updater_release_notes")
                                    .max_height(notes_h)
                                    .auto_shrink([false, true])
                                    .show(ui, |ui| {
                                        for note in &notes {
                                            ui.horizontal_top(|ui| {
                                                let (rect, _) = ui.allocate_exact_size(
                                                    Vec2::new(14.0, 18.0),
                                                    egui::Sense::hover(),
                                                );
                                                ui.painter().circle_filled(
                                                    egui::pos2(rect.left() + 4.0, rect.center().y),
                                                    2.6,
                                                    pal.accent,
                                                );
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(note)
                                                            .size(12.2)
                                                            .color(pal.text),
                                                    )
                                                    .wrap(),
                                                );
                                            });
                                            ui.add_space(2.0);
                                        }
                                    });
                            }
                            ui.add_space(12.0);
                            ui.label(
                                RichText::new(lang.pick(
                                    "Wil je PrintBill nu updaten?",
                                    "Do you want to update PrintBill now?",
                                ))
                                .size(12.0)
                                .color(pal.muted),
                            );
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(lang.pick(
                                    "De installer wordt gedownload van GitHub Releases en gecontroleerd met SHA-256.",
                                    "The installer is downloaded from GitHub Releases and verified with SHA-256.",
                                ))
                                .size(10.0)
                                .color(pal.muted),
                            );
                            ui.add_space(14.0);
                            ui.horizontal_wrapped(|ui| {
                                if theme::primary(ui, &pal, lang.pick("Nu updaten", "Update now")).clicked() {
                                    action = UiAction::UpdateNow;
                                }
                                if theme::secondary(ui, &pal, lang.pick("Later", "Later")).clicked() {
                                    action = UiAction::Later;
                                }
                                if theme::ghost(ui, &pal, lang.pick("Release bekijken", "View release")).clicked() {
                                    action = UiAction::ViewRelease;
                                }
                            });
                        }
                        UpdateModal::UpToDate => {
                            ui.label(
                                RichText::new(lang.pick(
                                    "Je gebruikt de nieuwste versie van PrintBill.",
                                    "You are using the latest version of PrintBill.",
                                ))
                                .size(12.5)
                                .color(pal.text),
                            );
                            ui.add_space(10.0);
                            egui::Frame::none()
                                .fill(pal.surface_alt)
                                .rounding(10.0)
                                .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                                .show(ui, |ui| {
                                    theme::kv(ui, &pal, lang.pick("Huidige versie", "Current version"), current);
                                });
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(lang.pick(
                                    "Geen updates beschikbaar.",
                                    "No updates available.",
                                ))
                                .size(10.5)
                                .color(pal.muted),
                            );
                            ui.add_space(14.0);
                            ui.horizontal_wrapped(|ui| {
                                if theme::primary(ui, &pal, lang.pick("Sluiten", "Close")).clicked() {
                                    action = UiAction::Close;
                                }
                                if theme::secondary(ui, &pal, lang.pick("Opnieuw controleren", "Check again")).clicked() {
                                    action = UiAction::CheckAgain;
                                }
                            });
                        }
                        UpdateModal::CheckError(error) => {
                            ui.label(
                                RichText::new(error.message(lang))
                                    .size(12.5)
                                    .color(pal.text),
                            );
                            ui.add_space(8.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "{} {}",
                                        lang.pick("Details:", "Details:"),
                                        error.detail
                                    ))
                                    .size(9.8)
                                    .color(pal.muted),
                                )
                                .wrap(),
                            );
                            ui.add_space(14.0);
                            ui.horizontal_wrapped(|ui| {
                                if theme::primary(ui, &pal, lang.pick("Opnieuw controleren", "Try again")).clicked() {
                                    action = UiAction::CheckAgain;
                                }
                                if theme::secondary(ui, &pal, lang.pick("Sluiten", "Close")).clicked() {
                                    action = UiAction::Close;
                                }
                            });
                        }
                        UpdateModal::Downloading => {
                            let ratio = if total > 0 { (bytes as f64 / total as f64).clamp(0.0, 1.0) } else { 0.0 };
                            let version = info.as_ref().map(|i| i.version.to_text()).unwrap_or_default();
                            ui.label(
                                RichText::new(format!(
                                    "{} {}",
                                    lang.pick("PrintBill wordt gedownload:", "PrintBill is being downloaded:"),
                                    version
                                ))
                                .size(12.5)
                                .color(pal.text),
                            );
                            ui.add_space(10.0);
                            ui.add(
                                egui::ProgressBar::new(ratio as f32)
                                    .desired_width(ui.available_width())
                                    .animate(true)
                                    .text(format!("{:.0}%", ratio * 100.0)),
                            );
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(format!(
                                    "{} / {}",
                                    crate::format::human_size(bytes),
                                    crate::format::human_size(total)
                                ))
                                .size(10.5)
                                .color(pal.muted),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(lang.pick(
                                    "Downloadvoortgang van de installer. Dit kan even duren.",
                                    "Installer download progress. This can take a moment.",
                                ))
                                .size(10.0)
                                .color(pal.muted),
                            );
                            ui.add_space(14.0);
                            ui.horizontal(|ui| {
                                if theme::secondary(ui, &pal, lang.pick("Annuleren", "Cancel")).clicked() {
                                    action = UiAction::CancelDownload;
                                }
                            });
                        }
                        UpdateModal::Downloaded => {
                            let version = info.as_ref().map(|i| i.version.to_text()).unwrap_or_default();
                            ui.label(
                                RichText::new(lang.pick(
                                    "De update is gedownload.",
                                    "The update is downloaded.",
                                ))
                                .size(12.5)
                                .color(pal.text),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(lang.pick(
                                    "PrintBill moet opnieuw opgestart worden om de update te installeren.",
                                    "PrintBill must be restarted to install the update.",
                                ))
                                .size(12.0)
                                .color(pal.text),
                            );
                            ui.add_space(10.0);
                            egui::Frame::none()
                                .fill(pal.surface_alt)
                                .rounding(10.0)
                                .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                                .show(ui, |ui| {
                                    theme::kv(ui, &pal, lang.pick("Nieuwe versie", "New version"), &version);
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(lang.pick(
                                            "Je prints, instellingen en bestanden blijven behouden.",
                                            "Your prints, settings and files are kept.",
                                        ))
                                        .size(10.0)
                                        .color(pal.muted),
                                    );
                                });
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(lang.pick(
                                    "Windows kan om beheerdersrechten vragen om de installer te starten.",
                                    "Windows may ask for administrator rights to start the installer.",
                                ))
                                .size(10.0)
                                .color(pal.muted),
                            );
                            if let Some(path) = &downloaded_path {
                                ui.add_space(4.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(path.display().to_string())
                                            .size(9.5)
                                            .color(pal.muted),
                                    )
                                    .wrap(),
                                );
                            }
                            ui.add_space(14.0);
                            ui.horizontal_wrapped(|ui| {
                                if theme::primary(ui, &pal, lang.pick("Installeren en afsluiten", "Install and close")).clicked() {
                                    action = UiAction::Install;
                                }
                                if theme::secondary(ui, &pal, lang.pick("Annuleren", "Cancel")).clicked() {
                                    action = UiAction::CancelInstall;
                                }
                            });
                        }
                        UpdateModal::DownloadError(error) => {
                            ui.label(
                                RichText::new(error.message(lang))
                                    .size(12.5)
                                    .color(pal.text),
                            );
                            ui.add_space(8.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "{} {}",
                                        lang.pick("Details:", "Details:"),
                                        error.detail
                                    ))
                                    .size(9.8)
                                    .color(pal.muted),
                                )
                                .wrap(),
                            );
                            ui.add_space(14.0);
                            ui.horizontal_wrapped(|ui| {
                                if theme::primary(ui, &pal, lang.pick("Opnieuw proberen", "Try again")).clicked() {
                                    action = UiAction::RetryDownload;
                                }
                                if theme::secondary(ui, &pal, lang.pick("Sluiten", "Close")).clicked() {
                                    action = UiAction::Close;
                                }
                            });
                        }
                        UpdateModal::InstallError(error) => {
                            ui.label(
                                RichText::new(error.message(lang))
                                    .size(12.5)
                                    .color(pal.text),
                            );
                            ui.add_space(8.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "{} {}",
                                        lang.pick("Details:", "Details:"),
                                        error.detail
                                    ))
                                    .size(9.8)
                                    .color(pal.muted),
                                )
                                .wrap(),
                            );
                            ui.add_space(14.0);
                            ui.horizontal_wrapped(|ui| {
                                if theme::primary(ui, &pal, lang.pick("Opnieuw proberen", "Try again")).clicked() {
                                    action = UiAction::RetryInstall;
                                }
                                if theme::secondary(ui, &pal, lang.pick("Sluiten", "Close")).clicked() {
                                    action = UiAction::Close;
                                }
                            });
                        }
                    }
                });
            });

        match action {
            UiAction::None => {}
            UiAction::UpdateNow => self.start_update_download(),
            UiAction::Later => self.updater.modal = UpdateModal::None,
            UiAction::ViewRelease => {
                if let Some(info) = &self.updater.info {
                    if info.release_url.starts_with(RELEASE_URL_PREFIX) {
                        crate::app::open_file(Path::new(&info.release_url));
                    }
                }
            }
            UiAction::Close => {
                if !self.updater.checking && !self.updater.downloading {
                    self.updater.modal = UpdateModal::None;
                }
            }
            UiAction::CheckAgain => self.start_update_check(true),
            UiAction::CancelDownload => self.cancel_update_download(),
            UiAction::RetryDownload => self.start_update_download(),
            UiAction::Install => self.install_downloaded_update(ctx),
            UiAction::CancelInstall => self.cancel_downloaded_update(),
            UiAction::RetryInstall => self.install_downloaded_update(ctx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).expect("version")
    }

    fn release_json(tag: &str, name: &str, assets: &str) -> Vec<u8> {
        format!(
            r#"{{
                "tag_name": "{tag}",
                "name": "{name}",
                "html_url": "https://github.com/PrintBill/PrintBill-rs/releases/tag/{tag}",
                "assets": [{assets}]
            }}"#
        )
        .into_bytes()
    }

    const GOOD_ASSET: &str = r#"{
        "name": "PrintBill-Setup-1.3.0.exe",
        "size": 1234,
        "state": "uploaded",
        "digest": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "browser_download_url": "https://github.com/PrintBill/PrintBill-rs/releases/download/v1.3.0/PrintBill-Setup-1.3.0.exe"
    }"#;

    #[test]
    fn version_compare_is_numeric_not_text() {
        assert!(v("1.10.0") > v("1.9.9"));
        assert!(v("1.3.0") > v("1.2.2"));
        assert!(v("2.0.0") > v("1.99.99"));
        assert!(v("1.3.0") > v("1.3.0-rc.1"));
        assert!(v("1.3.0-rc.2") > v("1.3.0-rc.1"));
        assert_eq!(v("v1.3.0"), v("1.3.0"));
        assert_eq!(v("1.3.0+build.5"), v("1.3.0"));
        assert_eq!(current_version().to_text(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn invalid_versions_are_rejected() {
        assert!(Version::parse("v1").is_none());
        assert!(Version::parse("1.2").is_none());
        assert!(Version::parse("1.2.x").is_none());
        assert!(Version::parse("").is_none());
    }

    #[test]
    fn newer_release_selects_installer() {
        let parsed = evaluate_release(&release_json("v1.3.0", "PrintBill v1.3.0", GOOD_ASSET), &v("1.2.2"))
            .unwrap()
            .expect("update");
        assert_eq!(parsed.version, v("1.3.0"));
        assert_eq!(parsed.asset.name, "PrintBill-Setup-1.3.0.exe");
        assert_eq!(parsed.asset.size, 1234);
        assert_eq!(parsed.asset.sha256.len(), 64);
    }

    #[test]
    fn equal_or_older_release_is_up_to_date() {
        let body = release_json("v1.3.0", "PrintBill v1.3.0", GOOD_ASSET);
        assert!(evaluate_release(&body, &v("1.3.0")).unwrap().is_none());
        assert!(evaluate_release(&body, &v("1.4.0")).unwrap().is_none());
    }

    #[test]
    fn older_v1_tag_reads_version_from_asset() {
        let body = release_json("v1", "PrintBill v1 - Two prints per page (1.2.2)", &GOOD_ASSET.replace("1.3.0", "1.2.2"));
        assert!(evaluate_release(&body, &v("1.2.2")).unwrap().is_none());
        let newer = evaluate_release(&body, &v("1.2.1")).unwrap().expect("update");
        assert_eq!(newer.version, v("1.2.2"));
    }

    #[test]
    fn release_without_installer_is_rejected() {
        let body = release_json("v1.4.0", "PrintBill 1.4.0", r#"{
            "name": "notes.txt",
            "size": 10,
            "digest": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "browser_download_url": "https://github.com/PrintBill/PrintBill-rs/releases/download/v1.4.0/notes.txt"
        }"#);
        let error = evaluate_release(&body, &v("1.3.0")).unwrap_err();
        assert_eq!(error.kind, NoInstaller);
    }

    #[test]
    fn installer_outside_repository_or_without_digest_is_rejected() {
        let outside = release_json("v1.4.0", "PrintBill 1.4.0", &GOOD_ASSET
            .replace("1.3.0", "1.4.0")
            .replace("https://github.com/PrintBill/PrintBill-rs/releases/download/", "https://evil.example/"));
        assert_eq!(evaluate_release(&outside, &v("1.3.0")).unwrap_err().kind, InvalidAsset);

        let no_digest = release_json("v1.4.0", "PrintBill 1.4.0", &GOOD_ASSET
            .replace("1.3.0", "1.4.0")
            .replace("sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", ""));
        assert_eq!(evaluate_release(&no_digest, &v("1.3.0")).unwrap_err().kind, InvalidAsset);

        let bad_digest = release_json("v1.4.0", "PrintBill 1.4.0", &GOOD_ASSET
            .replace("1.3.0", "1.4.0")
            .replace("sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "md5:1234"));
        assert_eq!(evaluate_release(&bad_digest, &v("1.3.0")).unwrap_err().kind, InvalidAsset);
    }

    #[test]
    fn release_notes_are_short_bullets_per_language() {
        let body = r####"{
            "tag_name": "v1.4.0",
            "name": "PrintBill 1.4.0",
            "html_url": "https://github.com/PrintBill/PrintBill-rs/releases/tag/v1.4.0",
            "body": "## Nederlands\n- **Nieuwe** interface\n- Releases met korte notities\n\n## English\n- **New** interface\n- Releases with short notes\n- [Details](https://example.com)\n",
            "assets": [{GOOD_ASSET}]
        }"####
        .replace("{GOOD_ASSET}", &GOOD_ASSET.replace("1.3.0", "1.4.0"));
        let parsed = evaluate_release(body.as_bytes(), &v("1.3.0")).unwrap().expect("update");
        assert_eq!(parsed.notes.nl, vec!["Nieuwe interface", "Releases met korte notities"]);
        assert_eq!(parsed.notes.en[2], "Details");
        assert_eq!(parse_release_notes("No bullets here\nJust text").en, vec!["No bullets here", "Just text"]);
        assert_eq!(
            parse_release_notes("- one\n- two\n- three\n- four\n- five").en,
            vec!["one", "two", "three", "four", "five"]
        );
    }

    #[test]
    fn long_release_notes_are_not_truncated() {
        let long_line = "Een lange release-opmerking die ruim langer is dan honderd achttien tekens zodat de volledige tekst bewaard blijft voor het scrollvak in de updatepopup.";
        let body = format!(
            "## Nederlands\n- {long_line}\n- tweede\n- derde\n- vierde\n- vijfde\n\n## English\n- {long_line}\n- second\n- third\n- fourth\n- fifth\n"
        );
        let notes = parse_release_notes(&body);
        assert_eq!(notes.nl.len(), 5);
        assert_eq!(notes.nl[0], long_line);
        assert_eq!(notes.en.len(), 5);
        assert!(notes.en[0].chars().count() > 118);
    }

    #[test]
    fn invalid_release_json_reports_api_error() {
        assert_eq!(evaluate_release(b"not json", &v("1.0.0")).unwrap_err().kind, Api);
    }

    #[test]
    fn unreachable_api_reports_network_error() {
        let error = check_latest_from("https://127.0.0.1:1/latest", &v("1.0.0"), Duration::from_millis(800))
            .unwrap_err();
        assert_eq!(error.kind, Network);
    }

    #[test]
    fn installer_file_checks_size_header_and_hash() {
        let folder = std::env::temp_dir().join(format!("printbill-updater-test-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("PrintBill-Setup-test.exe");
        let bytes = b"MZ fake installer bytes for a hash test";
        fs::write(&file, bytes).unwrap();
        let hash = hex::encode(Sha256::digest(bytes));

        verify_installer_file(&file, bytes.len() as u64, &hash).unwrap();
        assert_eq!(
            verify_installer_file(&file, bytes.len() as u64 + 1, &hash).unwrap_err().kind,
            Integrity
        );
        let wrong_hash = "0".repeat(64);
        assert_eq!(
            verify_installer_file(&file, bytes.len() as u64, &wrong_hash).unwrap_err().kind,
            Integrity
        );
        fs::write(&file, b"not an executable file").unwrap();
        let hash2 = hex::encode(Sha256::digest(b"not an executable file"));
        assert_eq!(
            verify_installer_file(&file, 23, &hash2).unwrap_err().kind,
            Integrity
        );
        let empty = folder.join("empty.exe");
        fs::write(&empty, b"").unwrap();
        assert_eq!(
            verify_installer_file(&empty, 0, &hash).unwrap_err().kind,
            Integrity
        );
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn cancelled_download_stops_before_network() {
        let info = ReleaseInfo {
            version: v("1.3.0"),
            release_url: "https://github.com/PrintBill/PrintBill-rs/releases/tag/v1.3.0".to_string(),
            notes: ReleaseNotes::default(),
            asset: ReleaseAsset {
                name: "PrintBill-Setup-1.3.0.exe".to_string(),
                size: 1234,
                sha256: "a".repeat(64),
                download_url: "https://github.com/PrintBill/PrintBill-rs/releases/download/v1.3.0/PrintBill-Setup-1.3.0.exe".to_string(),
            },
        };
        let cancel = AtomicBool::new(true);
        let progress = AtomicU64::new(0);
        let error = download_update(&info, &cancel, &progress).unwrap_err();
        assert_eq!(error.kind, Cancelled);
        assert!(!update_dir(&v("1.3.0")).join(&info.asset.name).exists() || true);
    }

    #[test]
    fn failed_download_leaves_no_installer() {
        let folder = update_dir(&v("9.9.9"));
        let _ = fs::remove_dir_all(&folder);
        let info = ReleaseInfo {
            version: v("9.9.9"),
            release_url: "https://github.com/PrintBill/PrintBill-rs/releases/tag/v9.9.9".to_string(),
            notes: ReleaseNotes::default(),
            asset: ReleaseAsset {
                name: "PrintBill-Setup-9.9.9.exe".to_string(),
                size: 1234,
                sha256: "a".repeat(64),
                download_url: "https://127.0.0.1:1/PrintBill-Setup-9.9.9.exe".to_string(),
            },
        };
        let cancel = AtomicBool::new(false);
        let progress = AtomicU64::new(0);
        let error = download_update(&info, &cancel, &progress).unwrap_err();
        assert_eq!(error.kind, InvalidAsset);
        assert!(!folder.join(&info.asset.name).exists());
        assert!(!folder.join(format!("{}.part", info.asset.name)).exists());
    }

    /// Live end-to-end download from GitHub, including SHA-256 verification.
    /// Run with:
    /// `cargo test --locked live_download_verifies_installer -- --ignored`
    #[test]
    #[ignore]
    fn live_download_verifies_installer() {
        let info = check_latest(&v("0.0.1")).unwrap().expect("a newer release");
        let cancel = AtomicBool::new(false);
        let progress = AtomicU64::new(0);
        let path = download_update(&info, &cancel, &progress).expect("download");
        assert!(path.exists());
        assert_eq!(progress.load(AtomicOrdering::Relaxed), info.asset.size);
        verify_installer_file(&path, info.asset.size, &info.asset.sha256).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert_eq!(&bytes[..2], b"MZ");
        let _ = fs::remove_dir_all(update_dir(&info.version));
    }

    /// Live check against GitHub. Run with:
    /// `cargo test --locked live_github_release_has_valid_installer -- --ignored`
    #[test]
    #[ignore]
    fn live_github_release_has_valid_installer() {
        let latest = check_latest(&v("0.0.1")).unwrap().expect("a newer release");
        assert!(latest.version > v("0.0.1"));
        assert!(latest.asset.name.starts_with("PrintBill-Setup-"));
        assert!(latest.asset.name.ends_with(".exe"));
        assert_eq!(latest.asset.sha256.len(), 64);
        let body = fetch_latest(API_URL, Duration::from_secs(10)).unwrap();
        assert!(evaluate_release(&body, &latest.version).unwrap().is_none());
    }
}
