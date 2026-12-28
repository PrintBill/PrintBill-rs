#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod app_more;
mod bambu;
mod calc;
mod companion;
mod db;
mod db_more;
mod format;
mod i18n;
mod import;
mod models;
mod pages;
mod paths;
mod pdf;
mod reports_pdf;
mod settings;
mod theme;
mod three_mf;
mod updater;

use std::sync::Arc;

use eframe::egui;

/// Segoe UI is part of Windows. DejaVu is the fallback for missing characters
/// and for the unlikely case that the Windows font cannot be read.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    let mut add = |name: &str, file: &str, fallback: &'static [u8]| {
        let mut names = Vec::new();
        if let Ok(bytes) = std::fs::read(std::path::Path::new(&windows).join("Fonts").join(file)) {
            let system = format!("{name}-system");
            // Segoe UI is drawn smaller than DejaVu at the same size.
            let tweak = egui::FontTweak { scale: 1.1, ..Default::default() };
            fonts.font_data.insert(system.clone(), egui::FontData::from_owned(bytes).tweak(tweak));
            names.push(system);
        }
        fonts.font_data.insert(name.to_owned(), egui::FontData::from_static(fallback));
        names.push(name.to_owned());
        names
    };
    let regular = add("printbill", "segoeui.ttf", include_bytes!("../assets/fonts/DejaVuSans.ttf"));
    let bold = add("printbill-bold", "seguisb.ttf", include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf"));
    fonts.families.entry(egui::FontFamily::Proportional).or_default().splice(0..0, regular);
    fonts.families.insert(egui::FontFamily::Name(Arc::from("bold")), bold);
    ctx.set_fonts(fonts);
}

fn window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/icon.png");
    let decoded = image::load_from_memory(bytes).ok()?;
    let image = if decoded.width() > 256 || decoded.height() > 256 {
        decoded.thumbnail(256, 256).to_rgba8()
    } else {
        decoded.to_rgba8()
    };
    Some(egui::IconData {
        rgba: image.as_raw().clone(),
        width: image.width(),
        height: image.height(),
    })
}

#[cfg(windows)]
fn claim_single_instance() -> bool {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };

    let mutex: Vec<u16> = "PrintBill.SingleInstance\0".encode_utf16().collect();
    let title: Vec<u16> = "PrintBill\0".encode_utf16().collect();
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 1, mutex.as_ptr());
        if handle.is_null() {
            return true;
        }
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return true;
        }
        let window = FindWindowW(std::ptr::null(), title.as_ptr());
        if !window.is_null() {
            ShowWindow(window, SW_RESTORE);
            SetForegroundWindow(window);
        }
        false
    }
}

#[cfg(not(windows))]
fn claim_single_instance() -> bool {
    true
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--companion") => return companion::run(),
        // Used by the installer: start the companion again after an update.
        Some("--companion-sync") => {
            let paths = paths::Paths::new();
            let mut settings = settings::AppSettings::defaults(&paths);
            if paths.db_file().is_file() {
                if let Ok(db) = db::Db::open(&paths.db_file()) {
                    settings.load(&db);
                }
            }
            if let Err(error) = companion::sync(&settings, &paths) {
                paths.log_line(&format!("companion could not be started: {error}"));
            }
            return;
        }
        _ => {}
    }
    if let Some(position) = args.iter().position(|arg| arg == "--inspect") {
        if let Some(path) = args.get(position + 1) {
            match three_mf::read_3mf(std::path::Path::new(path)) {
                Ok(data) => {
                    println!("name: {}", data.name);
                    println!("plates: {} ({:?})", data.plate_count, data.plates.iter().map(|p| (p.index, p.print_time_seconds, p.grams)).collect::<Vec<_>>());
                    println!("time: {} s", data.print_time_seconds);
                    println!("grams: {}", data.total_grams);
                    println!("filaments: {}", data.filaments.len());
                    for filament in data.filaments.iter() {
                        println!("  {} {} {} {} g {} m", filament.filament_type, filament.brand, filament.color_hex, filament.grams, filament.meters);
                    }
                    println!("thumbnail: {}", data.thumbnail_bytes.is_some());
                    println!("warnings: {:?}", data.warnings);
                }
                Err(error) => println!("error: {error}"),
            }
        }
        return;
    }
    if args.iter().any(|arg| arg == "--invoice-test") {
        let paths = paths::Paths::with_migration();
        if let Err(error) = paths.ensure() {
            eprintln!("{error}");
            return;
        }
        let db = match db::Db::open(&paths.db_file()) {
            Ok(db) => db,
            Err(error) => {
                eprintln!("{error}");
                return;
            }
        };
        let _ = db.rebase_paths(paths::LEGACY_DIR, &paths.base.display().to_string());
        let mut settings = settings::AppSettings::defaults(&paths);
        settings.load(&db);
        let jobs: Vec<models::PrintJob> = db
            .list_prints(&db::PrintFilters { status: "open".to_string(), ..Default::default() })
            .into_iter()
            .filter_map(|job| job.id.and_then(|id| db.get_print(id)))
            .collect();
        if jobs.is_empty() {
            println!("geen open prints");
            return;
        }
        let items: Vec<models::InvoiceItem> = jobs
            .iter()
            .enumerate()
            .map(|(index, job)| calc::invoice_item_from_print(job, index as i64 + 1, false, false, false))
            .collect();
        let totals = calc::combine(&jobs, false, false, false);
        let number = db.allocate_document_number(&settings.document_prefix).unwrap_or_else(|_| "PB-TEST-001".to_string());
        let mut invoice = models::Invoice {
            document_number: number,
            invoice_type: "combined".to_string(),
            pdf_layout: "multi_page".to_string(),
            created_at: format::now_iso(),
            user_name: "Alex Morgan".to_string(),
            school: "Demo School".to_string(),
            class_name: "Class 2B".to_string(),
            print_count: totals.count,
            total_grams: totals.grams,
            total_time_seconds: totals.time_seconds,
            material_cost_cents: totals.material_cents,
            total_cents: totals.total_cents,
            notes: settings.invoice_note.clone(),
            status: "definitief".to_string(),
            ..Default::default()
        };
        invoice.language = settings.pdf_language.clone();
        invoice.currency_code = settings.currency_code.clone();
        format::set_context(settings.pdf_lang(), settings.currency());
        match pdf::generate(&invoice, &items, &paths.invoices(), settings.pdf_lang(), &settings.pdf_profile()) {
            Ok(path) => {
                invoice.pdf_path = path.display().to_string();
                let ids: Vec<i64> = jobs.iter().filter_map(|job| job.id).collect();
                match db.create_invoice(&invoice, &items, &ids) {
                    Ok(id) => println!("PDF: {} (invoice {id}, {} items, {} cents)", path.display(), items.len(), invoice.total_cents),
                    Err(error) => println!("PDF gemaakt maar opslaan mislukt: {error}"),
                }
            }
            Err(error) => println!("PDF fout: {error}"),
        }
        return;
    }
    if args.iter().any(|arg| arg == "--init-db") {
        let paths = paths::Paths::with_migration();
        if let Err(error) = paths.ensure() {
            eprintln!("Map aanmaken mislukt: {error}");
            std::process::exit(1);
        }
        match db::Db::open(&paths.db_file()) {
            Ok(db) => {
                let _ = db.rebase_paths(paths::LEGACY_DIR, &paths.base.display().to_string());
                println!("PrintBill-database is klaar in {}.", paths.base.display());
            }
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
        return;
    }
    if std::env::var_os("PRINTBILL_MULTI_INSTANCE").is_none() && !claim_single_instance() {
        return;
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1380.0, 900.0])
            .with_min_inner_size([760.0, 560.0])
            .with_icon(window_icon().unwrap_or_default())
            .with_title("PrintBill"),
        centered: true,
        ..Default::default()
    };
    let result = eframe::run_native(
        "PrintBill",
        options,
        Box::new(|cc| {
            install_fonts(&cc.egui_ctx);
            Ok(Box::new(app::App::new(cc)))
        }),
    );
    if let Err(error) = result {
        eprintln!("PrintBill kon niet starten: {error}");
    }
}
