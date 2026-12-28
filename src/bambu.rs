//! Automatic import of Bambu Studio slicing results.
//!
//! Bambu Studio has no API, plugin hook or event for "slicing finished". What
//! it does do, on every slice and before anything is saved or exported, is
//! write the result to its working folder:
//!
//! ```text
//! %TEMP%\bamboo_model\<date>\<time>#<pid>#<id>\
//!     Metadata\.<pid>.<n>.gcode   finished slice of one plate (.tmp + rename)
//!     .3mf                        backup of unsaved changes, about 1 s later
//!     origin.txt                  path of the saved project, if there is one
//! ```
//!
//! That folder is wiped as soon as the project is closed, so a slice is first
//! copied to PrintBill's own `Queue` folder and only then imported. Verified
//! with Bambu Studio 02.09.02.62.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use quick_xml::events::Event;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::db::{Db, DbResult};
use crate::import;
use crate::models::{PrintJob, SliceJob};
use crate::paths::Paths;
use crate::settings::AppSettings;
use crate::three_mf::{self, attr, local_name, ParsedFilament, ParsedPlate, ThreeMfData};

/// Session folder used by the "test the connection" button.
pub const SELF_TEST: &str = "PrintBill_selftest";
/// How long to wait for Bambu Studio to write the project next to the slice.
/// The backup appears about one second after slicing, if there is going to be one.
const BACKUP_TIMEOUT: Duration = Duration::from_secs(4);
const LINK_TIMEOUT: Duration = Duration::from_secs(20);

/// Folder in which Bambu Studio keeps its open projects.
pub fn watch_root() -> PathBuf {
    match std::env::var_os("PRINTBILL_BAMBU_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => std::env::temp_dir().join("bamboo_model"),
    }
}

/// Path of the installed Bambu Studio, when it can be found.
pub fn find_installation() -> Option<PathBuf> {
    ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .iter()
        .filter_map(std::env::var_os)
        .flat_map(|base| {
            let base = PathBuf::from(base);
            [base.join("Bambu Studio"), base.join("Programs").join("Bambu Studio")]
        })
        .map(|folder| folder.join("bambu-studio.exe"))
        .find(|exe| exe.is_file())
}

/// Unix time from which slices count. Set on first use, so that enabling the
/// integration does not import work the user already administered.
pub fn active_since(db: &Db) -> i64 {
    if let Some(value) = db.all_settings().get("bambu.since").and_then(|v| v.parse().ok()) {
        return value;
    }
    restart_since(db)
}

/// Skip everything that was sliced before now.
pub fn restart_since(db: &Db) -> i64 {
    let now = chrono::Local::now().timestamp();
    let _ = db.set_settings(&[("bambu.since".to_string(), now.to_string())]);
    now
}

/// Offer a small slice to the companion. It answers with an `ok` file next to
/// it, which proves that detection and reading work on this computer.
pub fn start_self_test() -> std::io::Result<PathBuf> {
    let folder = watch_root().join(SELF_TEST).join(format!("{}", std::process::id()));
    std::fs::create_dir_all(folder.join("Metadata"))?;
    std::fs::write(
        folder.join("Metadata").join(".1.0.gcode"),
        "; BambuStudio self-test\n; model printing time: 1m; total estimated time: 1m\n\
         ; total filament weight [g] : 1.00\n; EXECUTABLE_BLOCK_START\n; EXECUTABLE_BLOCK_END\n",
    )?;
    Ok(folder)
}

pub fn end_self_test() {
    let _ = std::fs::remove_dir_all(watch_root().join(SELF_TEST));
}

// -- reading a slice -----------------------------------------------------

/// Everything that is known about one finished slice.
#[derive(Clone, Debug, Default)]
pub struct Slice {
    pub session: String,
    pub slot: String,
    pub hash: String,
    pub sliced_at: String,
    pub data: ThreeMfData,
    pub object_ids: Vec<i64>,
    pub object_names: Vec<String>,
    pub object_count: usize,
    pub project_path: String,
    pub linked: bool,
    pub details: BTreeMap<String, String>,
    pub thumbnail_path: String,
}

fn split_config(value: &str) -> Vec<String> {
    let separator = if value.contains(';') { ';' } else { ',' };
    value.split(separator).map(|part| part.trim().trim_matches('"').to_string()).collect()
}

fn numbers(value: &str) -> Vec<f64> {
    value.split(',').filter_map(|part| part.trim().parse().ok()).collect()
}

/// Bambu Studio numbers the objects anew each time a project is opened. Without
/// those numbers the same slice always gives the same hash.
fn is_object_number(line: &[u8]) -> bool {
    let has = |word: &[u8]| line.windows(word.len()).any(|part| part == word);
    line.starts_with(b";") && (has(b"OBJECT_ID:") || has(b"label id:"))
}

pub fn gcode_hash(reader: impl std::io::Read) -> std::io::Result<String> {
    let mut reader = BufReader::new(reader);
    let mut hasher = Sha256::new();
    let mut line = Vec::new();
    while reader.read_until(b'\n', &mut line)? > 0 {
        if !is_object_number(&line) {
            hasher.update(&line);
        }
        line.clear();
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Read a finished plate. Returns `Ok(None)` when the end marker is missing,
/// which means that the file is not complete.
pub fn read_gcode(path: &Path) -> Result<Option<Slice>, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("Could not read the slice: {e}"))?;
    let mut reader = BufReader::with_capacity(1 << 18, file);
    let mut header: HashMap<String, String> = HashMap::new();
    let mut slicer = String::new();
    let mut ids: BTreeSet<i64> = BTreeSet::new();
    let mut hasher = Sha256::new();
    let mut preview = Preview::default();
    let mut executable = false;
    let mut complete = false;
    let mut line = Vec::new();
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line).map_err(|e| format!("Could not read the slice: {e}"))? == 0 {
            break;
        }
        if !is_object_number(&line) {
            hasher.update(&line);
        }
        let text = String::from_utf8_lossy(&line);
        let text = text.trim();
        if !executable {
            let Some(comment) = text.strip_prefix(';').map(str::trim) else { continue };
            if comment == "EXECUTABLE_BLOCK_START" {
                executable = true;
            } else if let Some(version) = comment.strip_prefix("BambuStudio ") {
                slicer = version.trim().to_string();
            } else if comment.starts_with("model printing time") {
                for part in comment.split(';') {
                    if let Some((key, value)) = part.split_once(':') {
                        header.insert(key.trim().to_string(), value.trim().to_string());
                    }
                }
            } else if let Some((key, value)) = comment.split_once(" = ").or_else(|| comment.split_once(':')) {
                header.entry(key.trim().to_string()).or_insert_with(|| value.trim().to_string());
            }
            continue;
        }
        if let Some(id) = text.strip_prefix("; OBJECT_ID:") {
            ids.extend(id.trim().parse::<i64>());
        } else if text == "; EXECUTABLE_BLOCK_END" {
            complete = true;
        } else {
            preview.feed(text);
        }
    }
    if !complete {
        return Ok(None);
    }

    let get = |key: &str| header.get(key).cloned().unwrap_or_default();
    let list = |key: &str| split_config(&get(key));
    let at = |values: &[String], index: usize| values.get(index).cloned().unwrap_or_default();
    let grams = numbers(&get("total filament weight [g]"));
    let lengths = numbers(&get("total filament length [mm]"));
    let used: Vec<usize> = numbers(&get("filament")).iter().map(|n| (*n as usize).max(1) - 1).collect();
    let (types, colours) = (list("filament_type"), list("filament_colour"));
    let (vendors, ids_list, names) = (list("filament_vendor"), list("filament_ids"), list("filament_settings_id"));

    let mut data = ThreeMfData {
        slicer_version: slicer,
        printer_model: get("printer_model"),
        is_sliced: true,
        plate_count: 1,
        print_time_seconds: three_mf::parse_duration(&get("total estimated time")).unwrap_or(0.0).round() as i64,
        ..Default::default()
    };
    for (position, weight) in grams.iter().enumerate() {
        // Older versions leave the list of used filaments out.
        let slot = used.get(position).copied().unwrap_or(position);
        data.filaments.push(ParsedFilament {
            filament_type: at(&types, slot),
            brand: at(&vendors, slot),
            color_hex: three_mf::normalize_color(&at(&colours, slot)),
            name: three_mf::clean_profile_name(&at(&names, slot)),
            grams: *weight,
            meters: lengths.get(position).map(|mm| (mm / 10.0).round() / 100.0).unwrap_or(0.0),
            tray_info_idx: at(&ids_list, slot),
            filament_id: at(&ids_list, slot),
            ..Default::default()
        });
    }
    data.total_grams = grams.iter().sum();
    if data.print_time_seconds <= 0 || data.total_grams <= 0.0 {
        return Err("The slice contains no print time or filament weight.".to_string());
    }
    data.thumbnail_bytes = preview.render(&colours);

    let mut details = BTreeMap::new();
    for (key, source) in [
        ("layer_height", "layer_height"),
        ("layers", "total layer number"),
        ("nozzle", "nozzle_diameter"),
        ("infill", "sparse_infill_density"),
        ("print_profile", "print_settings_id"),
        ("printer_profile", "printer_settings_id"),
        ("bed_type", "curr_bed_type"),
        ("supports", "enable_support"),
    ] {
        let value = get(source);
        if !value.is_empty() {
            details.insert(key.to_string(), value);
        }
    }
    Ok(Some(Slice {
        hash: hex::encode(hasher.finalize()),
        object_ids: ids.into_iter().collect(),
        details,
        data,
        ..Default::default()
    }))
}

// -- preview -------------------------------------------------------------

/// Draws the plate from its own toolpaths. Bambu Studio does not store a
/// picture next to an unsaved slice, but the outer walls and top surfaces show
/// exactly what will be printed, in the colours of the filaments.
#[derive(Default)]
struct Preview {
    x: f32,
    y: f32,
    z: f32,
    tool: u8,
    visible: bool,
    segments: Vec<([i16; 5], u8)>,
}

impl Preview {
    /// shortcut: very large plates stop collecting here, so their preview may
    /// miss the top; thin out the lines if that ever shows.
    const MAX_SEGMENTS: usize = 4_000_000;

    fn feed(&mut self, line: &str) {
        if let Some(feature) = line.strip_prefix("; FEATURE:") {
            self.visible = matches!(
                feature.trim(),
                "Outer wall" | "Overhang wall" | "Top surface" | "Bottom surface"
            );
            return;
        }
        let mut words = line.split(';').next().unwrap_or("").split_ascii_whitespace();
        let Some(command) = words.next() else { return };
        if let Some(tool) = command.strip_prefix('T').and_then(|t| t.parse::<u16>().ok()) {
            if tool < 64 {
                self.tool = tool as u8;
            }
            return;
        }
        if !matches!(command, "G0" | "G1" | "G2" | "G3") {
            return;
        }
        let (mut x, mut y, mut i, mut j, mut e) = (self.x, self.y, 0.0, 0.0, 0.0);
        for word in words {
            let Some(value) = word.get(1..).and_then(|v| v.parse::<f32>().ok()) else { continue };
            match word.as_bytes()[0] {
                b'X' => x = value,
                b'Y' => y = value,
                b'Z' => self.z = value,
                b'I' => i = value,
                b'J' => j = value,
                b'E' => e = value,
                _ => {}
            }
        }
        if e > 0.0 && self.visible && self.segments.len() < Self::MAX_SEGMENTS {
            if matches!(command, "G2" | "G3") {
                self.arc(x, y, i, j, command == "G2");
            } else if (x, y) != (self.x, self.y) {
                self.segment(x, y);
            }
        }
        (self.x, self.y) = (x, y);
    }

    fn segment(&mut self, x: f32, y: f32) {
        // 0.02 mm steps: less than half the memory, invisible in the picture.
        self.segments.push(([self.x, self.y, x, y, self.z].map(|v| (v * 50.0) as i16), self.tool));
        (self.x, self.y) = (x, y);
    }

    fn arc(&mut self, x: f32, y: f32, i: f32, j: f32, clockwise: bool) {
        let (cx, cy, radius) = (self.x + i, self.y + j, i.hypot(j));
        let start = (self.y - cy).atan2(self.x - cx);
        let mut sweep = (y - cy).atan2(x - cx) - start;
        let turn = std::f32::consts::TAU;
        if clockwise && sweep >= 0.0 {
            sweep -= turn;
        } else if !clockwise && sweep <= 0.0 {
            sweep += turn;
        }
        let steps = ((sweep.abs() * radius / 0.8).ceil() as i32).clamp(1, 48);
        for step in 1..steps {
            let angle = start + sweep * step as f32 / steps as f32;
            self.segment(cx + radius * angle.cos(), cy + radius * angle.sin());
        }
        self.segment(x, y);
    }

    fn render(&self, colours: &[String]) -> Option<Vec<u8>> {
        const SIZE: u32 = 512;
        // Isometric view from the front right, slightly above.
        let project = |x: f32, y: f32, z: f32| ((x - y) * 0.866, -(x + y) * 0.42 - z * 0.9);
        let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for (line, _) in &self.segments {
            let [x0, y0, x1, y1, z] = line.map(|v| v as f32 / 50.0);
            for (x, y) in [project(x0, y0, z), project(x1, y1, z)] {
                bounds = [bounds[0].min(x), bounds[1].min(y), bounds[2].max(x), bounds[3].max(y)];
            }
        }
        let extent = (bounds[2] - bounds[0]).max(bounds[3] - bounds[1]);
        if !extent.is_finite() || extent <= 0.1 {
            return None;
        }
        let scale = SIZE as f32 * 0.88 / extent;
        let offset_x = (SIZE as f32 - (bounds[2] - bounds[0]) * scale) / 2.0 - bounds[0] * scale;
        let offset_y = (SIZE as f32 - (bounds[3] - bounds[1]) * scale) / 2.0 - bounds[1] * scale;
        let palette: Vec<[f32; 3]> = colours
            .iter()
            .map(|hex| {
                let (r, g, b) = crate::format::parse_hex_rgb(&three_mf::normalize_color(hex)).unwrap_or((128, 128, 128));
                // Keep black filament readable: lift the darkest tones a little.
                [r, g, b].map(|c| 26.0 + c as f32 * 0.89)
            })
            .collect();
        let mut image = image::RgbaImage::new(SIZE, SIZE);
        let radius = (0.24 * scale).clamp(0.8, 5.0);
        // Layers come bottom to top, so later lines correctly cover earlier ones.
        for (line, tool) in &self.segments {
            let [x0, y0, x1, y1, z] = line.map(|v| v as f32 / 50.0);
            let (ax, ay) = project(x0, y0, z);
            let (bx, by) = project(x1, y1, z);
            let (ax, ay) = (ax * scale + offset_x, ay * scale + offset_y);
            let (bx, by) = (bx * scale + offset_x, by * scale + offset_y);
            let length = (x1 - x0).hypot(y1 - y0).max(0.001);
            let light = 0.70 + 0.30 * ((x1 - x0) / length).abs();
            let base = palette.get(*tool as usize).copied().unwrap_or([128.0; 3]);
            let pixel = image::Rgba([(base[0] * light) as u8, (base[1] * light) as u8, (base[2] * light) as u8, 255]);
            let steps = ((bx - ax).hypot(by - ay)).ceil().max(1.0);
            for step in 0..=steps as i32 {
                let t = step as f32 / steps;
                let (px, py) = (ax + (bx - ax) * t, ay + (by - ay) * t);
                for qy in (py - radius).round() as i32..=(py + radius).round() as i32 {
                    for qx in (px - radius).round() as i32..=(px + radius).round() as i32 {
                        if (0..SIZE as i32).contains(&qx) && (0..SIZE as i32).contains(&qy) {
                            image.put_pixel(qx as u32, qy as u32, pixel);
                        }
                    }
                }
            }
        }
        let small = image::imageops::resize(&image, 256, 256, image::imageops::FilterType::Triangle);
        let mut png = std::io::Cursor::new(Vec::new());
        small.write_to(&mut png, image::ImageOutputFormat::Png).ok()?;
        Some(png.into_inner())
    }
}

// -- linking a slice to its project --------------------------------------

#[derive(Default)]
struct ProjectPlate {
    index: i64,
    name: String,
    instances: Vec<(i64, i64)>,
}

/// Read object names and the plate layout from `model_settings.config`.
fn parse_project(text: &str) -> (HashMap<i64, String>, Vec<ProjectPlate>) {
    let mut reader = quick_xml::Reader::from_str(text);
    let mut names: HashMap<i64, String> = HashMap::new();
    let mut plates: Vec<ProjectPlate> = Vec::new();
    let mut path: Vec<String> = Vec::new();
    let mut object = 0;
    loop {
        let (element, empty) = match reader.read_event() {
            Ok(Event::Start(element)) => (element, false),
            Ok(Event::Empty(element)) => (element, true),
            Ok(Event::End(_)) => {
                path.pop();
                continue;
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => continue,
        };
        let tag = local_name(element.name().as_ref());
        let parent = path.last().map(String::as_str).unwrap_or("");
        match (parent, tag.as_str()) {
            (_, "object") => object = attr(&element, "id").parse().unwrap_or(0),
            (_, "plate") => plates.push(ProjectPlate { index: plates.len() as i64 + 1, ..Default::default() }),
            ("plate", "model_instance") => {
                if let Some(plate) = plates.last_mut() {
                    plate.instances.push((0, 0));
                }
            }
            (_, "metadata") => {
                let (key, value) = (attr(&element, "key"), attr(&element, "value"));
                match (parent, key.as_str()) {
                    ("object", "name") => {
                        names.insert(object, unescape(&value));
                    }
                    ("plate", "plater_id") => {
                        if let (Some(plate), Ok(index)) = (plates.last_mut(), value.parse()) {
                            plate.index = index;
                        }
                    }
                    ("plate", "plater_name") => {
                        if let Some(plate) = plates.last_mut() {
                            plate.name = unescape(&value);
                        }
                    }
                    ("model_instance", "object_id" | "identify_id") => {
                        if let Some(instance) = plates.last_mut().and_then(|p| p.instances.last_mut()) {
                            let id = value.parse().unwrap_or(0);
                            if key == "object_id" { instance.0 = id } else { instance.1 = id }
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        if !empty {
            path.push(tag);
        }
    }
    (names, plates)
}

fn unescape(value: &str) -> String {
    quick_xml::escape::unescape(value).map(|v| v.trim().to_string()).unwrap_or_else(|_| value.trim().to_string())
}

fn zip_entry(path: &Path, name: &str) -> Option<Vec<u8>> {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).ok()?).ok()?;
    let mut entry = archive.by_name(name).ok()?;
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// "bracket.stl" and "bracket.step" are both shown as "bracket".
fn model_stem(name: &str) -> String {
    let lower = name.to_lowercase();
    for extension in [".gcode.3mf", ".3mf", ".stl", ".step", ".stp", ".obj", ".amf", ".svg"] {
        if lower.ends_with(extension) && name.len() > extension.len() {
            return name[..name.len() - extension.len()].trim().to_string();
        }
    }
    name.trim().to_string()
}

/// Find the plate that produced this slice and take its names. The object ids
/// in the G-code are the `identify_id`s of the project, so this never guesses.
pub fn link_project(slice: &mut Slice, session: &Path) -> bool {
    let origin = saved_project(session).unwrap_or_default();
    let saved = !origin.as_os_str().is_empty();
    // The backup holds unsaved changes, so it is newer than the saved project.
    for project in [session.join(".3mf"), origin.clone()] {
        let Some(settings) = zip_entry(&project, "Metadata/model_settings.config") else { continue };
        let (names, plates) = parse_project(&String::from_utf8_lossy(&settings));
        let matches = |plate: &ProjectPlate| {
            plate.instances.iter().filter(|(_, id)| slice.object_ids.contains(id)).count()
        };
        let Some(plate) = plates.iter().max_by_key(|plate| matches(plate)).filter(|plate| matches(plate) > 0) else {
            continue;
        };
        slice.object_count = matches(plate);
        slice.object_names.clear();
        for (object, id) in &plate.instances {
            if !slice.object_ids.contains(id) {
                continue;
            }
            let name = names.get(object).cloned().unwrap_or_default();
            if !name.is_empty() && !slice.object_names.contains(&name) {
                slice.object_names.push(name);
            }
        }
        let mut name = if saved {
            slice.project_path = origin.display().to_string();
            model_stem(&origin.file_name().unwrap_or_default().to_string_lossy())
        } else {
            let first = slice.object_names.first().map(|name| model_stem(name)).unwrap_or_default();
            match slice.object_names.len() {
                0 | 1 => first,
                more => format!("{first} +{}", more - 1),
            }
        };
        if !plate.name.is_empty() {
            name = format!("{name} · {}", plate.name);
        } else if plates.len() > 1 {
            name = format!("{name} · {}", plate.index);
        }
        slice.data.name = name;
        slice.data.plates = vec![ParsedPlate {
            index: plate.index,
            name: plate.name.clone(),
            print_time_seconds: slice.data.print_time_seconds,
            grams: slice.data.total_grams,
            ..Default::default()
        }];
        slice.linked = true;
        return true;
    }
    false
}

fn saved_project(session: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(session.join("origin.txt")).ok()?;
    Some(PathBuf::from(text.trim())).filter(|path| path.is_file())
}

/// For a project that was opened and not changed: there is no backup, and the
/// saved file has other object numbers. Its own name is certain; the plate only
/// when there is a single one. Without a saved project the time has to do.
fn name_from_saved_project(slice: &mut Slice) {
    let origin = PathBuf::from(&slice.project_path);
    let Some(settings) = zip_entry(&origin, "Metadata/model_settings.config") else { return };
    slice.data.name = model_stem(&origin.file_name().unwrap_or_default().to_string_lossy());
    let (names, plates) = parse_project(&String::from_utf8_lossy(&settings));
    if let [plate] = plates.as_slice() {
        if plate.instances.len() == slice.object_ids.len() {
            slice.object_count = plate.instances.len();
            for (object, _) in &plate.instances {
                if let Some(name) = names.get(object).filter(|name| !slice.object_names.contains(name)) {
                    slice.object_names.push(name.clone());
                }
            }
        }
    }
}

// -- durable queue -------------------------------------------------------

impl Slice {
    pub fn to_json(&self) -> Value {
        json!({
            "session": self.session, "slot": self.slot, "hash": self.hash, "sliced_at": self.sliced_at,
            "name": self.data.name, "printer_model": self.data.printer_model,
            "slicer_version": self.data.slicer_version, "seconds": self.data.print_time_seconds,
            "filaments": self.data.filaments.iter().map(|f| json!({
                "type": f.filament_type, "brand": f.brand, "color": f.color_hex, "name": f.name,
                "grams": f.grams, "meters": f.meters, "id": f.filament_id,
            })).collect::<Vec<_>>(),
            "plate_index": self.data.plates.first().map(|p| p.index).unwrap_or(0),
            "plate_name": self.data.plates.first().map(|p| p.name.clone()).unwrap_or_default(),
            "object_names": self.object_names, "object_count": self.object_count,
            "object_ids": self.object_ids,
            "project_path": self.project_path, "linked": self.linked,
            "details": self.details, "thumbnail_path": self.thumbnail_path,
        })
    }

    pub fn from_json(value: &Value) -> Option<Self> {
        let text = |value: &Value, key: &str| value[key].as_str().unwrap_or("").to_string();
        let mut data = ThreeMfData {
            name: text(value, "name"),
            printer_model: text(value, "printer_model"),
            slicer_version: text(value, "slicer_version"),
            print_time_seconds: value["seconds"].as_i64()?,
            is_sliced: true,
            plate_count: 1,
            ..Default::default()
        };
        for item in value["filaments"].as_array()? {
            data.filaments.push(ParsedFilament {
                filament_type: text(item, "type"),
                brand: text(item, "brand"),
                color_hex: text(item, "color"),
                name: text(item, "name"),
                grams: item["grams"].as_f64()?,
                meters: item["meters"].as_f64().unwrap_or(0.0),
                tray_info_idx: text(item, "id"),
                filament_id: text(item, "id"),
                ..Default::default()
            });
        }
        data.total_grams = data.filaments.iter().map(|f| f.grams).sum();
        let index = value["plate_index"].as_i64().unwrap_or(0);
        if index > 0 {
            data.plates.push(ParsedPlate {
                index,
                name: text(value, "plate_name"),
                print_time_seconds: data.print_time_seconds,
                grams: data.total_grams,
                ..Default::default()
            });
        }
        Some(Self {
            session: text(value, "session"),
            slot: text(value, "slot"),
            hash: text(value, "hash"),
            sliced_at: text(value, "sliced_at"),
            object_ids: value["object_ids"].as_array()?.iter().filter_map(Value::as_i64).collect(),
            object_names: value["object_names"].as_array()?.iter().filter_map(|v| v.as_str().map(String::from)).collect(),
            object_count: value["object_count"].as_u64().unwrap_or(0) as usize,
            project_path: text(value, "project_path"),
            linked: value["linked"].as_bool().unwrap_or(false),
            details: value["details"]
                .as_object()?
                .iter()
                .filter_map(|(key, value)| Some((key.clone(), value.as_str()?.to_string())))
                .collect(),
            thumbnail_path: text(value, "thumbnail_path"),
            data,
        })
    }

    fn queue_file(&self, paths: &Paths) -> PathBuf {
        paths.queue().join(format!("{}.json", &self.hash[..self.hash.len().min(24)]))
    }

    /// Store the slice so that it survives a crash, a restart and Bambu Studio
    /// wiping its working folder.
    fn enqueue(&self, paths: &Paths) -> std::io::Result<()> {
        std::fs::create_dir_all(paths.queue())?;
        let target = self.queue_file(paths);
        let temp = target.with_extension("tmp");
        std::fs::write(&temp, self.to_json().to_string())?;
        std::fs::rename(temp, target)
    }
}

// -- detecting new slices ------------------------------------------------

struct Pending {
    slice: Slice,
    folder: PathBuf,
    since: Instant,
}

/// Looks for finished slices. Works from what is on disk instead of file
/// events, so slices made while PrintBill was not running are found as well.
pub struct Watcher {
    pub root: PathBuf,
    /// Slices older than this moment are not imported.
    pub since: SystemTime,
    handled: HashMap<PathBuf, (u64, SystemTime)>,
    incomplete: HashMap<PathBuf, Instant>,
    pending: Vec<Pending>,
}

impl Watcher {
    pub fn new(root: PathBuf, since: SystemTime) -> Self {
        Self { root, since, handled: HashMap::new(), incomplete: HashMap::new(), pending: Vec::new() }
    }

    fn candidates(&self) -> Vec<(PathBuf, PathBuf, u64, SystemTime)> {
        let mut found = Vec::new();
        let list = |dir: &Path| std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>();
        for session in list(&self.root).iter().flat_map(|day| list(day)) {
            for file in list(&session.join("Metadata")) {
                let name = file.file_name().unwrap_or_default().to_string_lossy().to_string();
                // Only ".<pid>.<n>.gcode": not .tmp, not exported files.
                let plate_result = name
                    .strip_prefix('.')
                    .and_then(|rest| rest.strip_suffix(".gcode"))
                    .is_some_and(|rest| rest.split('.').count() == 2 && rest.split('.').all(|p| p.parse::<u64>().is_ok()));
                if !plate_result {
                    continue;
                }
                let Ok(meta) = file.metadata() else { continue };
                found.push((session.clone(), file, meta.len(), meta.modified().unwrap_or(SystemTime::UNIX_EPOCH)));
            }
        }
        found
    }

    /// One round: capture new slices and link the captured ones. Returns log
    /// lines and whether something was written to the queue.
    pub fn poll(&mut self, paths: &Paths) -> (Vec<String>, bool) {
        let mut log = Vec::new();
        let candidates = self.candidates();
        self.handled.retain(|path, _| candidates.iter().any(|c| &c.1 == path));
        self.incomplete.retain(|path, _| candidates.iter().any(|c| &c.1 == path));
        for (folder, file, size, modified) in candidates {
            if self.handled.get(&file) == Some(&(size, modified)) {
                continue;
            }
            if folder.parent().and_then(|p| p.file_name()).is_some_and(|n| n == SELF_TEST) {
                let ok = matches!(read_gcode(&file), Ok(Some(_)));
                let _ = std::fs::write(folder.join(if ok { "ok" } else { "failed" }), b"1");
                self.handled.insert(file, (size, modified));
                continue;
            }
            if modified < self.since {
                self.handled.insert(file, (size, modified));
                continue;
            }
            let mut slice = match read_gcode(&file) {
                Ok(Some(slice)) => slice,
                Ok(None) => {
                    let first = *self.incomplete.entry(file.clone()).or_insert_with(Instant::now);
                    if first.elapsed() < Duration::from_secs(15) {
                        continue;
                    }
                    log.push(format!("slice {} has no end marker, not imported", file.display()));
                    failed_slice(paths, &folder, &file, "The slice is incomplete. Slice the plate again.");
                    self.handled.insert(file, (size, modified));
                    continue;
                }
                Err(error) if file.exists() => {
                    log.push(format!("slice {} could not be read: {error}", file.display()));
                    failed_slice(paths, &folder, &file, &error);
                    self.handled.insert(file, (size, modified));
                    continue;
                }
                Err(_) => continue, // Bambu Studio closed the project meanwhile.
            };
            slice.session = folder.strip_prefix(&self.root).unwrap_or(&folder).display().to_string();
            slice.slot = file.file_name().unwrap_or_default().to_string_lossy().to_string();
            slice.sliced_at = chrono::DateTime::<chrono::Local>::from(modified).format("%Y-%m-%d %H:%M:%S").to_string();
            slice.project_path = saved_project(&folder).map(|path| path.display().to_string()).unwrap_or_default();
            if let Some(bytes) = slice.data.thumbnail_bytes.take() {
                if let Some(path) = import::save_thumbnail(paths, &slice.hash, "slice", &bytes) {
                    slice.thumbnail_path = path.display().to_string();
                }
            }
            match slice.enqueue(paths) {
                Ok(()) => {
                    log.push(format!("slice captured: {} {}", slice.session, slice.slot));
                    self.handled.insert(file, (size, modified));
                    self.pending.retain(|p| !(p.slice.session == slice.session && p.slice.slot == slice.slot));
                    self.pending.push(Pending { slice, folder, since: Instant::now() });
                }
                Err(error) => log.push(format!("queue write failed, will retry: {error}")),
            }
        }

        let mut ready = false;
        self.pending.retain_mut(|item| {
            let linked = link_project(&mut item.slice, &item.folder);
            if !linked {
                let unchanged = !item.slice.project_path.is_empty() && !item.folder.join(".3mf").exists();
                let timeout = if unchanged { BACKUP_TIMEOUT } else { LINK_TIMEOUT };
                if item.folder.exists() && item.since.elapsed() < timeout {
                    return true;
                }
            }
            item.slice.linked = true;
            if let Err(error) = item.slice.enqueue(paths) {
                log.push(format!("queue update failed: {error}"));
            }
            ready = true;
            false
        });
        (log, ready)
    }

    pub fn is_pending(&self, hash: &str) -> bool {
        self.pending.iter().any(|item| item.slice.hash == hash)
    }
}

/// Keep a slice that could not be read, so the user sees it and can retry.
fn failed_slice(paths: &Paths, folder: &Path, file: &Path, message: &str) {
    let keep = paths.queue().join("Failed");
    let _ = std::fs::create_dir_all(&keep);
    let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let copy = keep.join(format!("{stamp}{}", file.file_name().unwrap_or_default().to_string_lossy()));
    let _ = std::fs::copy(file, &copy);
    let value = json!({
        "failed": message, "copy": copy.display().to_string(),
        "session": folder.display().to_string(), "slot": file.file_name().unwrap_or_default().to_string_lossy(),
    });
    let _ = std::fs::write(paths.queue().join(format!("failed_{stamp}.json")), value.to_string());
}

// -- importing -----------------------------------------------------------

/// What the companion tells the user after a slice was handled.
pub struct Handled {
    pub status: &'static str,
    pub title: String,
    pub message: String,
}

/// Import everything that is waiting in the queue. A queue file is removed only
/// after its result is stored in the database.
pub fn drain_queue(paths: &Paths, watcher: &Watcher) -> Result<Vec<Handled>, String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(paths.queue())
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    files.retain(|path| {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .map_or(true, |value| !watcher.is_pending(value["hash"].as_str().unwrap_or("")))
    });
    if files.is_empty() {
        return Ok(Vec::new());
    }
    // Never create a database here: a missing file means that PrintBill was not
    // started yet, or that the user is restoring one.
    if !paths.db_file().is_file() {
        return Err("The database does not exist yet. Open PrintBill once.".to_string());
    }
    files.sort_by_key(|path| path.metadata().and_then(|m| m.modified()).ok());
    let db = Db::open(&paths.db_file())?;
    let mut settings = AppSettings::defaults(paths);
    settings.load(&db);
    crate::format::set_context(crate::i18n::Lang::from_code(&settings.ui_language), settings.currency());
    let mut out = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
        let value: Value = match serde_json::from_str(&text) {
            Ok(value) => value,
            Err(error) => {
                paths.log_line(&format!("companion: damaged queue file {}: {error}", file.display()));
                let _ = std::fs::rename(&file, file.with_extension("damaged"));
                continue;
            }
        };
        if let Some(message) = value["failed"].as_str() {
            db.add_slice_job(&value, "failed", message, None)?;
            out.push(Handled { status: "failed", title: "Bambu Studio".to_string(), message: message.to_string() });
        } else if let Some(mut slice) = Slice::from_json(&value) {
            if slice.data.name.is_empty() {
                name_from_saved_project(&mut slice);
            }
            out.extend(import_slice(&db, &settings, &slice)?);
        } else {
            db.add_slice_job(&value, "failed", "The slice data is incomplete.", None)?;
        }
        let _ = std::fs::remove_file(&file);
    }
    Ok(out)
}

/// Decide what a new slice means and store it.
fn import_slice(db: &Db, settings: &AppSettings, slice: &Slice) -> DbResult<Option<Handled>> {
    let previous = db.latest_slice_job(&slice.session, &slice.slot);
    if let Some(job) = previous.as_ref().filter(|job| job.hash == slice.hash) {
        if job.status != "importing" {
            return Ok(None); // Seen before, for example after a restart.
        }
        // PrintBill stopped halfway: finish what was started, once.
        if let Some(print) = job.print_id.and_then(|id| db.get_print(id)) {
            return update_print(db, settings, slice, job.id, print).map(Some);
        }
        if let Some(print) = db.print_with_hash_since(&slice.hash, &job.created_at) {
            db.finish_slice_job(job.id, "imported", "", Some(print))?;
            return Ok(None);
        }
        return add_print(db, settings, slice, job.id).map(Some);
    }
    let value = slice.to_json();
    let title = slice.data.name.clone();
    let review = |message: &str, print: Option<i64>| -> DbResult<Option<Handled>> {
        db.add_slice_job(&value, "review", message, print)?;
        Ok(Some(Handled { status: "review", title: title.clone(), message: message.to_string() }))
    };
    if !settings.bambu_auto_import {
        return review("Automatic import is turned off.", None);
    }
    if let Some(print) = db.print_with_hash_since(&slice.hash, "") {
        return review("This slice is already in your history. Add it only if you are printing it again.", Some(print));
    }
    let replace = previous
        .filter(|job| settings.bambu_reslice == "update" && matches!(job.status.as_str(), "imported" | "updated"))
        .filter(|job| is_correction(job, slice))
        .and_then(|job| db.get_print(job.print_id?))
        .filter(|print| print.invoice_id.is_none() && print.status != "paid" && print.plate_count == 1);
    let id = db.add_slice_job(&value, "importing", "", replace.as_ref().and_then(|print| print.id))?;
    match replace {
        Some(print) => update_print(db, settings, slice, id, print).map(Some),
        None => add_print(db, settings, slice, id).map(Some),
    }
}

/// Slicing a plate again usually replaces the previous attempt. But when enough
/// time has passed to have printed it, the earlier print is real and must stay.
fn is_correction(previous: &SliceJob, slice: &Slice) -> bool {
    let Some(old) = Slice::from_json(&previous.payload) else { return false };
    let same_model = old.object_names == slice.object_names
        || (!old.project_path.is_empty() && old.project_path == slice.project_path);
    let time = |text: &str| chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S").ok();
    let elapsed = match (time(&old.sliced_at), time(&slice.sliced_at)) {
        (Some(before), Some(after)) => (after - before).num_seconds(),
        _ => return false,
    };
    same_model && elapsed < old.data.print_time_seconds
}

fn draft(db: &Db, settings: &AppSettings, slice: &Slice) -> (PrintJob, Vec<crate::models::FilamentUsage>) {
    let mut data = slice.data.clone();
    let mut warnings = Vec::new();
    if data.name.is_empty() {
        data.name = format!("Bambu Studio {}", slice.sliced_at.get(11..16).unwrap_or(""));
        warnings.push("Bambu Studio did not provide the name of the model.".to_string());
    }
    let (mut job, usages) = import::draft_print(db, settings, &data, &mut warnings);
    job.file_path = slice.project_path.clone();
    job.file_hash = slice.hash.clone();
    job.thumbnail_path = slice.thumbnail_path.clone();
    job.source_type = "sliced".to_string();
    job.imported_at = slice.sliced_at.clone();
    job.warnings = warnings;
    job.metadata = json!({
        "source": "bambu_studio",
        "printer_model": data.printer_model,
        "plates": data.plates.iter().map(|plate| json!({
            "index": plate.index, "name": plate.name,
            "print_time_seconds": plate.print_time_seconds, "grams": plate.grams,
        })).collect::<Vec<_>>(),
        "objects": slice.object_names, "object_count": slice.object_count,
        "slicing": slice.details,
        "source_hashes": [slice.hash],
    });
    (job, usages)
}

fn summary(job: &PrintJob, slice: &Slice) -> String {
    format!(
        "{} · {} · {}",
        crate::format::grams(slice.data.total_grams),
        crate::format::duration(job.print_time_seconds),
        crate::format::money(job.total_cost_cents)
    )
}

fn add_print(db: &Db, settings: &AppSettings, slice: &Slice, job_id: i64) -> DbResult<Handled> {
    let (job, usages) = draft(db, settings, slice);
    match db.insert_print(&job, &usages) {
        Ok(print_id) => {
            db.finish_slice_job(job_id, "imported", "", Some(print_id))?;
            let message = summary(&job, slice);
            Ok(Handled { status: "imported", title: job.name, message })
        }
        Err(error) => {
            db.finish_slice_job(job_id, "failed", &error, None)?;
            Ok(Handled { status: "failed", title: job.name, message: error })
        }
    }
}

/// Replace the slicing figures of a print. Everything the user filled in
/// (quantity, project, notes, status, a changed name) stays.
fn update_print(db: &Db, settings: &AppSettings, slice: &Slice, job_id: i64, old: PrintJob) -> DbResult<Handled> {
    let (mut job, mut usages) = draft(db, settings, slice);
    let old_name = db.slice_job_for_print(old.id.unwrap_or(0)).map(|job| job.title).unwrap_or_default();
    if old.name != old_name && !old_name.is_empty() {
        job.name = old.name.clone();
    }
    job.id = old.id;
    job.quantity = old.quantity;
    job.project_id = old.project_id;
    job.notes = old.notes.clone();
    job.status = old.status.clone();
    job.selected_from_status = old.selected_from_status.clone();
    job.extra_cost_cents = old.extra_cost_cents;
    job.extra_cost_description = old.extra_cost_description.clone();
    job.custom_cost_cents = old.custom_cost_cents;
    // A filament or printer the user chose by hand outranks the automatic match.
    for usage in &mut usages {
        let chosen = old.filaments.iter().find(|f| {
            f.linked_manually && f.filament_id == usage.filament_id && f.color_hex == usage.color_hex
        });
        if let Some(chosen) = chosen {
            usage.profile_id = chosen.profile_id;
            usage.profile_name = chosen.profile_name.clone();
            usage.price_per_kg_cents = chosen.price_per_kg_cents;
            usage.price_set = chosen.price_set;
            usage.linked_manually = true;
        }
    }
    if old.printer_model == job.printer_model {
        job.printer_id = old.printer_id;
        job.electricity_profile_id = old.electricity_profile_id;
        job.electricity_price_cents_per_kwh = old.electricity_price_cents_per_kwh;
        job.printer_power_watts = old.printer_power_watts;
        job.machine_rate_cents_per_hour = old.machine_rate_cents_per_hour;
    }
    let mut costs = settings.cost_settings();
    costs.electricity_price_cents_per_kwh = job.electricity_price_cents_per_kwh;
    costs.printer_power_watts = job.printer_power_watts;
    costs.machine_rate_cents_per_hour = job.machine_rate_cents_per_hour;
    std::mem::swap(&mut job.filaments, &mut usages);
    crate::calc::recalculate_job(&mut job, &costs);
    let result = db.save_print(&job, &job.filaments).and_then(|_| db.replace_print_source(&job));
    match result {
        Ok(()) => {
            db.finish_slice_job(job_id, "updated", "", job.id)?;
            let message = summary(&job, slice);
            Ok(Handled { status: "updated", title: job.name, message })
        }
        Err(error) => {
            db.finish_slice_job(job_id, "failed", &error, job.id)?;
            Ok(Handled { status: "failed", title: job.name, message: error })
        }
    }
}

/// Retry a failed slice, or add a slice that was waiting for review.
pub fn retry(db: &Db, paths: &Paths, settings: &AppSettings, id: i64) -> Result<Handled, String> {
    let job = db.get_slice_job(id).ok_or("This import no longer exists.")?;
    if !matches!(job.status.as_str(), "failed" | "review") {
        return Err("This slice was already processed.".to_string());
    }
    let mut slice = match Slice::from_json(&job.payload) {
        Some(slice) => slice,
        None => {
            let copy = PathBuf::from(job.payload["copy"].as_str().unwrap_or(""));
            let mut slice = read_gcode(&copy)?.ok_or("The slice is incomplete. Slice the plate again.")?;
            slice.sliced_at = job.created_at.clone();
            slice.session = job.session.clone();
            slice.slot = job.slot.clone();
            slice
        }
    };
    if let Some(bytes) = slice.data.thumbnail_bytes.take() {
        if let Some(path) = import::save_thumbnail(paths, &slice.hash, "slice", &bytes) {
            slice.thumbnail_path = path.display().to_string();
        }
    }
    let handled = add_print(db, settings, &slice, id)?;
    if handled.status == "failed" { Err(handled.message) } else { Ok(handled) }
}

// -- database ------------------------------------------------------------

fn row_to_slice_job(row: &rusqlite::Row<'_>) -> rusqlite::Result<SliceJob> {
    let payload: String = row.get("payload")?;
    Ok(SliceJob {
        id: row.get("id")?,
        created_at: row.get("created_at")?,
        session: row.get("session")?,
        slot: row.get("slot")?,
        hash: row.get("content_hash")?,
        title: row.get("title")?,
        status: row.get("status")?,
        message: row.get("message")?,
        print_id: row.get("print_id")?,
        payload: serde_json::from_str(&payload).unwrap_or(Value::Null),
    })
}

impl Db {
    pub fn add_slice_job(&self, payload: &Value, status: &str, message: &str, print_id: Option<i64>) -> DbResult<i64> {
        let text = |key: &str| payload[key].as_str().unwrap_or("").to_string();
        self.conn
            .execute(
                "INSERT INTO slice_jobs(created_at, updated_at, session, slot, content_hash, title, status, message, print_id, payload)
                 VALUES (?1,?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                params![
                    crate::format::now_iso(), text("session"), text("slot"), text("hash"), text("name"),
                    status, message, print_id, payload.to_string()
                ],
            )
            .map_err(|e| format!("Could not store the slice: {e}"))?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn finish_slice_job(&self, id: i64, status: &str, message: &str, print_id: Option<i64>) -> DbResult<()> {
        self.conn
            .execute(
                "UPDATE slice_jobs SET status=?2, message=?3, print_id=?4, updated_at=?5 WHERE id=?1",
                params![id, status, message, print_id, crate::format::now_iso()],
            )
            .map(|_| ())
            .map_err(|e| format!("Could not update the slice: {e}"))
    }

    fn slice_job(&self, condition: &str, values: &[&dyn rusqlite::ToSql]) -> Option<SliceJob> {
        self.conn
            .query_row(&format!("SELECT * FROM slice_jobs WHERE {condition} ORDER BY id DESC LIMIT 1"), values, row_to_slice_job)
            .optional()
            .ok()
            .flatten()
    }

    pub fn get_slice_job(&self, id: i64) -> Option<SliceJob> {
        self.slice_job("id=?1", &[&id])
    }

    pub fn latest_slice_job(&self, session: &str, slot: &str) -> Option<SliceJob> {
        self.slice_job("session=?1 AND slot=?2", &[&session, &slot])
    }

    pub fn slice_job_for_print(&self, print_id: i64) -> Option<SliceJob> {
        self.slice_job("print_id=?1 AND status IN ('imported','updated')", &[&print_id])
    }

    pub fn list_slice_jobs(&self, limit: i64) -> Vec<SliceJob> {
        let Ok(mut stmt) = self.conn.prepare("SELECT * FROM slice_jobs ORDER BY id DESC LIMIT ?1") else {
            return Vec::new();
        };
        let rows = stmt.query_map([limit], row_to_slice_job).map(|rows| rows.flatten().collect());
        rows.unwrap_or_default()
    }

    pub fn has_slice_print(&self, hash: &str) -> bool {
        self.conn
            .query_row(
                "SELECT 1 FROM slice_jobs j JOIN prints p ON p.id=j.print_id
                 WHERE j.content_hash=?1 AND j.status IN ('imported','updated') LIMIT 1",
                [hash],
                |_| Ok(()),
            )
            .is_ok()
    }

    fn print_with_hash_since(&self, hash: &str, since: &str) -> Option<i64> {
        self.conn
            .query_row(
                "SELECT id FROM prints WHERE file_hash=?1 AND created_at>=?2 ORDER BY id DESC LIMIT 1",
                [hash, since],
                |row| row.get(0),
            )
            .optional()
            .ok()
            .flatten()
    }

    fn replace_print_source(&self, job: &PrintJob) -> DbResult<()> {
        self.conn
            .execute(
                "UPDATE prints SET file_hash=?2, file_path=?3, thumbnail_path=?4, slicer_version=?5, imported_at=?6 WHERE id=?1",
                params![job.id, job.file_hash, job.file_path, job.thumbnail_path, job.slicer_version, job.imported_at],
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// The parts of a real Bambu Studio 02.09.02.62 slice that PrintBill reads.
    fn gcode(grams: &str, ids: &[i64]) -> String {
        let mut text = format!(
            "; HEADER_BLOCK_START\n; BambuStudio 02.09.02.62\n\
             ; model printing time: 6m 52s; total estimated time: 13m 8s\n; total layer number: 75\n\
             ; total filament length [mm] : 6032.21,10187.04\n; total filament weight [g] : {grams}\n\
             ; filament: 1,3\n; HEADER_BLOCK_END\n\n; CONFIG_BLOCK_START\n\
             ; filament_colour = #C03139;#00FF00;#FFFF00\n; filament_ids = GFA00;GFB00;GFA01\n\
             ; filament_settings_id = \"Bambu PLA Basic @BBL P1S 0.4 nozzle\";\"Bambu ABS @BBL P1S\";\"Bambu PLA Matte @BBL P1S\"\n\
             ; filament_type = PLA;ABS;PLA\n; filament_vendor = \"Bambu Lab\";\"Bambu Lab\";\"Bambu Lab\"\n\
             ; layer_height = 0.16\n; printer_model = Bambu Lab P1S\n; CONFIG_BLOCK_END\n\n; EXECUTABLE_BLOCK_START\n\
             ; FEATURE: Outer wall\nT0\nG1 X10 Y10 Z0.2 E.5\nG1 X30 Y10 E.5\nG3 X30 Y30 I0 J10 E1\nT2\nG1 X10 Y30 E.5\nG1 X10 Y10 E.5\n"
        );
        for id in ids {
            text.push_str(&format!("; OBJECT_ID: {id}\n"));
        }
        text + "; EXECUTABLE_BLOCK_END\n"
    }

    const PROJECT: &str = r#"<?xml version="1.0" encoding="UTF-8"?><config>
      <object id="2"><metadata key="name" value="Bracket &amp; clip.stl"/><part id="1"><metadata key="name" value="part"/></part></object>
      <object id="4"><metadata key="name" value="Lid.step"/></object>
      <plate><metadata key="plater_id" value="1"/><metadata key="plater_name" value=""/>
        <model_instance><metadata key="object_id" value="2"/><metadata key="identify_id" value="111"/></model_instance></plate>
      <plate><metadata key="plater_id" value="2"/><metadata key="plater_name" value=""/>
        <model_instance><metadata key="object_id" value="4"/><metadata key="identify_id" value="134"/></model_instance></plate>
    </config>"#;

    struct Bench {
        base: PathBuf,
        paths: Paths,
        watcher: Watcher,
    }

    impl Bench {
        fn new(name: &str) -> Self {
            let base = std::env::temp_dir().join(format!("printbill-bambu-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&base);
            let paths = Paths { base: base.join("data") };
            paths.ensure().unwrap();
            Db::open(&paths.db_file()).unwrap();
            let watcher = Watcher::new(base.join("bamboo_model"), SystemTime::UNIX_EPOCH);
            Self { base, paths, watcher }
        }

        fn slice(&self, session: &str, plate: usize, text: &str) {
            let folder = self.watcher.root.join("Mon_Jan_01").join(session);
            std::fs::create_dir_all(folder.join("Metadata")).unwrap();
            let mut zip = zip::ZipWriter::new(std::fs::File::create(folder.join(".3mf")).unwrap());
            zip.start_file("Metadata/model_settings.config", zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(PROJECT.as_bytes()).unwrap();
            zip.finish().unwrap();
            std::fs::write(folder.join("Metadata").join(format!(".4321.{plate}.gcode")), text).unwrap();
        }

        fn run(&mut self) -> Vec<(&'static str, String)> {
            self.watcher.poll(&self.paths);
            drain_queue(&self.paths, &self.watcher).unwrap().into_iter().map(|h| (h.status, h.title)).collect()
        }

        fn prints(&self) -> Vec<PrintJob> {
            let db = Db::open(&self.paths.db_file()).unwrap();
            db.list_prints(&crate::db::PrintFilters::default()).iter().filter_map(|p| db.get_print(p.id?)).collect()
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.base);
        }
    }

    #[test]
    fn a_slice_becomes_one_print_with_exact_figures() {
        let mut bench = Bench::new("import");
        bench.slice("10_00_00#4321#0", 0, &gcode("18.28,30.87", &[111]));
        assert_eq!(bench.run(), [("imported", "Bracket & clip · 1".to_string())]);
        assert!(bench.run().is_empty());
        // A restarted companion sees the same file again.
        bench.watcher = Watcher::new(bench.watcher.root.clone(), SystemTime::UNIX_EPOCH);
        assert!(bench.run().is_empty());

        let prints = bench.prints();
        assert_eq!(prints.len(), 1);
        let print = &prints[0];
        assert_eq!(print.print_time_seconds, 13 * 60 + 8);
        assert_eq!(print.printer_model, "Bambu Lab P1S");
        assert_eq!(print.filaments.len(), 2);
        // The second used filament is slot 3, not slot 2.
        assert_eq!((print.filaments[1].grams, print.filaments[1].color_hex.as_str()), (30.87, "#FFFF00"));
        assert_eq!(print.filaments[1].meters, 10.19);
        assert_eq!(print.metadata["object_count"], 1);
        assert!(Path::new(&print.thumbnail_path).is_file());
        assert!(std::fs::read_dir(bench.paths.queue()).unwrap().next().is_none());
    }

    #[test]
    fn plates_corrections_and_repeats_are_told_apart() {
        let mut bench = Bench::new("repeat");
        bench.slice("10_00_00#4321#0", 0, &gcode("18.28,30.87", &[111]));
        bench.slice("10_00_00#4321#0", 1, &gcode("5,6", &[134]));
        let mut found = bench.run();
        found.sort();
        assert_eq!(found, [("imported", "Bracket & clip · 1".to_string()), ("imported", "Lid · 2".to_string())]);

        // Sliced again before it can have been printed: same print, new figures.
        bench.slice("10_00_00#4321#0", 0, &gcode("20,30.87", &[111]));
        assert_eq!(bench.run()[0].0, "updated");
        assert_eq!(bench.prints().len(), 2);

        // The identical slice from another session needs a decision.
        bench.slice("11_00_00#4321#1", 0, &gcode("20,30.87", &[111]));
        assert_eq!(bench.run()[0].0, "review");
        assert_eq!(bench.prints().len(), 2);
        let db = Db::open(&bench.paths.db_file()).unwrap();
        let settings = AppSettings::defaults(&bench.paths);
        let job = db.list_slice_jobs(1).remove(0);
        assert_eq!(retry(&db, &bench.paths, &settings, job.id).unwrap().status, "imported");
        assert!(retry(&db, &bench.paths, &settings, job.id).is_err());
        assert_eq!(bench.prints().len(), 3);
    }

    #[test]
    fn an_export_of_an_imported_slice_is_not_counted_twice() {
        let mut bench = Bench::new("export");
        let (seen, new) = (gcode("18.28,30.87", &[111]), gcode("5,6", &[134]));
        bench.slice("10_00_00#4321#0", 0, &seen);
        bench.run();
        let db = Db::open(&bench.paths.db_file()).unwrap();
        let settings = AppSettings::defaults(&bench.paths);
        let import = |name: &str, plates: &[&String], manual: bool| {
            let file = bench.paths.incoming().join(name);
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&file).unwrap());
            for (index, text) in plates.iter().enumerate() {
                zip.start_file(format!("Metadata/plate_{}.gcode", index + 1), zip::write::SimpleFileOptions::default()).unwrap();
                zip.write_all(text.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
            import::import_file(&db, &bench.paths, &settings, &file, manual).message
        };
        assert!(import("same.gcode.3mf", &[&seen], false).contains("already added"));
        assert!(!import("more.gcode.3mf", &[&seen, &new], false).contains("already added"));
        assert!(!import("again.gcode.3mf", &[&seen], true).contains("already added"));
    }

    #[test]
    fn a_reopened_project_keeps_its_name_and_is_seen_as_a_repeat() {
        let mut bench = Bench::new("reopen");
        bench.slice("10_00_00#4321#0", 0, &gcode("18.28,30.87", &[111]));
        assert_eq!(bench.run()[0].0, "imported");
        let project = bench.base.join("Wall mount.3mf");
        std::fs::rename(bench.watcher.root.join("Mon_Jan_01/10_00_00#4321#0/.3mf"), &project).unwrap();

        bench.slice("11_00_00#4321#1", 0, &gcode("18.28,30.87", &[79]));
        let folder = bench.watcher.root.join("Mon_Jan_01/11_00_00#4321#1");
        std::fs::remove_file(folder.join(".3mf")).unwrap();
        std::fs::write(folder.join("origin.txt"), project.display().to_string()).unwrap();
        bench.watcher.poll(&bench.paths);
        std::fs::remove_dir_all(&bench.watcher.root).unwrap();
        assert_eq!(bench.run(), [("review", "Wall mount".to_string())]);
    }

    #[test]
    fn unfinished_and_damaged_slices_are_never_lost_or_half_imported() {
        let mut bench = Bench::new("failure");
        let text = gcode("18.28,30.87", &[111]);
        bench.slice("10_00_00#4321#0", 0, &text[..text.len() - 30]);
        assert!(bench.run().is_empty());
        bench.slice("10_00_00#4321#0", 0, &text);
        // PrintBill stops right after the slice was captured; Bambu closes.
        bench.watcher.poll(&bench.paths);
        std::fs::remove_dir_all(&bench.watcher.root).unwrap();
        bench.watcher = Watcher::new(bench.watcher.root.clone(), SystemTime::UNIX_EPOCH);
        assert_eq!(bench.run().len(), 1);

        bench.slice("12_00_00#4321#2", 0, &gcode("", &[111]));
        assert_eq!(bench.run()[0].0, "failed");
        assert_eq!(bench.prints().len(), 1);
        let db = Db::open(&bench.paths.db_file()).unwrap();
        let job = db.list_slice_jobs(1).remove(0);
        assert!(Path::new(job.payload["copy"].as_str().unwrap()).is_file());
    }
}
