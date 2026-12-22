//! Application state and the main window shell.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui;
use egui::{Color32, RichText, Vec2};

use crate::calc;
use crate::db::{Db, PrintFilters};
use crate::format;
use crate::i18n::Lang;
use crate::import::{self, ImportOutcome};
use crate::models::*;
use crate::paths::Paths;
use crate::pdf;
use crate::settings::AppSettings;
use crate::theme::{self, Palette};
use crate::updater::UpdaterState;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Dashboard,
    Prints,
    Import,
    Projects,
    Filaments,
    Invoices,
    Settings,
}

impl Page {
    pub fn title(self, lang: Lang) -> &'static str {
        match self {
            Page::Dashboard => lang.pick("Overzicht", "Overview"),
            Page::Prints => lang.pick("Printgeschiedenis", "Print history"),
            Page::Import => lang.pick("Importeren", "Import"),
            Page::Projects => lang.pick("Projecten", "Projects"),
            Page::Filaments => lang.pick("Filamenten", "Filaments"),
            Page::Invoices => lang.pick("Afrekeningen", "Statements"),
            Page::Settings => lang.pick("Instellingen", "Settings"),
        }
    }

    pub fn from_code(code: &str) -> Page {
        match code.trim().to_lowercase().as_str() {
            "prints" => Page::Prints,
            "import" => Page::Import,
            "projects" => Page::Projects,
            "filaments" => Page::Filaments,
            "invoices" => Page::Invoices,
            "settings" => Page::Settings,
            _ => Page::Dashboard,
        }
    }

    pub fn subtitle(self, lang: Lang) -> &'static str {
        match self {
            Page::Dashboard => lang.pick("Alles wat nu aandacht nodig heeft", "Everything that needs attention now"),
            Page::Prints => lang.pick("Alle geïmporteerde 3D-prints en hun kosten", "All imported 3D prints and their costs"),
            Page::Import => lang.pick("Nieuwe 3MF-bestanden toevoegen", "Add new 3MF files"),
            Page::Projects => lang.pick("Prints groeperen per project of opdracht", "Group prints per project"),
            Page::Filaments => lang.pick("Voorraad, kleuren en prijzen per kilogram", "Stock, colours and price per kilogram"),
            Page::Invoices => lang.pick("Afgerekende kosten en PDF-documenten", "Settled costs and PDF documents"),
            Page::Settings => lang.pick("Tarieven, mappen en weergave", "Rates, folders and appearance"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub at: Instant,
}

pub struct PrintEditor {
    pub job: PrintJob,
    pub error: Option<String>,
}

pub struct FilamentEditor {
    pub profile: FilamentProfile,
    pub is_new: bool,
    pub price_euro: f64,
    pub error: Option<String>,
}

pub struct ProjectEditor {
    pub project: Project,
    pub is_new: bool,
    pub error: Option<String>,
}

pub struct FilamentPromptRow {
    pub profile: FilamentProfile,
    pub price_per_kg_euro: f64,
    pub roll_weight_g: f64,
}

pub struct FilamentPrompt {
    pub rows: Vec<FilamentPromptRow>,
    pub error: Option<String>,
}

pub struct PendingInvoice {
    pub invoice: Invoice,
    pub items: Vec<InvoiceItem>,
    pub print_ids: Vec<i64>,
    pub pdf_path: PathBuf,
}

pub struct Wizard {
    pub candidates: Vec<PrintJob>,
    pub checked: BTreeSet<i64>,
    pub include_electricity: bool,
    pub include_machine: bool,
    pub include_extra: bool,
    pub user_name: String,
    pub school: String,
    pub class_name: String,
    pub customer_type: String,
    pub customer_company_name: String,
    pub customer_first_name: String,
    pub customer_last_name: String,
    pub customer_address: String,
    pub customer_postal_code: String,
    pub customer_city: String,
    pub customer_country: String,
    pub project_id: Option<i64>,
    pub notes: String,
    pub layout: String,
    pub step: u8,
    pub pending: Option<PendingInvoice>,
    pub error: Option<String>,
}

#[derive(Clone, Copy)]
pub enum ConfirmAction {
    DeletePrint(i64),
    DeleteFilament(i64),
    DeleteProject(i64),
    DeleteInvoice(i64),
    ResetDatabase,
}

pub struct Thumbs {
    cache: HashMap<String, Option<egui::TextureHandle>>,
}

impl Thumbs {
    pub fn new() -> Self {
        Self { cache: HashMap::new() }
    }

    pub fn get(&mut self, ctx: &egui::Context, path: &str) -> Option<egui::TextureHandle> {
        if path.trim().is_empty() {
            return None;
        }
        if let Some(cached) = self.cache.get(path) {
            return cached.clone();
        }
        let decoded = std::fs::read(path)
            .ok()
            .and_then(|bytes| image::load_from_memory(&bytes).ok())
            .map(|image| {
                let image = if image.width() > 128 || image.height() > 128 {
                    image.thumbnail(128, 128)
                } else {
                    image
                };
                let rgba = image.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw())
            });
        let handle = decoded.map(|image| {
            ctx.load_texture(
                format!("thumb-{path}"),
                image,
                egui::TextureOptions::LINEAR,
            )
        });
        self.cache.insert(path.to_string(), handle.clone());
        handle
    }
}

pub struct App {
    pub db: Db,
    pub paths: Paths,
    pub settings: AppSettings,
    pub settings_draft: AppSettings,
    pub lang: Lang,
    pub pal: Palette,
    pub style_dirty: bool,
    pub page: Page,
    pub prints: Vec<PrintJob>,
    pub recent_prints: Vec<PrintJob>,
    pub open_count: i64,
    pub filaments: Vec<FilamentProfile>,
    pub projects: Vec<Project>,
    pub invoices: Vec<Invoice>,
    pub events: Vec<ImportEvent>,
    pub stats: DashboardStats,
    pub months: Vec<(String, i64)>,
    pub selected: BTreeSet<i64>,
    pub print_focus: Option<i64>,
    pub print_search: String,
    pub print_status: String,
    pub print_project: i64,
    pub filament_search: String,
    pub invoice_search: String,
    pub project_search: String,
    pub editor: Option<PrintEditor>,
    pub filament_editor: Option<FilamentEditor>,
    pub filament_prompt: Option<FilamentPrompt>,
    pub project_editor: Option<ProjectEditor>,
    pub invoice_edit: Option<Invoice>,
    pub invoice_open: Option<Invoice>,
    pub wizard: Option<Wizard>,
    pub confirm: Option<ConfirmAction>,
    pub toasts: Vec<Toast>,
    pub thumbs: Thumbs,
    pub logo_texture: Option<egui::TextureHandle>,
    pub integrity: Option<(bool, String)>,
    pub settings_message: Option<String>,
    pub last_watch: Instant,
    pub last_backup: Instant,
    pub last_backup_check: Instant,
    pub busy_message: Option<String>,
    pub first_run: bool,
    pub updater: UpdaterState,
    pub settings_category: usize,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let paths = Paths::with_migration();
        let _ = paths.ensure();
        let db = Db::open(&paths.db_file()).unwrap_or_else(|error| {
            panic!("PrintBill kan de database niet openen: {error}");
        });
        let _ = db.rebase_paths(crate::paths::LEGACY_DIR, &paths.base.display().to_string());
        let first_run = !db.all_settings().contains_key("setting.first_run_done");
        let mut settings = AppSettings::defaults(&paths);
        settings.load(&db);
        let lang = Lang::from_code(&settings.ui_language);
        let pal = Palette::new(&settings.ui_accent, settings.dark_mode());
        theme::apply_style(&cc.egui_ctx, &pal);

        let mut app = Self {
            db,
            paths,
            settings_draft: settings.clone(),
            settings,
            lang,
            pal,
            style_dirty: false,
            page: std::env::var("PRINTBILL_START_PAGE")
                .ok()
                .map(|code| Page::from_code(&code))
                .unwrap_or(Page::Dashboard),
            prints: Vec::new(),
            recent_prints: Vec::new(),
            open_count: 0,
            filaments: Vec::new(),
            projects: Vec::new(),
            invoices: Vec::new(),
            events: Vec::new(),
            stats: DashboardStats::default(),
            months: Vec::new(),
            selected: BTreeSet::new(),
            print_focus: None,
            print_search: String::new(),
            print_status: String::new(),
            print_project: 0,
            filament_search: String::new(),
            invoice_search: String::new(),
            project_search: String::new(),
            editor: None,
            filament_editor: None,
            filament_prompt: None,
            project_editor: None,
            invoice_edit: None,
            invoice_open: None,
            wizard: None,
            confirm: None,
            toasts: Vec::new(),
            thumbs: Thumbs::new(),
            logo_texture: None,
            integrity: None,
            settings_message: None,
            last_watch: Instant::now(),
            last_backup: Instant::now(),
            last_backup_check: Instant::now(),
            busy_message: None,
            first_run,
            updater: UpdaterState::new(),
            settings_category: 0,
        };
        app.reload();
        if app.page == Page::Invoices {
            app.invoice_open = app
                .invoices
                .first()
                .and_then(|invoice| invoice.id)
                .and_then(|id| app.db.get_invoice(id));
        }
        if let Ok(value) = std::env::var("PRINTBILL_OPEN_PRINT") {
            if let Ok(id) = value.parse::<i64>() {
                app.open_print_editor(id);
            }
        }
        if std::env::var("PRINTBILL_START_WIZARD").is_ok() {
            app.start_wizard();
        }
        app.start_update_check(false);
        app
    }

    pub fn t(&self, nl: &'static str, en: &'static str) -> &'static str {
        self.lang.pick(nl, en)
    }

    pub fn print_word(&self, count: i64) -> &'static str {
        if count == 1 {
            self.t("print", "print")
        } else {
            self.t("prints", "prints")
        }
    }

    pub fn duration_text(&self, seconds: i64) -> String {
        match self.lang {
            Lang::Nl => format::duration(seconds),
            Lang::En => format::duration_en(seconds),
        }
    }

    pub fn status_label(&self, status: &str) -> &'static str {
        match self.lang {
            Lang::Nl => status_label(status),
            Lang::En => status_label_en(status),
        }
    }

    pub fn toast(&mut self, text: impl Into<String>, kind: ToastKind) {
        self.toasts.push(Toast { text: text.into(), kind, at: Instant::now() });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn reload(&mut self) {
        self.reload_prints();
        self.filaments = self.db.list_filaments(&self.filament_search);
        self.projects = self.db.list_projects(&self.project_search);
        self.invoices = self.db.list_invoices(&self.invoice_search);
        self.events = self.db.import_events(80);
        self.stats = self.db.dashboard_stats();
        self.open_count = self.db.open_print_count();
        self.recent_prints = self.db.list_prints(&PrintFilters { limit: Some(5), ..Default::default() });
        self.months = self.db.costs_by_month(6);
        if let Some(open) = self.invoice_open.as_ref().and_then(|inv| inv.id) {
            self.invoice_open = self.db.get_invoice(open);
        }
    }

    /// Refresh only the print list and the figures that depend on it.
    /// Keeps small actions fast: no reload of projects, invoices or events.
    pub fn refresh_prints(&mut self) {
        self.reload_prints();
        self.stats = self.db.dashboard_stats();
        self.open_count = self.db.open_print_count();
        self.recent_prints = self.db.list_prints(&PrintFilters { limit: Some(5), ..Default::default() });
        self.months = self.db.costs_by_month(6);
    }

    pub fn reload_prints(&mut self) {
        let project = match self.print_project {
            0 => None,
            -1 => Some(-1),
            value => Some(value),
        };
        let filters = PrintFilters {
            search: self.print_search.clone(),
            status: self.print_status.clone(),
            project_id: project,
            ..Default::default()
        };
        self.prints = self.db.list_prints(&filters);
        let present: BTreeSet<i64> = self
            .prints
            .iter()
            .filter(|job| job.invoice_id.is_none())
            .filter_map(|job| job.id)
            .collect();
        self.selected.retain(|id| present.contains(id));
        if let Some(focused) = self.print_focus {
            if !self.prints.iter().any(|job| job.id == Some(focused)) {
                self.print_focus = None;
            }
        }
    }

    pub fn open_print_ids(&self) -> Vec<i64> {
        self.prints
            .iter()
            .filter(|job| job.invoice_id.is_none() && job.status != "paid")
            .filter_map(|job| job.id)
            .collect()
    }

    pub fn selected_prints(&self) -> Vec<PrintJob> {
        let mut out: Vec<PrintJob> = self
            .prints
            .iter()
            .filter(|job| job.id.map(|id| self.selected.contains(&id)).unwrap_or(false))
            .cloned()
            .collect();
        out.sort_by(|a, b| a.imported_at.cmp(&b.imported_at));
        out
    }

    pub fn apply_theme(&self, ctx: &egui::Context) {
        theme::apply_style(ctx, &self.pal);
    }

    pub fn save_settings(&mut self) {
        let mut draft = self.settings_draft.clone();
        draft.document_prefix = format::normalize_prefix(&draft.document_prefix);
        draft.printer_power_watts = draft.printer_power_watts.max(0);
        draft.electricity_price_cents_per_kwh = draft.electricity_price_cents_per_kwh.max(0);
        draft.machine_rate_cents_per_hour = draft.machine_rate_cents_per_hour.max(0);
        draft.backup_interval_hours = draft.backup_interval_hours.max(1);
        draft.backup_retention = draft.backup_retention.max(1);
        if draft.import_folder.trim().is_empty() {
            draft.import_folder = self.paths.incoming().display().to_string();
        }
        if draft.export_folder.trim().is_empty() {
            draft.export_folder = self.paths.invoices().display().to_string();
        }
        if draft.backup_folder.trim().is_empty() {
            draft.backup_folder = self.paths.backups().display().to_string();
        }
        match draft.save(&self.db) {
            Ok(()) => {
                self.settings = draft.clone();
                self.settings_draft = draft;
                self.lang = Lang::from_code(&self.settings.ui_language);
                self.pal = Palette::new(&self.settings.ui_accent, self.settings.dark_mode());
                self.style_dirty = true;
                let count = self.recalculate_open_prints();
                self.settings_message = Some(match self.lang {
                    Lang::Nl => format!("Instellingen opgeslagen. {count} open prints herberekend."),
                    Lang::En => format!("Settings saved. {count} open prints recalculated."),
                });
                self.toast(
                    self.lang.pick("Instellingen opgeslagen", "Settings saved"),
                    ToastKind::Success,
                );
                self.reload();
            }
            Err(error) => {
                self.settings_message = Some(error.clone());
                self.toast(error, ToastKind::Error);
            }
        }
    }

    pub fn recalculate_open_prints(&mut self) -> usize {
        let ids = self.db.open_print_ids();
        let mut changed = 0;
        for id in ids {
            if let Some(mut job) = self.db.get_print(id) {
                calc::recalculate_job(&mut job, &self.settings.cost_settings());
                if self.db.save_print(&job, &job.filaments).is_ok() {
                    changed += 1;
                }
            }
        }
        changed
    }

    fn apply_profile_price(&mut self, profile: &FilamentProfile) -> usize {
        let Some(profile_id) = profile.id else { return 0 };
        let price = if profile.price_set { profile.price_per_kg_cents() } else { 0 };
        let mut changed = 0;
        for id in self.db.open_print_ids_for_profile(profile_id) {
            if let Some(mut job) = self.db.get_print(id) {
                let mut touched = false;
                for filament in job.filaments.iter_mut() {
                    if filament.profile_id == Some(profile_id) {
                        filament.price_per_kg_cents = price;
                        filament.price_set = profile.price_set && price > 0;
                        filament.profile_name = profile.display_name();
                        touched = true;
                    }
                }
                if !touched {
                    continue;
                }
                calc::recalculate_job(&mut job, &self.settings.cost_settings());
                if self.db.save_print(&job, &job.filaments).is_ok() {
                    changed += 1;
                }
            }
        }
        changed
    }

    // -- editors -----------------------------------------------------
    pub fn open_print_editor(&mut self, id: i64) {
        if let Some(job) = self.db.get_print(id) {
            self.editor = Some(PrintEditor { job, error: None });
        }
    }

    pub fn save_print_editor(&mut self) {
        let Some(mut editor) = self.editor.take() else { return };
        calc::recalculate_job(&mut editor.job, &self.settings.cost_settings());
        match self.db.save_print(&editor.job, &editor.job.filaments) {
            Ok(()) => {
                let name = editor.job.name.clone();
                self.toast(
                    format!("{}: {name}", self.t("Print opgeslagen", "Print saved")),
                    ToastKind::Success,
                );
                self.reload();
            }
            Err(error) => {
                editor.error = Some(error);
                self.editor = Some(editor);
            }
        }
    }

    pub fn open_filament_editor(&mut self, id: Option<i64>) {
        let profile = match id {
            Some(id) => self.db.get_filament(id).unwrap_or_default(),
            None => FilamentProfile {
                material: "PLA".to_string(),
                color_hex: "#3B82F6".to_string(),
                roll_weight_g: 1000.0,
                ..Default::default()
            },
        };
        self.filament_editor = Some(FilamentEditor {
            price_euro: profile.purchase_price_cents as f64 / 100.0,
            profile,
            is_new: id.is_none(),
            error: None,
        });
    }

    pub fn save_filament_editor(&mut self) {
        let Some(mut editor) = self.filament_editor.take() else { return };
        if editor.profile.brand.trim().is_empty() && editor.profile.name.trim().is_empty() {
            editor.error = Some(self.t("Vul een naam of merk in.", "Enter a name or brand.").to_string());
            self.filament_editor = Some(editor);
            return;
        }
        editor.profile.purchase_price_cents = (editor.price_euro * 100.0).round() as i64;
        editor.profile.price_set = editor.profile.purchase_price_cents > 0;
        if editor.profile.roll_weight_g <= 0.0 {
            editor.profile.roll_weight_g = 1000.0;
        }
        let result = if editor.is_new {
            self.db.add_filament(&editor.profile).map(|id| {
                editor.profile.id = Some(id);
            })
        } else {
            self.db.update_filament(&editor.profile)
        };
        match result {
            Ok(()) => {
                let profile_id = editor.profile.id;
                let profile = profile_id.and_then(|id| self.db.get_filament(id)).unwrap_or(editor.profile);
                let changed = self.apply_profile_price(&profile);
                self.toast(
                    format!(
                        "{} {}{}",
                        self.t("Filament opgeslagen.", "Filament saved."),
                        profile.display_name(),
                        if changed > 0 {
                            format!(" - {changed} {} bijgewerkt", self.t("prints", "prints"))
                        } else {
                            String::new()
                        }
                    ),
                    ToastKind::Success,
                );
                self.filaments = self.db.list_filaments(&self.filament_search);
                self.reload();
            }
            Err(error) => {
                editor.error = Some(error);
                self.filament_editor = Some(editor);
            }
        }
    }

    pub fn open_project_editor(&mut self, id: Option<i64>) {
        let project = match id {
            Some(id) => self.db.get_project(id).unwrap_or_default(),
            None => Project {
                project_date: format::today_iso(),
                school: self.settings.school.clone(),
                class_name: self.settings.class_name.clone(),
                ..Default::default()
            },
        };
        self.project_editor = Some(ProjectEditor { project, is_new: id.is_none(), error: None });
    }

    pub fn save_project_editor(&mut self) {
        let Some(mut editor) = self.project_editor.take() else { return };
        if editor.project.name.trim().is_empty() {
            editor.error = Some(self.t("Geef het project een naam.", "Give the project a name.").to_string());
            self.project_editor = Some(editor);
            return;
        }
        let result = if editor.is_new {
            self.db.add_project(&editor.project).map(|_| ())
        } else {
            self.db.update_project(&editor.project)
        };
        match result {
            Ok(()) => {
                self.toast(self.t("Project opgeslagen", "Project saved"), ToastKind::Success);
                self.reload();
            }
            Err(error) => {
                editor.error = Some(error);
                self.project_editor = Some(editor);
            }
        }
    }

    // -- import ------------------------------------------------------
    pub fn import_paths(&mut self, paths: Vec<PathBuf>, manual: bool) -> Vec<ImportOutcome> {
        let mut outcomes = Vec::new();
        for path in paths {
            let outcome = import::import_file(&self.db, &self.paths, &self.settings, &path, manual);
            outcomes.push(outcome);
        }
        self.reload();
        outcomes
    }

    pub fn report_imports(&mut self, outcomes: &[ImportOutcome]) {
        if outcomes.is_empty() {
            return;
        }
        let ok = outcomes.iter().filter(|o| o.ok()).count();
        let failed = outcomes.iter().filter(|o| o.status == "error").count();
        let duplicate = outcomes.iter().filter(|o| o.status == "duplicate").count();
        let skipped = outcomes.iter().filter(|o| o.status == "skipped").count();
        let mut parts: Vec<String> = Vec::new();
        if ok > 0 {
            parts.push(format!("{ok} {}", self.t("geïmporteerd", "imported")));
        }
        if duplicate > 0 {
            parts.push(format!("{duplicate} {}", self.t("dubbel", "duplicate")));
        }
        if skipped > 0 {
            parts.push(format!("{skipped} {}", self.t("overgeslagen", "skipped")));
        }
        if failed > 0 {
            parts.push(format!("{failed} {}", self.t("mislukt", "failed")));
        }
        let kind = if failed > 0 {
            ToastKind::Error
        } else if ok > 0 {
            ToastKind::Success
        } else {
            ToastKind::Warning
        };
        self.toast(parts.join(", "), kind);
        if let Some(first_error) = outcomes.iter().find(|o| o.status == "error") {
            self.toast(first_error.message.clone(), ToastKind::Error);
        }
        self.prompt_missing_prices(outcomes);
    }

    /// After an import, ask for the price of every filament that has none yet.
    pub fn prompt_missing_prices(&mut self, outcomes: &[ImportOutcome]) {
        let mut profiles: Vec<FilamentProfile> = Vec::new();
        for outcome in outcomes.iter().filter(|o| o.ok()) {
            let Some(print_id) = outcome.print_id else { continue };
            let Some(job) = self.db.get_print(print_id) else { continue };
            for filament in job.filaments.iter() {
                let Some(profile_id) = filament.profile_id else { continue };
                if profiles.iter().any(|p| p.id == Some(profile_id)) {
                    continue;
                }
                if let Some(profile) = self.db.get_filament(profile_id) {
                    if !(profile.price_set && profile.price_per_kg_cents() > 0) {
                        profiles.push(profile);
                    }
                }
            }
        }
        if profiles.is_empty() {
            return;
        }
        if let Some(prompt) = self.filament_prompt.as_mut() {
            for profile in profiles {
                if !prompt.rows.iter().any(|row| row.profile.id == profile.id) {
                    let weight = if profile.roll_weight_g > 0.0 { profile.roll_weight_g } else { 1000.0 };
                    prompt.rows.push(FilamentPromptRow {
                        profile,
                        price_per_kg_euro: 0.0,
                        roll_weight_g: weight,
                    });
                }
            }
            return;
        }
        let rows = profiles
            .into_iter()
            .map(|profile| {
                let weight = if profile.roll_weight_g > 0.0 { profile.roll_weight_g } else { 1000.0 };
                FilamentPromptRow {
                    profile,
                    price_per_kg_euro: 0.0,
                    roll_weight_g: weight,
                }
            })
            .collect();
        self.filament_prompt = Some(FilamentPrompt { rows, error: None });
    }

    pub fn save_filament_prompt(&mut self) {
        let Some(mut prompt) = self.filament_prompt.take() else { return };
        let mut saved: Vec<FilamentProfile> = Vec::new();
        for row in prompt.rows.iter_mut() {
            if row.price_per_kg_euro <= 0.0 {
                continue;
            }
            let mut profile = row.profile.clone();
            profile.roll_weight_g = row.roll_weight_g.max(1.0);
            profile.purchase_price_cents =
                (row.price_per_kg_euro * profile.roll_weight_g / 10.0).round() as i64;
            profile.price_set = profile.purchase_price_cents > 0;
            if profile.price_set {
                match self.db.update_filament(&profile) {
                    Ok(()) => saved.push(profile),
                    Err(error) => prompt.error = Some(error),
                }
            }
        }
        if saved.is_empty() {
            if prompt.error.is_none() {
                prompt.error = Some(
                    self.t("Vul minstens één prijs in.", "Enter at least one price.")
                        .to_string(),
                );
            }
            self.filament_prompt = Some(prompt);
            return;
        }
        let mut updated = 0;
        for profile in saved.iter() {
            updated += self.apply_profile_price(profile);
        }
        self.toast(
            format!(
                "{} {}",
                self.t("Filamentprijzen opgeslagen.", "Filament prices saved."),
                if updated > 0 {
                    format!("{} {}", updated, self.t("prints bijgewerkt", "prints updated"))
                } else {
                    String::new()
                }
            )
            .trim()
            .to_string(),
            ToastKind::Success,
        );
        self.filament_prompt = None;
        self.reload();
    }

    pub fn choose_and_import(&mut self) {
        let files = rfd::FileDialog::new()
            .add_filter(
                self.t("Geslicede 3MF-bestanden", "Sliced 3MF files"),
                &["3mf"],
            )
            .set_title(self.t(
                "Kies geslicede 3MF-bestanden",
                "Choose sliced 3MF files",
            ))
            .pick_files();
        if let Some(files) = files {
            let outcomes = self.import_paths(files, true);
            self.report_imports(&outcomes);
        }
    }

    pub fn add_plate_to_print(&mut self, print_id: i64) {
        let Some(file) = rfd::FileDialog::new()
            .add_filter(self.t("3MF-bestanden", "3MF files"), &["3mf"])
            .set_title(self.t("Kies een extra plaat", "Choose an extra plate"))
            .pick_file()
        else {
            return;
        };
        let outcome = import::add_plate(&self.db, &self.paths, &self.settings, &file, print_id);
        let ok = outcome.ok();
        self.toast(outcome.message.clone(), if ok { ToastKind::Success } else { ToastKind::Error });
        self.reload();
        self.prompt_missing_prices(std::slice::from_ref(&outcome));
        if let Some(editor) = self.editor.as_mut() {
            if let Some(job) = self.db.get_print(print_id) {
                editor.job = job;
            }
        }
    }

    // -- invoices ----------------------------------------------------
    pub fn start_wizard(&mut self) {
        let filters = PrintFilters { status: "open".to_string(), ..Default::default() };
        let mut candidates = self.db.list_prints(&filters);
        // list_prints skips the filament rows; the statement needs them for the
        // filament table and the price check, so load the full print records.
        for job in candidates.iter_mut() {
            if let Some(id) = job.id {
                if let Some(full) = self.db.get_print(id) {
                    *job = full;
                }
            }
        }
        if candidates.is_empty() {
            self.toast(
                self.t("Er zijn geen open prints om af te rekenen.", "There are no open prints to settle."),
                ToastKind::Warning,
            );
            return;
        }
        let mut checked: BTreeSet<i64> = BTreeSet::new();
        for job in candidates.iter() {
            if let Some(id) = job.id {
                if self.selected.contains(&id) || job.status == "selected" {
                    checked.insert(id);
                }
            }
        }
        if checked.is_empty() {
            for job in candidates.iter() {
                if let Some(id) = job.id {
                    if job.status == "selected" {
                        checked.insert(id);
                    }
                }
            }
        }
        self.wizard = Some(Wizard {
            candidates,
            checked,
            include_electricity: self.settings.include_electricity,
            include_machine: self.settings.include_machine,
            include_extra: self.settings.include_extra,
            user_name: self.settings.user_name.clone(),
            school: self.settings.school.clone(),
            class_name: self.settings.class_name.clone(),
            customer_type: self.settings.customer_type.clone(),
            customer_company_name: self.settings.customer_company_name.clone(),
            customer_first_name: self.settings.customer_first_name.clone(),
            customer_last_name: self.settings.customer_last_name.clone(),
            customer_address: self.settings.customer_address.clone(),
            customer_postal_code: self.settings.customer_postal_code.clone(),
            customer_city: self.settings.customer_city.clone(),
            customer_country: self.settings.customer_country.clone(),
            project_id: None,
            notes: self.settings.invoice_note.clone(),
            layout: "multi_page".to_string(),
            step: 0,
            pending: None,
            error: None,
        });
    }

    pub fn wizard_chosen_prints(&self) -> Vec<PrintJob> {
        let Some(wizard) = self.wizard.as_ref() else { return Vec::new() };
        let mut out: Vec<PrintJob> = wizard
            .candidates
            .iter()
            .filter(|job| job.id.map(|id| wizard.checked.contains(&id)).unwrap_or(false))
            .cloned()
            .collect();
        out.sort_by(|a, b| a.imported_at.cmp(&b.imported_at));
        out
    }

    pub fn wizard_generate(&mut self) {
        let empty_message = self.t("Kies minstens één print.", "Choose at least one print.").to_string();
        let missing_prefix = self
            .t(
                "De afrekening kan nog niet worden gemaakt. Stel eerst de filamentprijs in voor:",
                "The statement cannot be made yet. Set the filament price first for:",
            )
            .to_string();
        let Some(wizard) = self.wizard.as_mut() else { return };
        if wizard.checked.is_empty() {
            wizard.error = Some(empty_message);
            return;
        }
        let prints: Vec<PrintJob> = wizard
            .candidates
            .iter()
            .filter(|job| job.id.map(|id| wizard.checked.contains(&id)).unwrap_or(false))
            .cloned()
            .collect();
        let missing: Vec<String> = prints
            .iter()
            .filter(|job| !job.missing_price_filaments().is_empty())
            .map(|job| job.name.clone())
            .collect();
        if !missing.is_empty() {
            wizard.error = Some(format!("{missing_prefix} {}", missing.join(", ")));
            return;
        }
        let items: Vec<InvoiceItem> = prints
            .iter()
            .enumerate()
            .map(|(index, job)| {
                calc::invoice_item_from_print(
                    job,
                    index as i64 + 1,
                    wizard.include_electricity,
                    wizard.include_machine,
                    wizard.include_extra,
                )
            })
            .collect();
        let totals = calc::combine(
            &prints,
            wizard.include_electricity,
            wizard.include_machine,
            wizard.include_extra,
        );
        let number = match self.db.allocate_document_number(&self.settings.document_prefix) {
            Ok(number) => number,
            Err(error) => {
                wizard.error = Some(error);
                return;
            }
        };
        let project = wizard.project_id.and_then(|id| self.db.get_project(id));
        let invoice = Invoice {
            document_number: number,
            invoice_type: if items.len() == 1 { "single".to_string() } else { "combined".to_string() },
            pdf_layout: wizard.layout.clone(),
            created_at: format::now_iso(),
            user_name: wizard.user_name.clone(),
            school: wizard.school.clone(),
            class_name: wizard.class_name.clone(),
            customer_type: wizard.customer_type.clone(),
            customer_company_name: wizard.customer_company_name.clone(),
            customer_first_name: wizard.customer_first_name.clone(),
            customer_last_name: wizard.customer_last_name.clone(),
            customer_address: wizard.customer_address.clone(),
            customer_postal_code: wizard.customer_postal_code.clone(),
            customer_city: wizard.customer_city.clone(),
            customer_country: wizard.customer_country.clone(),
            project_id: wizard.project_id,
            project_name: project.map(|p| p.name).unwrap_or_default(),
            print_count: totals.count,
            total_grams: totals.grams,
            total_time_seconds: totals.time_seconds,
            material_cost_cents: totals.material_cents,
            energy_cost_cents: totals.energy_cents,
            machine_cost_cents: totals.machine_cents,
            extra_cost_cents: totals.extra_cents,
            total_cents: totals.total_cents,
            include_electricity: wizard.include_electricity,
            include_machine: wizard.include_machine,
            include_extra: wizard.include_extra,
            notes: wizard.notes.clone(),
            status: "definitief".to_string(),
            ..Default::default()
        };
        let export_dir = PathBuf::from(if self.settings.export_folder.trim().is_empty() {
            self.paths.invoices().display().to_string()
        } else {
            self.settings.export_folder.clone()
        });
        match pdf::generate(&invoice, &items, &export_dir, self.lang, &self.settings.pdf_profile()) {
            Ok(path) => {
                let print_ids: Vec<i64> = prints.iter().filter_map(|job| job.id).collect();
                wizard.pending = Some(PendingInvoice { invoice, items, print_ids, pdf_path: path });
                wizard.step = 1;
                wizard.error = None;
            }
            Err(error) => {
                wizard.error = Some(error);
                /* The reserved number is not used; the counter stays ahead. */
            }
        }
    }

    pub fn wizard_commit(&mut self) {
        let Some(wizard) = self.wizard.as_mut() else { return };
        let Some(pending) = wizard.pending.take() else { return };
        let mut invoice = pending.invoice.clone();
        invoice.pdf_path = pending.pdf_path.display().to_string();
        match self.db.create_invoice(&invoice, &pending.items, &pending.print_ids) {
            Ok(id) => {
                let number = invoice.document_number.clone();
                self.selected.clear();
                self.wizard = None;
                self.invoice_open = self.db.get_invoice(id);
                self.toast(
                    format!("{} {number}", self.t("Afrekening aangemaakt:", "Statement created:")),
                    ToastKind::Success,
                );
                self.page = Page::Invoices;
                self.reload();
            }
            Err(error) => {
                wizard.pending = Some(pending);
                wizard.error = Some(error);
            }
        }
    }

    pub fn regenerate_invoice(&mut self, id: i64) {
        let Some(invoice) = self.db.get_invoice(id) else { return };
        let export_dir = PathBuf::from(&self.settings.export_folder);
        let items = invoice.items.clone();
        let mut updated = invoice.clone();
        match pdf::generate(&updated, &items, &export_dir, self.lang, &self.settings.pdf_profile()) {
            Ok(path) => {
                match self.db.update_invoice(&updated, &items, &path.display().to_string()) {
                    Ok(()) => {
                        updated.pdf_path = path.display().to_string();
                        self.invoice_open = self.db.get_invoice(id);
                        self.toast(self.t("PDF opnieuw gemaakt", "PDF regenerated"), ToastKind::Success);
                        self.reload();
                    }
                    Err(error) => self.toast(error, ToastKind::Error),
                }
            }
            Err(error) => self.toast(error, ToastKind::Error),
        }
    }

    pub fn save_invoice_edit(&mut self) {
        let Some(mut invoice) = self.invoice_edit.take() else { return };
        let items = self.db.invoice_items(invoice.id.unwrap_or(0));
        let export_dir = PathBuf::from(&self.settings.export_folder);
        match pdf::generate(&invoice, &items, &export_dir, self.lang, &self.settings.pdf_profile()) {
            Ok(path) => match self.db.update_invoice(&invoice, &items, &path.display().to_string()) {
                Ok(()) => {
                    invoice.pdf_path = path.display().to_string();
                    self.invoice_open = self.db.get_invoice(invoice.id.unwrap_or(0));
                    self.toast(self.t("Afrekening bijgewerkt", "Statement updated"), ToastKind::Success);
                    self.reload();
                }
                Err(error) => {
                    invoice.pdf_path = path.display().to_string();
                    self.toast(error, ToastKind::Error);
                }
            },
            Err(error) => {
                self.invoice_edit = Some(invoice);
                self.toast(error, ToastKind::Error);
            }
        }
    }

    // -- generic actions ---------------------------------------------
    pub fn confirm_action(&mut self) {
        let Some(action) = self.confirm.take() else { return };
        match action {
            ConfirmAction::DeletePrint(id) => match self.db.delete_print(id) {
                Ok(thumbnail) => {
                    if !thumbnail.is_empty() {
                        let _ = std::fs::remove_file(&thumbnail);
                    }
                    self.editor = None;
                    self.toast(self.t("Print verwijderd", "Print deleted"), ToastKind::Success);
                    self.reload();
                }
                Err(error) => self.toast(error, ToastKind::Error),
            },
            ConfirmAction::DeleteFilament(id) => match self.db.delete_filament(id) {
                Ok(()) => {
                    self.toast(self.t("Filament verwijderd", "Filament deleted"), ToastKind::Success);
                    self.reload();
                }
                Err(error) => self.toast(error, ToastKind::Error),
            },
            ConfirmAction::DeleteProject(id) => match self.db.delete_project(id) {
                Ok(()) => {
                    self.toast(self.t("Project verwijderd", "Project deleted"), ToastKind::Success);
                    self.reload();
                }
                Err(error) => self.toast(error, ToastKind::Error),
            },
            ConfirmAction::DeleteInvoice(id) => match self.db.delete_invoice(id, true) {
                Ok(()) => {
                    self.invoice_open = None;
                    self.toast(self.t("Afrekening verwijderd, prints staan weer open", "Statement deleted, prints are open again"), ToastKind::Success);
                    self.reload();
                }
                Err(error) => self.toast(error, ToastKind::Error),
            },
            ConfirmAction::ResetDatabase => match self.db.reset_all() {
                Ok(()) => {
                    self.settings = AppSettings::defaults(&self.paths);
                    self.settings.load(&self.db);
                    self.settings_draft = self.settings.clone();
                    self.lang = Lang::from_code(&self.settings.ui_language);
                    self.pal = Palette::new(&self.settings.ui_accent, self.settings.dark_mode());
                    self.style_dirty = true;
                    self.selected.clear();
                    self.invoice_open = None;
                    self.invoice_edit = None;
                    self.editor = None;
                    self.filament_editor = None;
                    self.project_editor = None;
                    self.filament_prompt = None;
                    self.wizard = None;
                    self.integrity = None;
                    self.settings_message = Some(match self.lang {
                        Lang::Nl => "Database gewist. Alle gegevens en instellingen zijn terug naar de beginwaarden.".to_string(),
                        Lang::En => "Database wiped. All data and settings are back to their defaults.".to_string(),
                    });
                    self.paths.log_line("reset database: success");
                    self.toast(
                        self.t("Database gewist", "Database wiped"),
                        ToastKind::Success,
                    );
                    self.reload();
                }
                Err(error) => {
                    self.paths.log_line(&format!("reset database: failed: {error}"));
                    self.settings_message = Some(error.clone());
                    self.toast(error, ToastKind::Error);
                }
            },
        }
    }

    pub fn bulk_status(&mut self, status: &str) {
        let ids: Vec<i64> = self.selected.iter().copied().collect();
        if ids.is_empty() {
            return;
        }
        match self.db.set_prints_status(&ids, status) {
            Ok(()) => {
                let label = match status {
                    "selected" => self.t("geselecteerd voor afrekening", "selected for settlement"),
                    "paid" => self.t("afgerond", "settled"),
                    "unpaid" => self.t("op niet afgerekend gezet", "set to unpaid"),
                    _ => self.t("bijgewerkt", "updated"),
                };
                self.toast(format!("{} {}", ids.len(), label), ToastKind::Success);
                self.refresh_prints();
            }
            Err(error) => self.toast(error, ToastKind::Error),
        }
    }

    pub fn backup_now(&mut self) {
        let folder = PathBuf::from(&self.settings.backup_folder);
        std::fs::create_dir_all(&folder).ok();
        let name = format!("printbill_backup_{}.db", chrono::Local::now().format("%Y%m%d_%H%M%S"));
        match self.db.backup_to(&folder.join(name)) {
            Ok(()) => {
                self.prune_backups();
                self.last_backup = Instant::now();
                self.toast(self.t("Back-up gemaakt", "Backup created"), ToastKind::Success);
            }
            Err(error) => self.toast(error, ToastKind::Error),
        }
    }

    fn prune_backups(&self) {
        let folder = PathBuf::from(&self.settings.backup_folder);
        let mut files: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(&folder)
            .map(|entries| {
                entries
                    .flatten()
                    .map(|entry| entry.path())
                    .filter(|path| {
                        path.extension().map(|ext| ext.to_string_lossy().eq_ignore_ascii_case("db")).unwrap_or(false)
                            && path
                                .file_name()
                                .map(|name| name.to_string_lossy().starts_with("printbill_backup_"))
                                .unwrap_or(false)
                    })
                    .filter_map(|path| {
                        let modified = path.metadata().ok()?.modified().ok()?;
                        Some((modified, path))
                    })
                    .collect()
            })
            .unwrap_or_default();
        files.sort_by(|a, b| b.0.cmp(&a.0));
        let keep = self.settings.backup_retention.max(1) as usize;
        for (_, path) in files.into_iter().skip(keep) {
            let _ = std::fs::remove_file(path);
        }
    }

    fn tick(&mut self, ctx: &egui::Context) {
        self.poll_updater(ctx);
        self.toasts.retain(|toast| toast.at.elapsed() < Duration::from_secs(7));
        if !self.toasts.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(400));
        }

        // Files dropped on the window.
        let dropped: Vec<PathBuf> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .filter_map(|file| file.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            let total = dropped.len();
            let three_mf: Vec<PathBuf> = dropped
                .into_iter()
                .filter(|path| path.to_string_lossy().to_lowercase().ends_with(".3mf"))
                .collect();
            if three_mf.len() < total {
                self.toast(
                    self.t(
                        "Alleen geslicede 3MF-bestanden (.3mf of .gcode.3mf) worden ondersteund.",
                        "Only sliced 3MF files (.3mf or .gcode.3mf) are supported.",
                    ),
                    ToastKind::Warning,
                );
            }
            if !three_mf.is_empty() {
                let outcomes = self.import_paths(three_mf, true);
                self.report_imports(&outcomes);
            }
        }

        // Watch the incoming folder.
        if self.settings.auto_import && self.last_watch.elapsed() > Duration::from_secs(2) {
            self.last_watch = Instant::now();
            let files = import::incoming_files(&self.paths);
            if !files.is_empty() {
                let outcomes = self.import_paths(files.clone(), false);
                if outcomes.iter().any(|outcome| outcome.ok() || outcome.status == "skipped" || outcome.status == "error") {
                    self.report_imports(&outcomes);
                }
            }
        }

        // Automatic backup on the configured interval.
        if self.settings.auto_backup
            && self.last_backup_check.elapsed() > Duration::from_secs(60)
        {
            self.last_backup_check = Instant::now();
            let interval = Duration::from_secs(self.settings.backup_interval_hours.max(1) as u64 * 3600);
            if self.last_backup.elapsed() > interval {
                self.backup_now();
            }
        }
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        let pal = self.pal.clone();
        let narrow = ctx.screen_rect().width() < 980.0;
        egui::SidePanel::left("sidebar")
            .exact_width(if narrow { 212.0 } else { 242.0 })
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(pal.sidebar)
                    .inner_margin(egui::Margin {
                        left: 14.0,
                        right: 14.0,
                        top: 20.0,
                        bottom: 16.0,
                    }),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if self.logo_texture.is_none() {
                        if let Ok(image) = image::load_from_memory(include_bytes!("../assets/logo.png")) {
                            let image = image.thumbnail(160, 160).to_rgba8();
                            let size = [image.width() as usize, image.height() as usize];
                            let color = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
                            self.logo_texture = Some(ctx.load_texture(
                                "printbill-sidebar-logo",
                                color,
                                egui::TextureOptions::LINEAR,
                            ));
                        }
                    }
                    if let Some(texture) = &self.logo_texture {
                        ui.add(
                            egui::Image::from_texture(texture)
                                .fit_to_exact_size(Vec2::splat(40.0)),
                        );
                    } else {
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 9.0, pal.accent);
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "PB",
                            egui::FontId::new(15.0, theme::bold()),
                            Color32::WHITE,
                        );
                    }
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("PrintBill")
                                .size(19.0)
                                .family(theme::bold())
                                .color(pal.sidebar_text),
                        );
                        ui.label(
                            RichText::new(self.t("3D-PRINTADMINISTRATIE", "3D PRINT ADMINISTRATION"))
                                .size(8.5)
                                .family(theme::bold())
                                .color(pal.sidebar_muted),
                        );
                    });
                });
                ui.add_space(14.0);
                let (line_rect, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 3.0),
                    egui::Sense::hover(),
                );
                let half = line_rect.width() * 0.58;
                let left = egui::Rect::from_min_size(line_rect.min, Vec2::new(half, 3.0));
                let right = egui::Rect::from_min_size(
                    egui::pos2(line_rect.left() + half, line_rect.top()),
                    Vec2::new(line_rect.width() - half, 3.0),
                );
                ui.painter().rect_filled(left, 1.5, pal.accent);
                ui.painter().rect_filled(right, 1.5, pal.brand_cyan);
                ui.add_space(20.0);

                let open_count = self.open_count;
                let items = [
                    (Page::Dashboard, theme::Icon::Dashboard, self.t("Overzicht", "Overview"), None),
                    (Page::Prints, theme::Icon::Prints, self.t("Printgeschiedenis", "Print history"), Some(open_count)),
                    (Page::Import, theme::Icon::Import, self.t("Importeren", "Import"), None),
                    (Page::Projects, theme::Icon::Projects, self.t("Projecten", "Projects"), None),
                    (Page::Filaments, theme::Icon::Filament, self.t("Filamenten", "Filaments"), None),
                    (Page::Invoices, theme::Icon::Invoices, self.t("Afrekeningen", "Statements"), Some(self.invoices.len() as i64)),
                    (Page::Settings, theme::Icon::Settings, self.t("Instellingen", "Settings"), None),
                ];
                for (page, icon, label, badge) in items {
                    if theme::nav_item(ui, &pal, icon, label, self.page == page, badge).clicked() {
                        self.page = page;
                        if page == Page::Settings {
                            self.settings_draft = self.settings.clone();
                            self.settings_message = None;
                        }
                        if page == Page::Invoices {
                            self.invoice_open = None;
                        }
                    }
                    ui.add_space(2.0);
                }

                let footer_starts = ui.cursor().top();
                let compact_footer = ctx.screen_rect().bottom() - footer_starts < 170.0;
                let version_line = |ui: &mut egui::Ui| {
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                        ui.painter().circle_filled(rect.center(), 3.0, pal.brand_cyan);
                        ui.label(
                            RichText::new(format!("{} {}", self.t("Versie", "Version"), crate::paths::APP_VERSION))
                                .size(10.5)
                                .color(pal.sidebar_muted),
                        );
                    });
                };
                if compact_footer {
                    ui.add_space(6.0);
                    version_line(ui);
                } else {
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    version_line(ui);
                    ui.add_space(10.0);
                    let button = egui::Button::new(
                        RichText::new(format!("{}  \u{2197}", self.t("Open datamap", "Open data folder")))
                            .size(12.0)
                            .family(theme::bold())
                            .color(pal.sidebar_text),
                    )
                    .fill(theme::alpha(Color32::WHITE, 12))
                    .stroke(egui::Stroke::new(1.0, theme::alpha(Color32::WHITE, 26)))
                    .rounding(7.0)
                    .min_size(Vec2::new(ui.available_width(), 32.0));
                    if ui.add(button).clicked() {
                        open_in_explorer(&self.paths.base);
                    }
                    ui.add_space(10.0);
                    let folder = self.paths.base.display().to_string();
                    let short = if folder.chars().count() > 32 {
                        format!("...{}", folder.chars().rev().take(29).collect::<String>().chars().rev().collect::<String>())
                    } else {
                        folder
                    };
                    ui.add(
                        egui::Label::new(RichText::new(short).size(10.0).color(pal.sidebar_muted))
                            .wrap(),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(self.t("LOKALE OPSLAG", "LOCAL STORAGE"))
                            .size(9.0)
                            .family(theme::bold())
                            .color(pal.sidebar_muted),
                    );
                    ui.add_space(10.0);
                    let (rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 1.0),
                        egui::Sense::hover(),
                    );
                    ui.painter()
                        .rect_filled(rect, 0.0, theme::alpha(Color32::WHITE, 24));
                    ui.add_space(10.0);
                });
                }
            });
    }

    fn toasts(&self, ctx: &egui::Context) {
        if self.toasts.is_empty() {
            return;
        }
        let pal = self.pal.clone();
        egui::Area::new(egui::Id::new("toasts"))
            .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-24.0, -24.0))
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                ui.with_layout(egui::Layout::bottom_up(egui::Align::RIGHT), |ui| {
                    for toast in self.toasts.iter().rev() {
                        let color = match toast.kind {
                            ToastKind::Info => pal.info,
                            ToastKind::Success => pal.success,
                            ToastKind::Warning => pal.warning,
                            ToastKind::Error => pal.danger,
                        };
                        egui::Frame::none()
                            .fill(pal.surface)
                            .rounding(9.0)
                            .stroke(egui::Stroke::new(1.0, pal.border))
                            .inner_margin(egui::Margin::symmetric(12.0, 11.0))
                            .shadow(egui::epaint::Shadow {
                                offset: Vec2::new(0.0, 8.0),
                                blur: 24.0,
                                spread: 0.0,
                                color: Color32::from_black_alpha(42),
                            })
                            .show(ui, |ui| {
                                ui.set_max_width(390.0);
                                ui.horizontal(|ui| {
                                    let (rect, _) = ui.allocate_exact_size(Vec2::new(4.0, 20.0), egui::Sense::hover());
                                    ui.painter().rect_filled(rect, 2.0, color);
                                    ui.add_space(2.0);
                                    ui.label(RichText::new(&toast.text).size(12.5).color(pal.text));
                                });
                            });
                        ui.add_space(8.0);
                    }
                });
            });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.style_dirty {
            theme::apply_style(ctx, &self.pal);
            self.style_dirty = false;
        }
        self.tick(ctx);
        self.sidebar(ctx);

        let pal = self.pal.clone();
        let narrow = ctx.screen_rect().width() < 980.0;
        let side_margin = if narrow { 18.0 } else { 34.0 };
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(pal.bg)
                    .inner_margin(egui::Margin { left: side_margin, right: side_margin, top: 26.0, bottom: 18.0 }),
            )
            .show(ctx, |ui| {
                // Both directions scroll as a fallback when a window is very
                // small, so no control can be cut off.
                egui::ScrollArea::both()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        match self.page {
                            Page::Dashboard => self.page_dashboard(ui),
                            Page::Prints => self.page_prints(ui),
                            Page::Import => self.page_import(ui),
                            Page::Projects => self.page_projects(ui),
                            Page::Filaments => self.page_filaments(ui),
                            Page::Invoices => self.page_invoices(ui),
                            Page::Settings => self.page_settings(ui),
                        }
                        ui.add_space(24.0);
                    });
            });

        self.modals(ctx);
        self.first_run_modal(ctx);
        self.updater_modal(ctx);
        self.toasts(ctx);
    }
}

pub fn open_in_explorer(path: &Path) {
    let _ = std::process::Command::new("explorer").arg(path).spawn();
}

pub fn open_file(path: &Path) {
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", &path.display().to_string()])
        .spawn();
}

/// Shared page header with a title on the left and actions on the right.
pub fn page_header(
    ui: &mut egui::Ui,
    palette: &Palette,
    title: &str,
    subtitle: &str,
    mut actions: impl FnMut(&mut egui::Ui),
) {
    let compact = ui.available_width() < 700.0;
    let mut draw_title = |ui: &mut egui::Ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let (bar, _) = ui.allocate_exact_size(Vec2::new(3.0, 46.0), egui::Sense::hover());
            ui.painter().rect_filled(bar, 1.5, palette.accent);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(title)
                        .size(if compact { 23.0 } else { 28.0 })
                        .family(theme::bold())
                        .color(palette.text),
                );
                ui.label(RichText::new(subtitle).size(12.5).color(palette.muted));
            });
        });
    };
    if compact {
        draw_title(ui);
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            actions(ui);
        });
        ui.add_space(14.0);
        return;
    }
    ui.horizontal(|ui| {
        draw_title(ui);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            actions(ui);
        });
    });
    ui.add_space(22.0);
}

pub fn thumbnail(ui: &mut egui::Ui, thumbs: &mut Thumbs, path: &str, size: f32, palette: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    ui.painter().rect_filled(rect, 7.0, palette.surface_alt);
    ui.painter().rect_stroke(
        rect,
        7.0,
        egui::Stroke::new(1.0, theme::alpha(palette.border, 170)),
    );
    if let Some(texture) = thumbs.get(ui.ctx(), path) {
        let image = egui::Image::new(egui::load::SizedTexture::new(texture.id(), rect.size()))
            .rounding(7.0);
        image.paint_at(ui, rect);
    } else {
        theme::draw_icon(
            ui.painter(),
            rect.center(),
            theme::Icon::Printer,
            palette.muted,
        );
    }
}
