//! Import of 3MF files into the database.

use std::fs::File;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::calc;
use crate::db::Db;
use crate::format;
use crate::models::{FilamentProfile, FilamentUsage, PrintJob};
use crate::paths::Paths;
use crate::settings::AppSettings;
use crate::three_mf::{read_3mf, ThreeMfData};

#[derive(Clone, Debug, Default)]
pub struct ImportOutcome {
    pub status: String,
    pub message: String,
    pub print_id: Option<i64>,
    pub warnings: Vec<String>,
}

impl ImportOutcome {
    pub fn ok(&self) -> bool {
        self.status == "imported"
    }
}

fn hash_file(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(|e| format!("Het bestand kon niet worden gelezen: {e}"))?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher).map_err(|e| format!("Het bestand kon niet worden gelezen: {e}"))?;
    Ok(hex::encode(hasher.finalize()))
}

fn archive_source(paths: &Paths, source: &Path, move_file: bool) -> PathBuf {
    let target_dir = paths.processed();
    let _ = std::fs::create_dir_all(&target_dir);
    if source.starts_with(&target_dir) {
        return source.to_path_buf();
    }
    let name = source.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let stem = source.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let suffix = source.extension().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let mut target = target_dir.join(&name);
    let mut counter = 1;
    while target.exists() {
        target = target_dir.join(format!("{stem}_{counter}.{suffix}"));
        counter += 1;
    }
    let result = if move_file {
        std::fs::rename(source, &target).or_else(|_| {
            std::fs::copy(source, &target).map(|_| ()).and_then(|_| std::fs::remove_file(source))
        })
    } else {
        std::fs::copy(source, &target).map(|_| ())
    };
    if result.is_ok() {
        target
    } else {
        source.to_path_buf()
    }
}

pub fn save_thumbnail(paths: &Paths, hash: &str, name: &str, bytes: &[u8]) -> Option<PathBuf> {
    if bytes.is_empty() {
        return None;
    }
    let folder = paths.thumbnails();
    std::fs::create_dir_all(&folder).ok()?;
    let slug: String = format::slugify(&format::safe_filename(name)).chars().take(40).collect();
    let file = folder.join(format!("{}_{slug}.png", &hash[..hash.len().min(20)]));
    std::fs::write(&file, bytes).ok()?;
    Some(file)
}

pub fn plate_metadata(data: &ThreeMfData) -> Vec<serde_json::Value> {
    data.plates
        .iter()
        .enumerate()
        .map(|(position, plate)| {
            serde_json::json!({
                "index": position + 1,
                "name": if plate.name.is_empty() { format!("Plaat {}", position + 1) } else { plate.name.clone() },
                "print_time_seconds": plate.print_time_seconds,
                "grams": plate.grams,
                "thumbnail_file": plate.thumbnail_file,
            })
        })
        .collect()
}

fn prepare_usages(
    db: &Db,
    data: &ThreeMfData,
    warnings: &mut Vec<String>,
) -> Vec<FilamentUsage> {
    let mut usages: Vec<FilamentUsage> = Vec::new();
    let mut seen_price_profiles: Vec<i64> = Vec::new();
    for (position, parsed) in data.filaments.iter().enumerate() {
        let filament_key = if !parsed.filament_id.is_empty() {
            parsed.filament_id.clone()
        } else {
            parsed.tray_info_idx.clone()
        };
        let tray = if parsed.tray_info_idx.is_empty() { filament_key.clone() } else { parsed.tray_info_idx.clone() };
        let mut profile = db.find_filament_for_import(
            &tray,
            &parsed.filament_type,
            &parsed.color_hex,
            &parsed.brand,
            &parsed.name,
        );
        let mut created = false;
        if profile.is_none() {
            let brand = parsed.brand.clone();
            let label = if !parsed.name.is_empty() {
                parsed.name.clone()
            } else if !parsed.filament_type.is_empty() {
                parsed.filament_type.clone()
            } else {
                "Onbekend".to_string()
            };
            let new_profile = FilamentProfile {
                name: label,
                brand,
                material: if parsed.filament_type.is_empty() { "Onbekend".to_string() } else { parsed.filament_type.clone() },
                color_hex: if parsed.color_hex.is_empty() { "#808080".to_string() } else { parsed.color_hex.clone() },
                purchase_price_cents: 0,
                roll_weight_g: 1000.0,
                remaining_g: None,
                tray_info_idx: parsed.tray_info_idx.clone(),
                notes: "Automatisch aangemaakt bij import.".to_string(),
                filament_id: filament_key.clone(),
                price_set: false,
                auto_created: true,
                ..Default::default()
            };
            if let Ok(id) = db.add_filament(&new_profile) {
                profile = db.get_filament(id);
                created = true;
            }
        }

        let price_known = profile
            .as_ref()
            .map(|p| p.price_set && p.price_per_kg_cents() > 0)
            .unwrap_or(false);
        let price = if price_known {
            profile.as_ref().map(|p| p.price_per_kg_cents()).unwrap_or(0)
        } else {
            0
        };
        let usage = FilamentUsage {
            profile_id: profile.as_ref().and_then(|p| p.id),
            name: if !parsed.name.is_empty() {
                parsed.name.clone()
            } else {
                profile.as_ref().map(|p| p.name.clone()).unwrap_or_default()
            },
            filament_type: if parsed.filament_type.is_empty() { "Onbekend".to_string() } else { parsed.filament_type.clone() },
            brand: if !parsed.brand.is_empty() {
                parsed.brand.clone()
            } else {
                profile.as_ref().map(|p| p.brand.clone()).unwrap_or_default()
            },
            color_hex: if parsed.color_hex.is_empty() { "#808080".to_string() } else { parsed.color_hex.clone() },
            grams: (parsed.grams * 1000.0).round() / 1000.0,
            meters: (parsed.meters * 1000.0).round() / 1000.0,
            price_per_kg_cents: price,
            material_cost_cents: if price_known { calc::material_cost_cents(parsed.grams, price) } else { 0 },
            tray_info_idx: parsed.tray_info_idx.clone(),
            filament_id: filament_key.clone(),
            profile_name: profile.as_ref().map(|p| p.display_name()).unwrap_or_default(),
            ams_info: parsed.ams_info.clone(),
            price_set: price_known,
            position: position as i64 + 1,
            linked_manually: false,
            raw_json: serde_json::json!({ "bron": "3mf", "filament_id": filament_key }).to_string(),
            ..Default::default()
        };
        if let Some(profile_ref) = profile.as_ref() {
            if !price_known {
                if let Some(id) = profile_ref.id {
                    if !seen_price_profiles.contains(&id) {
                        seen_price_profiles.push(id);
                        warnings.push(format!(
                            "Prijs ontbreekt voor {}; stel de prijs per kilogram in om de kosten te berekenen.",
                            profile_ref.display_name()
                        ));
                    }
                }
            }
            if created {
                warnings.push(format!(
                    "Nieuw filamentprofiel aangemaakt: {}.",
                    profile_ref.display_name()
                ));
            }
        } else {
            let label = if parsed.filament_type.is_empty() {
                "onbekend filament".to_string()
            } else {
                parsed.filament_type.clone()
            };
            let message = format!(
                "Geen filamentprofiel gekoppeld voor {label}; de materiaalkosten zijn niet inbegrepen."
            );
            if !warnings.contains(&message) {
                warnings.push(message);
            }
        }
        usages.push(usage);
    }
    if usages.is_empty() {
        warnings.push("Geen filamentinformatie gevonden; de print bevat geen materiaalkosten.".to_string());
    }
    usages
}

/// Turn parsed slicer data into a print with costs, using the filament, printer
/// and electricity profiles. Shared by the 3MF import and the Bambu companion,
/// so both always calculate the same price.
pub fn draft_print(
    db: &Db,
    settings: &AppSettings,
    data: &ThreeMfData,
    warnings: &mut Vec<String>,
) -> (PrintJob, Vec<FilamentUsage>) {
    let usages = prepare_usages(db, data, warnings);
    let printer = db.printer_for_import(&data.printer_model, settings.default_printer_id);
    let energy_profile = printer
        .as_ref()
        .and_then(|p| p.electricity_profile_id)
        .and_then(|id| db.get_electricity_profile(id))
        .or_else(|| db.default_electricity_profile());
    let mut cost_settings = settings.cost_settings();
    if let Some(profile) = energy_profile.as_ref() {
        cost_settings.electricity_price_cents_per_kwh = profile.price_cents_per_kwh.max(0);
    }
    if let Some(printer) = printer.as_ref() {
        if printer.max_power_watts > 0 {
            cost_settings.printer_power_watts = printer.max_power_watts;
        }
        if printer.machine_rate_cents_per_hour > 0 {
            cost_settings.machine_rate_cents_per_hour = printer.machine_rate_cents_per_hour;
        }
    }
    let breakdown = calc::calculate(
        &usages.iter().map(|u| (u.grams, u.price_per_kg_cents)).collect::<Vec<_>>(),
        data.print_time_seconds,
        &cost_settings,
    );

    let printer_model = if data.printer_model.trim().is_empty() {
        printer
            .as_ref()
            .map(|p| if p.model.trim().is_empty() { p.name.clone() } else { p.model.clone() })
            .unwrap_or_else(|| settings.default_printer_model.clone())
    } else {
        data.printer_model.trim().to_string()
    };
    if data.printer_model.trim().is_empty() && !settings.default_printer_model.trim().is_empty() {
        warnings.push(format!(
            "Printermodel niet gevonden; standaardmodel '{}' gebruikt.",
            settings.default_printer_model
        ));
    }

    let job = PrintJob {
        name: data.name.trim().to_string(),
        printer_model,
        plate_count: data.plate_count.max(1),
        quantity: 1,
        print_time_seconds: data.print_time_seconds,
        slicer_version: data.slicer_version.clone(),
        material_cost_cents: breakdown.material_cents,
        energy_cost_cents: breakdown.energy_cents,
        machine_cost_cents: breakdown.machine_cents,
        extra_cost_cents: breakdown.extra_cents,
        extra_cost_description: settings.extra_cost_description.clone(),
        total_cost_cents: breakdown.total_cents,
        energy_kwh: (breakdown.energy_kwh * 1_000_000.0).round() / 1_000_000.0,
        electricity_price_cents_per_kwh: cost_settings.electricity_price_cents_per_kwh,
        printer_power_watts: cost_settings.printer_power_watts,
        machine_rate_cents_per_hour: cost_settings.machine_rate_cents_per_hour,
        printer_id: printer.as_ref().and_then(|p| p.id),
        electricity_profile_id: energy_profile.as_ref().and_then(|p| p.id),
        status: "new".to_string(),
        ..Default::default()
    };
    (job, usages)
}

/// An exported file holds the same G-code as the slice that the Bambu Studio
/// integration has already turned into a print.
fn slices_already_imported(db: &Db, source: &Path) -> bool {
    let Some(mut archive) = File::open(source).ok().and_then(|file| zip::ZipArchive::new(file).ok()) else {
        return false;
    };
    let mut plates = 0;
    for index in 0..archive.len() {
        let Ok(entry) = archive.by_index(index) else { return false };
        if !entry.name().ends_with(".gcode") {
            continue;
        }
        if !crate::bambu::gcode_hash(entry).is_ok_and(|hash| db.has_slice_print(&hash)) {
            return false;
        }
        plates += 1;
    }
    plates > 0
}

pub fn import_file(
    db: &Db,
    paths: &Paths,
    settings: &AppSettings,
    source: &Path,
    manual: bool,
) -> ImportOutcome {
    if !source.is_file() {
        return ImportOutcome {
            status: "error".to_string(),
            message: "Het bestand bestaat niet (meer).".to_string(),
            ..Default::default()
        };
    }
    let name = source.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    if !name.to_lowercase().ends_with(".3mf") {
        let message = "Alleen .3mf- en .gcode.3mf-bestanden worden ondersteund.".to_string();
        db.add_import_event("error", &name, "", &message, None);
        return ImportOutcome { status: "error".to_string(), message, ..Default::default() };
    }
    let hash = match hash_file(source) {
        Ok(hash) => hash,
        Err(message) => {
            db.add_import_event("error", &name, "", &message, None);
            return ImportOutcome { status: "error".to_string(), message, ..Default::default() };
        }
    };
    // A file that was imported before may be printed again later. A second
    // import becomes a new print row; it is not a duplicate.
    let known = db.has_file_hash(&hash) || db.has_imported_hash(&hash);

    if !manual && slices_already_imported(db, source) {
        let _ = archive_source(paths, source, true);
        let message = "Skipped: Bambu Studio already added this slice. Use Import to add it again.".to_string();
        db.add_import_event("skipped", &name, &hash, &message, None);
        return ImportOutcome { status: "skipped".to_string(), message, ..Default::default() };
    }

    let data = match read_3mf(source) {
        Ok(data) => data,
        Err(message) => {
            db.add_import_event("error", &name, &hash, &message, None);
            return ImportOutcome { status: "error".to_string(), message, ..Default::default() };
        }
    };
    let mut warnings = data.warnings.clone();
    if known {
        warnings.push(
            "Dit bestand is al eerder geïmporteerd; deze import is een nieuwe print.".to_string(),
        );
    }
    let has_slice_data = data.print_time_seconds > 0 || data.total_grams > 0.0;
    if !has_slice_data && !manual {
        let _ = archive_source(paths, source, true);
        let message = "Overgeslagen: het bestand bevat onvoldoende slicerinformatie (niet gesliced). Slicen in Bambu Studio en opnieuw aanbieden.".to_string();
        db.add_import_event("skipped", &name, &hash, &message, None);
        return ImportOutcome {
            status: "skipped".to_string(),
            message,
            warnings,
            ..Default::default()
        };
    }
    if !has_slice_data && manual {
        warnings.push(
            "Handmatig geïmporteerd zonder volledige slicerinformatie; printtijd en gewicht zijn niet beschikbaar.".to_string(),
        );
    }

    let (mut job, usages) = draft_print(db, settings, &data, &mut warnings);
    if job.name.is_empty() {
        job.name = name.clone();
    }

    let mut thumbnail_path = String::new();
    if let Some(bytes) = data.thumbnail_bytes.as_ref() {
        if let Some(saved) = save_thumbnail(paths, &hash, &data.name, bytes) {
            thumbnail_path = saved.display().to_string();
        } else {
            warnings.push("De printafbeelding kon niet worden opgeslagen.".to_string());
        }
    }

    let archived = archive_source(paths, source, !manual);
    job.file_path = archived.display().to_string();
    job.file_hash = hash.clone();
    job.thumbnail_path = thumbnail_path;
    job.source_type = if has_slice_data { "sliced".to_string() } else { "project".to_string() };
    job.warnings = warnings.clone();
    job.metadata = serde_json::json!({
        "bestandsnaam": name,
        "printer_model": data.printer_model,
        "plates": plate_metadata(&data),
        "source_files": [archived.display().to_string()],
        "source_hashes": [hash],
    });

    match db.insert_print(&job, &usages) {
        Ok(print_id) => {
            let mut message = format!("Geïmporteerd: {}", job.name);
            let mut details: Vec<String> = Vec::new();
            if data.total_grams > 0.0 {
                details.push(format::grams(data.total_grams));
            }
            if data.print_time_seconds > 0 {
                details.push(format::duration(data.print_time_seconds));
            }
            if !details.is_empty() {
                message.push_str(&format!(" - {}", details.join(", ")));
            }
            if !warnings.is_empty() {
                message.push_str(&format!(" ({} aandachtspunt(en))", warnings.len()));
            }
            db.add_import_event("imported", &name, &hash, &message, Some(print_id));
            ImportOutcome {
                status: "imported".to_string(),
                message,
                print_id: Some(print_id),
                warnings,
            }
        }
        Err(message) => {
            let duplicate = message.contains("al eerder geïmporteerd");
            db.add_import_event(
                if duplicate { "duplicate" } else { "error" },
                &name,
                &hash,
                &message,
                None,
            );
            ImportOutcome {
                status: if duplicate { "duplicate".to_string() } else { "error".to_string() },
                message,
                ..Default::default()
            }
        }
    }
}

/// Add one more plate from a 3MF file to a print that is still open.
pub fn add_plate(
    db: &Db,
    paths: &Paths,
    settings: &AppSettings,
    source: &Path,
    print_id: i64,
) -> ImportOutcome {
    let name = source.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let Some(mut job) = db.get_print(print_id) else {
        return ImportOutcome { status: "error".to_string(), message: "De gekozen print bestaat niet meer.".to_string(), ..Default::default() };
    };
    if job.invoice_id.is_some() {
        return ImportOutcome {
            status: "error".to_string(),
            message: "Deze print hoort bij een afgeronde afrekening en kan niet meer worden uitgebreid.".to_string(),
            ..Default::default()
        };
    }
    let hash = match hash_file(source) {
        Ok(hash) => hash,
        Err(message) => return ImportOutcome { status: "error".to_string(), message, ..Default::default() },
    };
    let mut known: Vec<String> = job
        .metadata
        .get("source_hashes")
        .and_then(|value| value.as_array())
        .map(|items| items.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
        .unwrap_or_default();
    known.push(job.file_hash.clone());
    if known.contains(&hash) || db.has_file_hash(&hash) || db.has_imported_hash(&hash) {
        let message = "Dit bestand is al onderdeel van een geïmporteerde print.".to_string();
        db.add_import_event("duplicate", &name, &hash, &message, Some(print_id));
        return ImportOutcome { status: "duplicate".to_string(), message, print_id: Some(print_id), ..Default::default() };
    }
    let data = match read_3mf(source) {
        Ok(data) => data,
        Err(message) => {
            db.add_import_event("error", &name, &hash, &message, Some(print_id));
            return ImportOutcome { status: "error".to_string(), message, ..Default::default() };
        }
    };
    if data.print_time_seconds <= 0 && data.total_grams <= 0.0 {
        let message = "Deze tekening bevat geen bruikbare slicerinformatie en kan niet als plaat worden toegevoegd.".to_string();
        db.add_import_event("error", &name, &hash, &message, Some(print_id));
        return ImportOutcome { status: "error".to_string(), message, ..Default::default() };
    }
    let mut warnings = data.warnings.clone();
    let extra = prepare_usages(db, &data, &mut warnings);
    let thumbnail = data
        .thumbnail_bytes
        .as_ref()
        .and_then(|bytes| save_thumbnail(paths, &hash, &data.name, bytes))
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    let archived = archive_source(paths, source, true);

    job.filaments.extend(extra);
    job.print_time_seconds += data.print_time_seconds;
    job.plate_count = job.plate_count.max(1) + data.plate_count.max(1);
    if job.thumbnail_path.is_empty() {
        job.thumbnail_path = thumbnail;
    }
    for warning in warnings.iter() {
        if !job.warnings.contains(warning) {
            job.warnings.push(warning.clone());
        }
    }
    let mut metadata = job.metadata.clone();
    if !metadata.is_object() {
        metadata = serde_json::json!({});
    }
    let mut plates = metadata
        .get("plates")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let offset = plates.len();
    for (position, plate) in data.plates.iter().enumerate() {
        plates.push(serde_json::json!({
            "index": offset + position + 1,
            "name": if plate.name.is_empty() { format!("Plaat {}", offset + position + 1) } else { plate.name.clone() },
            "print_time_seconds": plate.print_time_seconds,
            "grams": plate.grams,
            "source_file": name,
        }));
    }
    metadata["plates"] = serde_json::Value::Array(plates);
    if let Some(sources) = metadata.get_mut("source_files").and_then(|v| v.as_array_mut()) {
        sources.push(serde_json::Value::String(archived.display().to_string()));
    }
    if let Some(hashes) = metadata.get_mut("source_hashes").and_then(|v| v.as_array_mut()) {
        hashes.push(serde_json::Value::String(hash.clone()));
    }
    job.metadata = metadata;
    let mut cost_settings = settings.cost_settings();
    if job.electricity_price_cents_per_kwh > 0 {
        cost_settings.electricity_price_cents_per_kwh = job.electricity_price_cents_per_kwh;
    }
    if job.printer_power_watts > 0 {
        cost_settings.printer_power_watts = job.printer_power_watts;
    }
    if job.machine_rate_cents_per_hour > 0 {
        cost_settings.machine_rate_cents_per_hour = job.machine_rate_cents_per_hour;
    }
    calc::recalculate_job(&mut job, &cost_settings);
    match db.save_print(&job, &job.filaments) {
        Ok(()) => {
            let message = format!(
                "Plaat toegevoegd aan '{}' ({} extra).",
                job.name,
                format::grams(data.total_grams)
            );
            db.add_import_event("imported", &name, &hash, &message, Some(print_id));
            ImportOutcome { status: "imported".to_string(), message, print_id: Some(print_id), warnings }
        }
        Err(message) => ImportOutcome { status: "error".to_string(), message, ..Default::default() },
    }
}

/// A file that is still being copied changes its timestamp. Leave it for the
/// next round instead of logging a broken archive.
fn settled(path: &Path) -> bool {
    path.metadata()
        .and_then(|meta| meta.modified())
        .map(|time| time.elapsed().map(|age| age.as_secs() >= 2).unwrap_or(true))
        .unwrap_or(false)
}

pub fn incoming_files(paths: &Paths) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(paths.incoming())
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.is_file()
                        && settled(path)
                        && path
                            .file_name()
                            .map(|name| name.to_string_lossy().to_lowercase().ends_with(".3mf"))
                            .unwrap_or(false)
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}
