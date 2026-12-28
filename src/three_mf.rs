//! Reader for Bambu Studio / OrcaSlicer 3MF archives.
//!
//! Only information that is really inside the archive is used. Missing data is
//! reported as a warning, never invented.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

#[derive(Clone, Debug, Default)]
pub struct ParsedFilament {
    pub filament_type: String,
    pub brand: String,
    pub color_hex: String,
    pub name: String,
    pub grams: f64,
    pub meters: f64,
    pub tray_info_idx: String,
    pub filament_id: String,
    pub ams_info: String,
    pub estimated: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ParsedPlate {
    pub index: i64,
    pub name: String,
    pub print_time_seconds: i64,
    pub grams: f64,
    pub thumbnail_file: String,
}

#[derive(Clone, Debug, Default)]
pub struct ThreeMfData {
    pub path: PathBuf,
    pub name: String,
    pub printer_model: String,
    pub slicer_version: String,
    pub is_sliced: bool,
    pub plate_count: i64,
    pub print_time_seconds: i64,
    pub total_grams: f64,
    pub filaments: Vec<ParsedFilament>,
    pub plates: Vec<ParsedPlate>,
    pub thumbnail_bytes: Option<Vec<u8>>,
    pub warnings: Vec<String>,
    pub metadata: serde_json::Value,
}

pub type ThreeMfResult<T> = Result<T, String>;

pub fn local_name(name: &[u8]) -> String {
    let text = String::from_utf8_lossy(name);
    text.rsplit(['}', ':']).next().unwrap_or(&text).to_lowercase()
}

pub fn attr(element: &BytesStart<'_>, key: &str) -> String {
    for item in element.attributes().flatten() {
        if local_name(item.key.as_ref()) == key {
            return String::from_utf8_lossy(&item.value).to_string();
        }
    }
    String::new()
}

pub fn to_float(value: &str) -> Option<f64> {
    let mut text = value.trim().replace(['°', 'g', 'G'], " ").trim().to_string();
    if text.is_empty() {
        return None;
    }
    text = text.replace(' ', "");
    if text.contains(',') && !text.contains('.') {
        text = text.replace(',', ".");
    }
    if let Ok(parsed) = text.parse::<f64>() {
        return Some(parsed);
    }
    let start = text.find(|c: char| c.is_ascii_digit() || c == '-')?;
    let candidate: String = text[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-' || *c == '+')
        .collect();
    candidate.parse().ok()
}

pub fn parse_duration(value: &str) -> Option<f64> {
    let text = value.trim().to_lowercase();
    if text.is_empty() {
        return None;
    }
    if let Ok(seconds) = text.replace(',', ".").parse::<f64>() {
        return Some(seconds);
    }
    if text.contains(':') {
        let parts: Vec<i64> = text
            .split(':')
            .filter_map(|part| part.trim().parse::<f64>().ok().map(|v| v as i64))
            .collect();
        return match parts.len() {
            2 => Some((parts[0] * 60 + parts[1]) as f64),
            3 => Some((parts[0] * 3600 + parts[1] * 60 + parts[2]) as f64),
            _ => None,
        };
    }
    let mut total = 0.0;
    let mut found = false;
    let mut number = String::new();
    let mut unit = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        if ch.is_ascii_digit() || (ch == ',' || ch == '.') && !number.is_empty() {
            number.push(if ch == ',' { '.' } else { ch });
            index += 1;
            continue;
        }
        if ch.is_alphabetic() {
            unit.push(ch);
            index += 1;
            continue;
        }
        if !number.is_empty() {
            if let Ok(amount) = number.parse::<f64>() {
                let factor = match unit.as_str() {
                    "days" | "day" | "d" => 86400.0,
                    "hours" | "hour" | "hrs" | "hr" | "h" | "uur" | "u" => 3600.0,
                    "minutes" | "minute" | "mins" | "min" | "m" => 60.0,
                    "seconds" | "second" | "secs" | "sec" | "s" => 1.0,
                    _ => 0.0,
                };
                if factor > 0.0 {
                    total += amount * factor;
                    found = true;
                }
            }
            number.clear();
            unit.clear();
        }
        index += 1;
    }
    if !number.is_empty() {
        if let Ok(amount) = number.parse::<f64>() {
            let factor = match unit.as_str() {
                "days" | "day" | "d" => 86400.0,
                    "hours" | "hour" | "hrs" | "hr" | "h" | "uur" | "u" => 3600.0,
                "minutes" | "minute" | "mins" | "min" | "m" => 60.0,
                "seconds" | "second" | "secs" | "sec" | "s" => 1.0,
                _ => 0.0,
            };
            if factor > 0.0 {
                total += amount * factor;
                found = true;
            }
        }
    }
    if found {
        Some(total)
    } else {
        None
    }
}

pub fn normalize_color(value: &str) -> String {
    let text = value.trim().trim_start_matches('#');
    if text.is_empty() {
        return String::new();
    }
    let text = if text.len() >= 8 { &text[..6] } else { text };
    let text = if text.len() == 3 {
        text.chars().flat_map(|c| [c, c]).collect::<String>()
    } else {
        text.to_string()
    };
    if text.len() >= 6 {
        format!("#{}", text[..6].to_uppercase())
    } else {
        String::new()
    }
}

fn as_list(value: Option<&serde_json::Value>) -> Vec<String> {
    match value {
        Some(serde_json::Value::Array(items)) => items
            .iter()
            .map(|item| match item {
                serde_json::Value::String(text) => text.trim().to_string(),
                other => other.to_string(),
            })
            .collect(),
        Some(serde_json::Value::String(text)) => {
            if text.contains(';') {
                text.split(';').map(|part| part.trim().to_string()).collect()
            } else if text.trim().is_empty() {
                Vec::new()
            } else {
                vec![text.trim().to_string()]
            }
        }
        Some(other) => vec![other.to_string()],
        None => Vec::new(),
    }
}

fn at(values: &[String], index: usize) -> String {
    if index < values.len() {
        values[index].clone()
    } else {
        values.first().cloned().unwrap_or_default()
    }
}

pub fn clean_profile_name(value: &str) -> String {
    let mut name = value.split('@').next().unwrap_or("").trim().to_string();
    for prefix in ["Bambu Lab ", "Bambu ", "Generic "] {
        if name.to_lowercase().starts_with(&prefix.to_lowercase()) {
            name = name[prefix.len()..].trim().to_string();
        }
    }
    name
}

fn meta_for_index(
    settings: &serde_json::Value,
    filament_id: Option<i64>,
    fallback_index: usize,
) -> (String, String, String, String, String, String) {
    let index = match filament_id {
        Some(id) if id > 0 => (id - 1) as usize,
        _ => fallback_index,
    };
    let types = as_list(settings.get("filament_type"));
    let colors = as_list(settings.get("filament_colour").or_else(|| settings.get("filament_color")));
    let names = as_list(settings.get("filament_settings_id"));
    let vendors = as_list(settings.get("filament_vendor"));
    let ids = as_list(settings.get("filament_ids"));
    let mut ams = String::new();
    for (key, label) in [
        ("ams_mapping", "AMS-mapping"),
        ("filament_ams_id", "AMS-slot"),
        ("filament_tray_id", "Tray-ID"),
    ] {
        let values = as_list(settings.get(key));
        let value = at(&values, index);
        if !value.is_empty() && value.to_lowercase() != "none" && value.to_lowercase() != "null" {
            ams = format!("{label}: {value}");
            break;
        }
    }
    let settings_name = at(&names, index);
    let mut brand = at(&vendors, index);
    if brand.is_empty() && settings_name.to_lowercase().contains("bambu") {
        brand = "Bambu Lab".to_string();
    }
    (
        at(&types, index),
        normalize_color(&at(&colors, index)),
        clean_profile_name(&settings_name),
        brand,
        at(&ids, index),
        ams,
    )
}

fn printer_from_settings(settings: &serde_json::Value) -> String {
    for key in ["printer_model", "printer_settings_id", "printer_preset_name"] {
        if let Some(value) = settings.get(key).and_then(|v| v.as_str()) {
            let model = value.split('@').next().unwrap_or("").trim();
            if !model.is_empty() {
                return model.to_string();
            }
        }
    }
    String::new()
}

#[derive(Default, Clone)]
struct SlicePlateAcc {
    index: i64,
    name: String,
    metadata: BTreeMap<String, String>,
    filaments: Vec<ParsedFilament>,
}

fn parse_filament_element(element: &BytesStart<'_>) -> Option<ParsedFilament> {
    let raw_id = {
        let value = attr(element, "id");
        if value.is_empty() { attr(element, "filament_id") } else { value }
    };
    let filament_id: Option<i64> = raw_id.parse::<f64>().ok().map(|v| v as i64);
    let color_raw = {
        let value = attr(element, "color");
        if value.is_empty() { attr(element, "filament_colour") } else { value }
    };
    let mut filament = ParsedFilament {
        filament_type: {
            let value = attr(element, "type");
            if value.is_empty() { attr(element, "filament_type") } else { value }
        },

        grams: to_float(&{
            let value = attr(element, "used_g");
            if value.is_empty() { attr(element, "weight") } else { value }
        })
        .unwrap_or(0.0),
        meters: to_float(&{
            let value = attr(element, "used_m");
            if value.is_empty() { attr(element, "length") } else { value }
        })
        .unwrap_or(0.0),
        tray_info_idx: {
            let value = attr(element, "tray_info_idx");
            if value.is_empty() { attr(element, "tray_id") } else { value }
        },
        name: {
            let value = attr(element, "name");
            if value.is_empty() { attr(element, "filament_name") } else { value }
        },
        color_hex: normalize_color(&color_raw),
        ..Default::default()
    };
    filament.filament_type = filament.filament_type.trim().to_string();
    let slot = {
        let mut value = attr(element, "ams_id");
        if value.is_empty() { value = attr(element, "ams_slot"); }
        if value.is_empty() { value = attr(element, "slot_id"); }
        if value.is_empty() { value = attr(element, "spool_id"); }
        value
    };
    if !slot.trim().is_empty() {
        filament.ams_info = format!("AMS/spoel: {}", slot.trim());
    }
    let _ = filament_id;
    if filament.grams <= 0.0 && filament.meters <= 0.0 {
        filament.grams = 0.0;
    }
    if filament.filament_type.is_empty()
        && filament.color_hex.is_empty()
        && filament.grams <= 0.0
        && filament.meters <= 0.0
        && filament.tray_info_idx.is_empty()
    {
        return None;
    }
    Some(filament)
}

fn parse_slice_info(text: &str) -> (Vec<SlicePlateAcc>, BTreeMap<String, String>, Vec<String>) {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(true);
    let mut plates: Vec<SlicePlateAcc> = Vec::new();
    let mut header: BTreeMap<String, String> = BTreeMap::new();
    let mut objects: Vec<String> = Vec::new();
    let mut current: Option<SlicePlateAcc> = None;
    let mut depth_plate = 0usize;
    let mut depth = 0usize;
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                depth += 1;
                let tag = local_name(element.name().as_ref());
                match tag.as_str() {
                    "header_item" => {
                        let key = {
                            let value = attr(&element, "key");
                            if value.is_empty() { attr(&element, "name") } else { value }
                        };
                        if !key.trim().is_empty() {
                            header.insert(key.trim().to_string(), attr(&element, "value"));
                        }
                    }
                    "object" => {
                        let name = attr(&element, "name");
                        if !name.trim().is_empty() && !objects.contains(&name) {
                            objects.push(name);
                        }
                    }
                    "plate" => {
                        current = Some(SlicePlateAcc {
                            index: (plates.len() + 1) as i64,
                            ..Default::default()
                        });
                        depth_plate = depth;
                    }
                    "metadata" if depth_plate > 0 && current.is_some() => {
                        let key = attr(&element, "key");
                        if !key.is_empty() {
                            if let Some(plate) = current.as_mut() {
                                plate.metadata.insert(key, attr(&element, "value"));
                            }
                        }
                    }
                    "filament" => {
                        if let Some(filament) = parse_filament_element(&element) {
                            if let Some(plate) = current.as_mut() {
                                plate.filaments.push(filament);
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(element)) => {
                let tag = local_name(element.name().as_ref());
                match tag.as_str() {
                    "header_item" => {
                        let key = {
                            let value = attr(&element, "key");
                            if value.is_empty() { attr(&element, "name") } else { value }
                        };
                        if !key.trim().is_empty() {
                            header.insert(key.trim().to_string(), attr(&element, "value"));
                        }
                    }
                    "object" => {
                        let name = attr(&element, "name");
                        if !name.trim().is_empty() && !objects.contains(&name) {
                            objects.push(name);
                        }
                    }
                    "metadata" => {
                        if let Some(plate) = current.as_mut() {
                            let key = attr(&element, "key");
                            if !key.is_empty() {
                                plate.metadata.insert(key, attr(&element, "value"));
                            }
                        }
                    }
                    "filament" => {
                        if let Some(filament) = parse_filament_element(&element) {
                            if let Some(plate) = current.as_mut() {
                                plate.filaments.push(filament);
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::End(element)) => {
                let tag = local_name(element.name().as_ref());
                if tag == "plate" && depth == depth_plate {
                    if let Some(mut plate) = current.take() {
                        let raw = {
                            let mut value = plate.metadata.get("index").cloned().unwrap_or_default();
                            if value.is_empty() { value = plate.metadata.get("plater_id").cloned().unwrap_or_default(); }
                            if value.is_empty() { value = plate.metadata.get("plate_index").cloned().unwrap_or_default(); }
                            value
                        };
                        plate.index = to_float(&raw).map(|v| v as i64).unwrap_or(plate.index);
                        plate.name = {
                            let mut value = plate.metadata.get("name").cloned().unwrap_or_default();
                            if value.is_empty() { value = plate.metadata.get("plater_name").cloned().unwrap_or_default(); }
                            value
                        };
                        plates.push(plate);
                    }
                    depth_plate = 0;
                }
                depth = depth.saturating_sub(1);
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
    }
    let mut unique: BTreeMap<i64, SlicePlateAcc> = BTreeMap::new();
    for plate in plates {
        unique
            .entry(plate.index)
            .and_modify(|existing| {
                if existing.filaments.is_empty() && !plate.filaments.is_empty() {
                    *existing = plate.clone();
                }
            })
            .or_insert(plate);
    }
    (unique.into_values().collect(), header, objects)
}

fn parse_model_settings(text: &str) -> (Vec<BTreeMap<String, String>>, Vec<String>) {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(true);
    let mut plates: Vec<BTreeMap<String, String>> = Vec::new();
    let mut objects: Vec<String> = Vec::new();
    let mut current: Option<BTreeMap<String, String>> = None;
    let mut depth = 0usize;
    let mut plate_depth = 0usize;
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                depth += 1;
                let tag = local_name(element.name().as_ref());
                if tag == "plate" {
                    current = Some(BTreeMap::new());
                    plate_depth = depth;
                } else if tag == "metadata" {
                    let key = attr(&element, "key");
                    let value = attr(&element, "value");
                    if let Some(plate) = current.as_mut() {
                        if !key.is_empty() {
                            plate.insert(key, value.clone());
                        }
                    } else if key == "name" && !value.trim().is_empty() && !objects.contains(&value) {
                        objects.push(value);
                    }
                }
            }
            Ok(Event::Empty(element)) => {
                let tag = local_name(element.name().as_ref());
                if tag == "metadata" {
                    let key = attr(&element, "key");
                    let value = attr(&element, "value");
                    if let Some(plate) = current.as_mut() {
                        if !key.is_empty() {
                            plate.insert(key, value.clone());
                        }
                    } else if key == "name" && !value.trim().is_empty() && !objects.contains(&value) {
                        objects.push(value);
                    }
                }
            }
            Ok(Event::End(element)) => {
                if local_name(element.name().as_ref()) == "plate" && depth == plate_depth {
                    if let Some(plate) = current.take() {
                        plates.push(plate);
                    }
                    plate_depth = 0;
                }
                depth = depth.saturating_sub(1);
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
    }
    (plates, objects)
}

fn parse_model_title(text: &str) -> String {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(true);
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) | Ok(Event::Empty(element)) => {
                if local_name(element.name().as_ref()) == "metadata" {
                    let key = {
                        let mut value = attr(&element, "name");
                        if value.is_empty() { value = attr(&element, "key"); }
                        value.to_lowercase()
                    };
                    if key == "title" || key == "name" {
                        let value = attr(&element, "value");
                        if !value.trim().is_empty() {
                            return value.trim().to_string();
                        }
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    String::new()
}

fn parse_profile_config(text: &str) -> BTreeMap<String, String> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(true);
    let mut out = BTreeMap::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) | Ok(Event::Empty(element)) => {
                if local_name(element.name().as_ref()) == "metadata" {
                    let key = attr(&element, "key");
                    if !key.is_empty() {
                        out.insert(key, attr(&element, "value"));
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

fn grams_from_meters(meters: f64, material: &str) -> f64 {
    if meters <= 0.0 {
        return 0.0;
    }
    let density = match material.trim().to_uppercase().as_str() {
        "PLA" | "PLA+" => 1.24,
        "PETG" => 1.27,
        "ABS" => 1.04,
        "ASA" => 1.07,
        "TPU" => 1.21,
        "PA" | "NYLON" => 1.14,
        "PC" => 1.20,
        "PVA" => 1.23,
        "HIPS" => 1.04,
        "PCTG" => 1.23,
        _ => 1.24,
    };
    let radius = 1.75 / 2.0;
    let volume_cm3 = meters * 1000.0 * std::f64::consts::PI * radius * radius / 1000.0;
    (volume_cm3 * density * 100.0).round() / 100.0
}

fn parse_gcode_metadata(text: &str) -> (Option<i64>, Vec<f64>) {
    let mut seconds: Option<i64> = None;
    let mut grams: Vec<f64> = Vec::new();
    for line in text.lines().take(8000) {
        let lower = line.to_lowercase();
        if seconds.is_none() {
            for label in ["total estimated time", "estimated printing time", "model printing time", "total print time"] {
                if let Some(position) = lower.find(label) {
                    let rest = line[position + label.len()..]
                        .trim_start_matches([':', '='])
                        .trim();
                    let part = rest.split(';').next().unwrap_or(rest).trim();
                    if let Some(parsed) = parse_duration(part) {
                        if parsed > 0.0 {
                            seconds = Some(parsed.round() as i64);
                            break;
                        }
                    }
                }
            }
        }
        if grams.is_empty()
            && (lower.contains("filament used [g]") || lower.contains("total filament weight [g]"))
            && lower.contains('=')
        {
            if let Some((_, value)) = line.split_once('=') {
                let values: Vec<f64> = value
                    .split([',', ' '])
                    .filter_map(|part| part.trim().parse::<f64>().ok())
                    .collect();
                if !values.is_empty() {
                    grams = values;
                }
            }
        }
    }
    (seconds, grams)
}

fn stem(path: &Path) -> String {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let lower = name.to_lowercase();
    if lower.ends_with(".gcode.3mf") {
        name[..name.len() - 10].to_string()
    } else if lower.ends_with(".3mf") {
        name[..name.len() - 4].to_string()
    } else {
        path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or(name)
    }
}

fn find_name(names: &[String], target: &str) -> Option<usize> {
    let wanted = target.replace('\\', "/").trim_start_matches('/').to_lowercase();
    names.iter().position(|name| {
        name.replace('\\', "/").trim_start_matches('/').to_lowercase() == wanted
    })
}

fn find_thumbnail_name(names: &[String], plate_index: i64, preferred: &str) -> Option<usize> {
    let mut candidates: Vec<String> = Vec::new();
    if !preferred.is_empty() {
        candidates.push(preferred.to_string());
    }
    candidates.extend([
        format!("Metadata/plate_{plate_index}.png"),
        format!("Metadata/plate_{plate_index}_small.png"),
        format!("Metadata/top_{plate_index}.png"),
        format!("Metadata/plate_no_light_{plate_index}.png"),
    ]);
    for candidate in candidates {
        if let Some(index) = find_name(names, &candidate) {
            return Some(index);
        }
    }
    names.iter().position(|name| {
        let lower = name.to_lowercase();
        lower.starts_with("metadata/") && lower.ends_with(".png") && lower.contains("plate_")
    })
}

pub fn read_3mf(path: &Path) -> ThreeMfResult<ThreeMfData> {
    let file = std::fs::File::open(path)
        .map_err(|e| format!("Het bestand {} kon niet worden geopend: {e}", path.display()))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|_| format!("Het bestand {} is geen geldig 3MF-archief of is beschadigd.", path.display()))?;
    let names: Vec<String> = (0..archive.len())
        .filter_map(|index| archive.by_index(index).ok().map(|file| file.name().to_string()))
        .collect();
    if names.is_empty() {
        return Err(format!("Het bestand {} is leeg.", path.display()));
    }
    if !names.iter().any(|name| name.to_lowercase().ends_with(".model"))
        && !names.iter().any(|name| name.to_lowercase().starts_with("metadata/"))
    {
        return Err(format!("Het bestand {} bevat geen 3MF-model of slicerinformatie.", path.display()));
    }

    let mut read_entry = |target: &str| -> Option<Vec<u8>> {
        let index = find_name(&names, target)?;
        let mut file = archive.by_index(index).ok()?;
        let mut buffer = Vec::new();
        file.read_to_end(&mut buffer).ok()?;
        Some(buffer)
    };
    let read_text = |bytes: Option<Vec<u8>>| -> Option<String> {
        bytes.map(|data| String::from_utf8_lossy(&data).trim_start_matches('\u{feff}').to_string())
    };

    let slice_text = read_text(read_entry("Metadata/slice_info.config"));
    let project_text = read_text(read_entry("Metadata/project_settings.config"));
    let model_settings_text = read_text(read_entry("Metadata/model_settings.config"));
    let model_text = read_text(read_entry("3D/3dmodel.model"));
    let profile_text = read_text(read_entry("Metadata/print_profile.config"));

    let (slice_plates, header, object_names) = slice_text
        .as_deref()
        .map(parse_slice_info)
        .unwrap_or_default();
    let settings: serde_json::Value = project_text
        .as_deref()
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or(serde_json::Value::Null);
    let (model_plates, model_objects) = model_settings_text
        .as_deref()
        .map(parse_model_settings)
        .unwrap_or_default();
    let title = model_text.as_deref().map(parse_model_title).unwrap_or_default();
    let profile_config = profile_text.as_deref().map(parse_profile_config).unwrap_or_default();

    let mut plate_by_index: BTreeMap<i64, BTreeMap<String, String>> = BTreeMap::new();
    for (position, metadata) in model_plates.iter().enumerate() {
        let raw = metadata
            .get("plater_id")
            .or_else(|| metadata.get("index"))
            .cloned()
            .unwrap_or_else(|| (position + 1).to_string());
        let index = to_float(&raw).map(|v| v as i64).unwrap_or((position + 1) as i64);
        plate_by_index.insert(index, metadata.clone());
    }

    let printer_model = {
        let from_settings = printer_from_settings(&settings);
        if !from_settings.is_empty() {
            from_settings
        } else {
            profile_config.get("printer_model").cloned().unwrap_or_default()
        }
    };
    let slicer_version = header
        .get("x-bbl-client-version")
        .cloned()
        .or_else(|| header.get("X-BBL-Client-Version").cloned())
        .or_else(|| settings.get("version").and_then(|v| v.as_str()).map(|v| v.to_string()))
        .unwrap_or_default();

    let data_name = if !title.trim().is_empty() {
        title.trim().to_string()
    } else if let Some(first) = object_names.first().or_else(|| model_objects.first()) {
        first.clone()
    } else {
        stem(path)
    };

    let mut plate_count = slice_plates.len().max(plate_by_index.len()).max(1) as i64;
    if !slice_plates.is_empty() {
        plate_count = slice_plates.len() as i64;
    }

    let mut data = ThreeMfData {
        path: path.to_path_buf(),
        name: data_name,
        printer_model: printer_model.trim().to_string(),
        slicer_version: slicer_version.trim().to_string(),
        plate_count,
        metadata: serde_json::json!({
            "bestandsnaam": path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            "slice_info": !slice_plates.is_empty(),
            "model_settings": !model_plates.is_empty(),
            "project_settings": !settings.is_null(),
        }),
        ..Default::default()
    };

    for (_, metadata) in plate_by_index.iter() {
        if let Some(name) = metadata.get("plater_name").filter(|n| !n.trim().is_empty()) {
            data.name = name.trim().to_string();
            break;
        }
    }

    let gcode_names: Vec<String> = names
        .iter()
        .filter(|name| {
            let lower = name.to_lowercase();
            lower.starts_with("metadata/plate_") && lower.ends_with(".gcode")
        })
        .cloned()
        .collect();
    data.is_sliced = !slice_plates.is_empty() || !gcode_names.is_empty();

    // Merge the filaments of all plates.
    let mut merged: Vec<ParsedFilament> = Vec::new();
    let mut predictions: Vec<f64> = Vec::new();
    for plate in &slice_plates {
        let prediction = plate
            .metadata
            .get("prediction")
            .or_else(|| plate.metadata.get("estimated_time"))
            .or_else(|| plate.metadata.get("print_time"))
            .and_then(|value| parse_duration(value));
        if let Some(seconds) = prediction {
            if seconds > 0.0 {
                predictions.push(seconds);
            }
        }
        let mut plate_known_grams = 0.0;
        for (position, raw) in plate.filaments.iter().enumerate() {
            let (meta_type, meta_color, meta_name, meta_brand, meta_id, meta_ams) =
                meta_for_index(&settings, None, position);
            let filament_type = if !raw.filament_type.is_empty() { raw.filament_type.clone() } else { meta_type };
            let color = if !raw.color_hex.is_empty() && raw.color_hex != "#808080" {
                raw.color_hex.clone()
            } else if !meta_color.is_empty() {
                meta_color
            } else {
                "#808080".to_string()
            };
            let brand = if !raw.brand.is_empty() {
                raw.brand.clone()
            } else {
                meta_brand.clone()
            };
            let name = if !raw.name.is_empty() { raw.name.clone() } else { meta_name };
            let filament_key = if !raw.tray_info_idx.is_empty() { raw.tray_info_idx.clone() } else { meta_id };
            let ams = if !raw.ams_info.is_empty() { raw.ams_info.clone() } else { meta_ams };
            let mut grams = raw.grams;
            let mut estimated = false;
            if grams <= 0.0 && raw.meters > 0.0 {
                grams = grams_from_meters(raw.meters, &filament_type);
                estimated = grams > 0.0;
            }
            if grams <= 0.0 && filament_type.is_empty() && color == "#808080" {
                continue;
            }
            if grams > 0.0 {
                plate_known_grams += grams;
            }
            let key = (
                filament_type.to_lowercase(),
                color.to_uppercase(),
                brand.to_lowercase(),
                name.to_lowercase(),
                filament_key.to_lowercase(),
            );
            if let Some(existing) = merged.iter_mut().find(|item| {
                (
                    item.filament_type.to_lowercase(),
                    item.color_hex.to_uppercase(),
                    item.brand.to_lowercase(),
                    item.name.to_lowercase(),
                    item.filament_id.to_lowercase(),
                ) == key
            }) {
                existing.grams = ((existing.grams + grams) * 1000.0).round() / 1000.0;
                existing.meters = ((existing.meters + raw.meters) * 1000.0).round() / 1000.0;
                if existing.ams_info.is_empty() {
                    existing.ams_info = ams;
                }
                existing.estimated = existing.estimated || estimated;
            } else {
                merged.push(ParsedFilament {
                    filament_type: if filament_type.is_empty() { "Onbekend".to_string() } else { filament_type },
                    brand,
                    color_hex: color,
                    name,
                    grams: (grams * 1000.0).round() / 1000.0,
                    meters: (raw.meters * 1000.0).round() / 1000.0,
                    tray_info_idx: raw.tray_info_idx.clone(),
                    filament_id: filament_key,
                    ams_info: ams,
                    estimated,
                });
            }
            if estimated {
                let message = "Het gewicht van een filament is geschat uit de filamentlengte; de slicer gaf geen gewicht mee.".to_string();
                if !data.warnings.contains(&message) {
                    data.warnings.push(message);
                }
            }
        }
        if plate_known_grams <= 0.0 {
            if let Some(weight) = plate.metadata.get("weight").or_else(|| plate.metadata.get("total_weight")) {
                if let Some(value) = to_float(weight) {
                    if value > 0.0 {
                        let (meta_type, meta_color, meta_name, meta_brand, meta_id, meta_ams) =
                            meta_for_index(&settings, None, 0);
                        merged.push(ParsedFilament {
                            filament_type: if meta_type.is_empty() { "Onbekend".to_string() } else { meta_type },
                            brand: meta_brand,
                            color_hex: if meta_color.is_empty() { "#808080".to_string() } else { meta_color },
                            name: meta_name,
                            grams: (value * 1000.0).round() / 1000.0,
                            filament_id: meta_id,
                            ams_info: meta_ams,
                            ..Default::default()
                        });
                    }
                }
            }
        }
    }

    if merged.is_empty() {
        let types = as_list(settings.get("filament_type"));
        let colors = as_list(settings.get("filament_colour").or_else(|| settings.get("filament_color")));
        for index in 0..types.len().max(colors.len()).max(1) {
            let (meta_type, meta_color, meta_name, meta_brand, meta_id, meta_ams) =
                meta_for_index(&settings, None, index);
            if meta_type.is_empty() && meta_color.is_empty() && meta_id.is_empty() {
                continue;
            }
            merged.push(ParsedFilament {
                filament_type: if meta_type.is_empty() { "Onbekend".to_string() } else { meta_type },
                brand: meta_brand,
                color_hex: if meta_color.is_empty() { "#808080".to_string() } else { meta_color },
                name: meta_name,
                grams: 0.0,
                filament_id: meta_id,
                ams_info: meta_ams,
                ..Default::default()
            });
        }
    }
    data.filaments = merged;

    // Plate details.
    let mut plates: Vec<ParsedPlate> = Vec::new();
    for plate in &slice_plates {
        let meta = plate_by_index.get(&plate.index);
        let name = if !plate.name.trim().is_empty() {
            plate.name.clone()
        } else if let Some(name) = meta.and_then(|m| m.get("plater_name")).filter(|n| !n.trim().is_empty()) {
            name.clone()
        } else {
            format!("Plaat {}", plate.index)
        };
        let mut grams: f64 = plate.filaments.iter().map(|f| f.grams).sum();
        if grams <= 0.0 {
            if let Some(value) = plate.metadata.get("weight").or_else(|| plate.metadata.get("total_weight")) {
                grams = to_float(value).unwrap_or(0.0);
            }
        }
        let seconds = plate
            .metadata
            .get("prediction")
            .or_else(|| plate.metadata.get("estimated_time"))
            .or_else(|| plate.metadata.get("print_time"))
            .and_then(|value| parse_duration(value))
            .unwrap_or(0.0);
        let thumbnail = plate
            .metadata
            .get("thumbnail_file")
            .cloned()
            .or_else(|| meta.and_then(|m| m.get("thumbnail_file")).cloned())
            .unwrap_or_default();
        plates.push(ParsedPlate {
            index: plate.index,
            name,
            print_time_seconds: seconds.round() as i64,
            grams: (grams * 1000.0).round() / 1000.0,
            thumbnail_file: thumbnail,
        });
    }
    if plates.is_empty() && !plate_by_index.is_empty() {
        for (index, meta) in plate_by_index.iter() {
            let name = meta
                .get("plater_name")
                .filter(|n| !n.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| format!("Plaat {index}"));
            plates.push(ParsedPlate {
                index: *index,
                name,
                thumbnail_file: meta.get("thumbnail_file").cloned().unwrap_or_default(),
                ..Default::default()
            });
        }
    }
    if plates.is_empty() {
        plates.push(ParsedPlate {
            index: 1,
            name: if data.name.is_empty() { "Plaat 1".to_string() } else { data.name.clone() },
            ..Default::default()
        });
    }
    data.plates = plates;

    if !predictions.is_empty() {
        data.print_time_seconds = predictions.iter().sum::<f64>().round() as i64;
    }
    data.total_grams = ((data.filaments.iter().map(|f| f.grams).sum::<f64>()) * 1000.0).round() / 1000.0;

    // Fall back to the G-code header when the slice info has no usable values.
    if (data.print_time_seconds <= 0 || data.total_grams <= 0.0) && !gcode_names.is_empty() {
        let mut text = String::new();
        for name in gcode_names.iter().take(4) {
            if let Some(index) = names.iter().position(|n| n == name) {
                if let Ok(mut file) = archive.by_index(index) {
                    let mut buffer = vec![0u8; 1_000_000];
                    if let Ok(size) = file.read(&mut buffer) {
                        text.push_str(&String::from_utf8_lossy(&buffer[..size]));
                    }
                }
            }
        }
        let (seconds, grams) = parse_gcode_metadata(&text);
        if data.print_time_seconds <= 0 {
            if let Some(seconds) = seconds {
                data.print_time_seconds = seconds;
            }
        }
        if data.total_grams <= 0.0 && !grams.is_empty() {
            if data.filaments.len() == 1 && data.filaments[0].grams <= 0.0 {
                data.filaments[0].grams = grams[0];
            } else if !data.filaments.is_empty() {
                for (filament, value) in data.filaments.iter_mut().zip(grams.iter()) {
                    filament.grams = *value;
                }
            }
            data.total_grams = data.filaments.iter().map(|f| f.grams).sum();
        }
    }

    if data.printer_model.is_empty() {
        data.warnings.push("Printermodel niet gevonden in het bestand; het standaardmodel wordt gebruikt.".to_string());
    }
    if data.print_time_seconds <= 0 {
        data.warnings.push("Printtijd ontbreekt in de slicerinformatie.".to_string());
    }
    if data.total_grams <= 0.0 {
        data.warnings.push("Filamentgewicht ontbreekt in de slicerinformatie.".to_string());
    }
    if !data.is_sliced {
        data.warnings.push("Dit lijkt een niet-gesliced projectbestand. Printtijd en filamentverbruik zijn niet beschikbaar.".to_string());
    }

    // Thumbnail.
    let primary_index = slice_plates.first().map(|p| p.index).unwrap_or(1);
    let preferred = slice_plates
        .first()
        .and_then(|p| p.metadata.get("thumbnail_file").cloned())
        .or_else(|| plate_by_index.get(&primary_index).and_then(|m| m.get("thumbnail_file").cloned()))
        .unwrap_or_default();
    if let Some(index) = find_thumbnail_name(&names, primary_index, &preferred) {
        if let Ok(mut file) = archive.by_index(index) {
            let mut data_bytes = Vec::new();
            if file.read_to_end(&mut data_bytes).is_ok() && is_png(&data_bytes) {
                data.thumbnail_bytes = Some(data_bytes);
            }
        }
    }
    if data.thumbnail_bytes.is_none() {
        data.warnings.push("Geen bruikbare printafbeelding gevonden in het 3MF-bestand.".to_string());
    }

    Ok(data)
}

fn is_png(data: &[u8]) -> bool {
    data.len() > 8 && data.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_filament_vendor_does_not_invent_a_brand() {
        let settings = serde_json::json!({
            "filament_type": ["PLA"],
            "filament_settings_id": ["PLA"],
            "filament_ids": ["GFL99"],
            "filament_vendor": [""],
            "filament_colour": ["#000000"]
        });
        let (material, _color, name, brand, id, _ams) = meta_for_index(&settings, None, 0);
        assert_eq!(material, "PLA");
        assert_eq!(name, "PLA");
        assert_eq!(id, "GFL99");
        assert_eq!(brand, "");
    }

    #[test]
    fn parsed_vendor_is_used_when_present() {
        let settings = serde_json::json!({
            "filament_type": ["PLA"],
            "filament_settings_id": ["Generic PLA"],
            "filament_ids": ["GFL99"],
            "filament_vendor": ["Generic"],
            "filament_colour": ["#000000"]
        });
        let (_material, _color, name, brand, id, _ams) = meta_for_index(&settings, None, 0);
        assert_eq!(name, "PLA");
        assert_eq!(brand, "Generic");
        assert_eq!(id, "GFL99");
    }
}
