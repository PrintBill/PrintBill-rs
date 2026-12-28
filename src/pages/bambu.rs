//! Bambu Studio in the interface: state in the sidebar, the settings category
//! and the history of detected slices.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui;
use egui::{Color32, RichText, Vec2};

use crate::app::{open_in_explorer, App, ToastKind};
use crate::bambu::{self, Handled};
use crate::companion::{self, Status};
use crate::format;
use crate::i18n::{error_text, Lang};
use crate::models::SliceJob;
use crate::pages::settings_page::{card_title, section, toggle_row};
use crate::pages::widgets;
use crate::theme;

const TEST_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Default)]
pub struct BambuState {
    pub jobs: Vec<SliceJob>,
    /// Waiting for review or failed; these need the user.
    waiting: i64,
    running: bool,
    status: Status,
    installation: Option<PathBuf>,
    checked: Option<Instant>,
    data_version: i64,
    last_seen: String,
    test: Option<(Instant, PathBuf)>,
    test_result: Option<bool>,
}

fn job_color(pal: &theme::Palette, status: &str) -> Color32 {
    match status {
        "imported" | "updated" => pal.success,
        "review" => pal.warning,
        "failed" => pal.danger,
        "importing" => pal.info,
        _ => pal.muted,
    }
}

fn job_title(job: &SliceJob, lang: Lang) -> &str {
    if job.title.is_empty() { lang.pick("Onbekende slice", "Unknown slice") } else { &job.title }
}

fn job_label(lang: Lang, status: &str) -> &'static str {
    match status {
        "imported" => lang.pick("Geïmporteerd", "Imported"),
        "updated" => lang.pick("Bijgewerkt", "Updated"),
        "review" => lang.pick("Wacht op jou", "Needs review"),
        "failed" => lang.pick("Mislukt", "Failed"),
        "importing" => lang.pick("Bezig", "Busy"),
        "ignored" => lang.pick("Genegeerd", "Ignored"),
        _ => lang.pick("Overgeslagen", "Skipped"),
    }
}

impl App {
    pub fn start_bambu(&mut self) {
        self.bambu.installation = bambu::find_installation();
        self.bambu.last_seen = format::now_iso();
        self.sync_companion();
        self.load_slices();
        self.bambu.data_version = self.data_version();
    }

    pub fn sync_companion(&mut self) {
        if let Err(error) = companion::sync(&self.settings, &self.paths) {
            self.paths.log_line(&format!("companion could not be started: {error}"));
            self.toast(
                format!("{} {error}", self.t("De Bambu Studio-import kan niet starten:", "The Bambu Studio import cannot start:")),
                ToastKind::Error,
            );
        }
        self.bambu.checked = None;
    }

    pub fn slices_waiting(&self) -> i64 {
        self.bambu.waiting
    }

    fn data_version(&self) -> i64 {
        self.db.conn.query_row("PRAGMA data_version", [], |row| row.get(0)).unwrap_or(0)
    }

    fn load_slices(&mut self) {
        self.bambu.jobs = self.db.list_slice_jobs(60);
        self.bambu.waiting =
            self.bambu.jobs.iter().filter(|job| matches!(job.status.as_str(), "review" | "failed")).count() as i64;
    }

    /// Notice within two seconds what the companion stored in the database.
    pub fn poll_bambu(&mut self, ctx: &egui::Context) {
        ctx.request_repaint_after(Duration::from_secs(2));
        if self.bambu.checked.is_some_and(|at| at.elapsed() < Duration::from_millis(1900)) {
            return;
        }
        self.bambu.checked = Some(Instant::now());
        self.bambu.running = companion::is_running();
        self.bambu.status = Status::read(&self.paths);
        if let Some((started, folder)) = &self.bambu.test {
            let ok = folder.join("ok").is_file();
            if ok || folder.join("failed").is_file() || started.elapsed() > TEST_TIMEOUT {
                self.bambu.test_result = Some(ok);
                self.bambu.test = None;
                bambu::end_self_test();
            }
        }
        let version = self.data_version();
        if version == self.bambu.data_version {
            return;
        }
        self.bambu.data_version = version;
        let known: Vec<(i64, String)> = self.bambu.jobs.iter().map(|job| (job.id, job.status.clone())).collect();
        self.load_slices();
        let fresh: Vec<SliceJob> = self
            .bambu
            .jobs
            .iter()
            .filter(|job| job.created_at >= self.bambu.last_seen || known.iter().any(|(id, _)| *id == job.id))
            .filter(|job| !known.iter().any(|(id, status)| *id == job.id && *status == job.status))
            .cloned()
            .collect();
        self.refresh_prints();
        self.filaments = self.db.list_filaments(&self.filament_search);
        self.low_stock = self.db.low_stock_filaments(self.settings.low_stock_g);
        for job in &fresh {
            self.report_slice(&job.status, &job.title, &job.message);
        }
        let prints: Vec<i64> =
            fresh.iter().filter(|j| matches!(j.status.as_str(), "imported" | "updated")).filter_map(|j| j.print_id).collect();
        self.prompt_prices_for(&prints);
    }

    fn report_slice(&mut self, status: &str, title: &str, message: &str) {
        match status {
            "imported" => self.toast(format!("{} {title}", self.t("Uit Bambu Studio:", "From Bambu Studio:")), ToastKind::Success),
            "updated" => self.toast(format!("{} {title}", self.t("Opnieuw gesliced en bijgewerkt:", "Sliced again and updated:")), ToastKind::Success),
            "review" => self.toast(format!("{title}: {}", error_text(message, self.lang)), ToastKind::Warning),
            "failed" => self.toast(format!("{title}: {}", error_text(message, self.lang)), ToastKind::Error),
            _ => {}
        }
    }

    /// Dot colour and short text about the import.
    pub fn bambu_state(&self) -> (Color32, String) {
        let pal = &self.pal;
        if !self.settings.bambu_enabled {
            (pal.muted, self.t("Koppeling staat uit", "Turned off").to_string())
        } else if self.bambu.waiting > 0 {
            (pal.warning, format!("{} {}", self.bambu.waiting, self.t("te beoordelen", "need your review")))
        } else if !self.bambu.running {
            (pal.danger, self.t("Import is gestopt", "Import has stopped").to_string())
        } else if !self.bambu.status.error.is_empty() {
            (pal.danger, self.t("Import heeft een probleem", "Import has a problem").to_string())
        } else {
            (pal.success, self.t("Klaar voor je volgende slice", "Ready for your next slice").to_string())
        }
    }

    fn retry_slices(&mut self, ids: &[i64]) {
        let mut prints = Vec::new();
        for id in ids {
            match bambu::retry(&self.db, &self.paths, &self.settings, *id) {
                Ok(Handled { status, title, message }) => {
                    self.report_slice(status, &title, &message);
                    prints.extend(self.db.get_slice_job(*id).and_then(|job| job.print_id));
                }
                Err(error) => self.toast(error_text(&error, self.lang), ToastKind::Error),
            }
        }
        self.reload();
        self.load_slices();
        self.prompt_prices_for(&prints);
    }

    /// Detected slices with what happened to each of them.
    pub fn slice_history(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, limit: usize) {
        let lang = self.lang;
        if self.bambu.jobs.is_empty() {
            ui.label(
                RichText::new(lang.pick(
                    "Nog geen slices ontvangen. Slice een plaat in Bambu Studio, dan verschijnt die hier binnen enkele seconden.",
                    "No slices received yet. Slice a plate in Bambu Studio and it appears here within seconds.",
                ))
                .size(12.5)
                .color(pal.muted),
            );
            return;
        }
        let mut jobs = self.bambu.jobs.clone();
        // What needs a decision comes first; otherwise the newest.
        jobs.sort_by_key(|job| !matches!(job.status.as_str(), "review" | "failed"));
        jobs.truncate(limit.max(self.bambu.waiting as usize));
        let wide = ui.available_width() >= 640.0;
        let widths: &[f32] = if wide { &[1.0, 126.0, 112.0, 200.0] } else { &[1.0, 112.0, 30.0] };
        let (mut open, mut add, mut ignore) = (None, None, None);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for job in &jobs {
                let waiting = matches!(job.status.as_str(), "review" | "failed");
                let detail = if job.message.is_empty() { String::new() } else { error_text(&job.message, lang) };
                let (rect, response) = widgets::list_row(ui, pal, if detail.is_empty() { 42.0 } else { 56.0 }, false);
                let mut cells = widgets::columns(rect, widths).into_iter();
                let mut next = || cells.next().unwrap_or(rect);
                let area = next();
                let title = job_title(job, lang);
                if detail.is_empty() {
                    widgets::text_cell(ui, area, false, title, 13.0, true, pal.text);
                } else {
                    let middle = area.center().y;
                    widgets::text_cell(ui, area.with_max_y(middle).with_min_y(middle - 20.0), false, title, 13.0, true, pal.text);
                    widgets::text_cell(ui, area.with_min_y(middle).with_max_y(middle + 18.0), false, &detail, 12.0, false, pal.muted);
                }
                if wide {
                    widgets::text_cell(ui, next(), false, &format::datetime(&job.created_at), 12.0, false, pal.muted);
                }
                widgets::cell(ui, next(), false, |ui| theme::status_badge(ui, pal, job_color(pal, &job.status), job_label(lang, &job.status)));
                let actions = next();
                if waiting && wide {
                    widgets::cell(ui, actions, true, |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let label = if job.status == "failed" { lang.pick("Opnieuw", "Retry") } else { lang.pick("Toevoegen", "Add") };
                        if theme::primary_small(ui, pal, label).clicked() {
                            add = Some(job.id);
                        }
                        if theme::ghost(ui, pal, lang.pick("Negeren", "Ignore")).clicked() {
                            ignore = Some(job.id);
                        }
                    });
                } else if waiting {
                    widgets::cell(ui, actions, true, |ui| {
                        widgets::more_menu(ui, pal, |ui| {
                            if ui.button(lang.pick("Toevoegen", "Add")).clicked() {
                                add = Some(job.id);
                                ui.close_menu();
                            }
                            if ui.button(lang.pick("Negeren", "Ignore")).clicked() {
                                ignore = Some(job.id);
                                ui.close_menu();
                            }
                        });
                    });
                } else if job.print_id.is_some() && wide {
                    widgets::text_cell(ui, actions, true, lang.pick("Print openen", "Open print"), 12.0, true, pal.accent_dark);
                }
                if response.clicked() {
                    open = job.print_id;
                }
            }
        });
        if let Some(id) = add {
            self.retry_slices(&[id]);
        }
        if let Some(id) = ignore {
            if let Err(error) = self.db.finish_slice_job(id, "ignored", "", None) {
                self.toast(error_text(&error, lang), ToastKind::Error);
            }
            self.load_slices();
        }
        if let Some(id) = open {
            if self.db.get_print(id).is_some() {
                self.open_print_editor(id);
            } else {
                self.toast(lang.pick("Deze print is verwijderd.", "This print was deleted."), ToastKind::Warning);
            }
        }
    }
}

/// Settings category "Bambu Studio".
pub fn settings_bambu(app: &mut App, ui: &mut egui::Ui, pal: &theme::Palette, lang: Lang, width: f32) {
    let (color, state) = app.bambu_state();
    let (mut test, mut repair, mut open_print) = (false, false, None);
    section(ui, pal, lang.pick("Status", "Status"), lang.pick("Of de import werkt en wat er het laatst binnenkwam", "Whether the import works and what arrived last"), width, |ui, _| {
        ui.horizontal(|ui| {
            theme::dot(ui, color, 5.0);
            ui.label(RichText::new(state).size(15.0).family(theme::bold()).color(pal.text));
        });
        ui.add(
            egui::Label::new(
                RichText::new(lang.pick(
                    "Slice zoals je gewend bent. PrintBill leest naam, printtijd, filament en voorbeeld en zet de print in je geschiedenis, ook als PrintBill dicht is. Aan Bambu Studio zelf wordt niets veranderd.",
                    "Slice the way you always do. PrintBill reads the name, print time, filament and preview and adds the print to your history, even when PrintBill is closed. Bambu Studio itself is not changed.",
                ))
                .size(12.5)
                .color(pal.muted),
            )
            .wrap(),
        );
        if app.bambu.installation.is_none() {
            ui.label(
                RichText::new(lang.pick(
                    "Bambu Studio is niet gevonden op de gebruikelijke plek. Staat het ergens anders, dan werkt de import gewoon.",
                    "Bambu Studio was not found in the usual place. If it is installed elsewhere, the import still works.",
                ))
                .size(12.5)
                .color(pal.warning),
            );
        }
        ui.add_space(8.0);
        let latest = |filter: fn(&SliceJob) -> bool| app.bambu.jobs.iter().filter(|job| filter(job)).max_by_key(|job| job.id).cloned();
        let never = lang.pick("Nog niet", "Not yet");
        let describe = |job: &Option<SliceJob>| match job {
            Some(job) => format!("{}  \u{00b7}  {}", job_title(job, lang), format::datetime(&job.created_at)),
            None => never.to_string(),
        };
        theme::kv(ui, pal, lang.pick("Laatst gezien", "Last detected"), &describe(&latest(|_| true)));
        let imported = latest(|job| matches!(job.status.as_str(), "imported" | "updated"));
        theme::kv(ui, pal, lang.pick("Laatst geïmporteerd", "Last imported"), &describe(&imported));
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            let testing = app.bambu.test.is_some();
            let label = if testing { lang.pick("Bezig met testen...", "Testing...") } else { lang.pick("Koppeling testen", "Test connection") };
            ui.add_enabled_ui(!testing && app.settings.bambu_enabled, |ui| test = theme::secondary_small(ui, pal, label).clicked());
            ui.add_enabled_ui(app.settings.bambu_enabled, |ui| repair = theme::secondary_small(ui, pal, lang.pick("Herstellen", "Repair")).clicked());
            if let Some(id) = imported.and_then(|job| job.print_id) {
                if theme::ghost(ui, pal, lang.pick("Laatste print openen", "Open last print")).clicked() {
                    open_print = Some(id);
                }
            }
        });
        if let Some(ok) = app.bambu.test_result {
            let (color, text) = if ok {
                (pal.success, lang.pick(
                    "De koppeling werkt: een proefslice is gevonden en gelezen.",
                    "The connection works: a trial slice was found and read.",
                ))
            } else {
                (pal.danger, lang.pick(
                    "De proefslice is niet opgepakt. Klik op Herstellen en test opnieuw.",
                    "The trial slice was not picked up. Click Repair and test again.",
                ))
            };
            ui.add(egui::Label::new(RichText::new(text).size(12.5).color(color)).wrap());
        }
    });
    section(ui, pal, lang.pick("Werking", "How it works"), lang.pick("Wat PrintBill doet als je een plaat slicet", "What PrintBill does when you slice a plate"), width, |ui, _| {
        let draft = &mut app.settings_draft;
        toggle_row(
            ui, pal,
            lang.pick("Bambu Studio-koppeling", "Bambu Studio connection"),
            lang.pick("Let op nieuwe slices", "Watch for new slices"),
            &mut draft.bambu_enabled,
        );
        ui.add_enabled_ui(draft.bambu_enabled, |ui| {
            toggle_row(
                ui, pal,
                lang.pick("Automatisch importeren", "Import automatically"),
                lang.pick("Uit: elke slice wacht op jouw keuze", "Off: every slice waits for your decision"),
                &mut draft.bambu_auto_import,
            );
            toggle_row(
                ui, pal,
                lang.pick("Starten met Windows", "Start with Windows"),
                lang.pick("Slices worden ook opgeslagen als PrintBill dicht is", "Slices are also saved while PrintBill is closed"),
                &mut draft.bambu_autostart,
            );
            if draft.bambu_autostart && companion::autostart_blocked_by_windows() {
                ui.label(
                    RichText::new(lang.pick(
                        "Windows blokkeert dit. Zet PrintBill aan bij Taakbeheer > Opstart-apps.",
                        "Windows blocks this. Turn PrintBill on in Task Manager > Startup apps.",
                    ))
                    .size(12.0)
                    .color(pal.warning),
                );
            }
            toggle_row(
                ui, pal,
                lang.pick("Melding na elke import", "Notify after every import"),
                lang.pick("Alleen als PrintBill dicht is", "Only while PrintBill is closed"),
                &mut draft.bambu_notify,
            );
            let mut replace = draft.bambu_reslice == "update";
            toggle_row(
                ui, pal,
                lang.pick("Opnieuw slicen vervangt de vorige", "Slicing again replaces the previous"),
                lang.pick(
                    "Zelfde model, nog niet geprint of afgerekend. Uit: elke slice wordt een nieuwe print",
                    "Same model, not printed or settled yet. Off: every slice becomes a new print",
                ),
                &mut replace,
            );
            draft.bambu_reslice = if replace { "update" } else { "new" }.to_string();
        });
    });
    let mut retry = false;
    ui.add_space(22.0);
    ui.scope(|ui| {
        theme::constrain_width(ui, width);
        ui.horizontal(|ui| {
            card_title(ui, pal, lang.pick("Ontvangen slices", "Received slices"), "");
            if app.bambu.jobs.iter().any(|job| job.status == "failed") {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    retry = theme::secondary_small(ui, pal, lang.pick("Mislukte opnieuw proberen", "Retry failed")).clicked();
                });
            }
        });
        app.slice_history(ui, pal, 12);
    });
    ui.add_space(12.0);

    egui::CollapsingHeader::new(RichText::new(lang.pick("Diagnose", "Diagnostics")).size(13.0).color(pal.muted))
        .id_salt("bambu_diagnostics")
        .show(ui, |ui| {
            let yes_no = |value: bool| lang.pick(if value { "Ja" } else { "Nee" }, if value { "Yes" } else { "No" });
            let status = &app.bambu.status;
            let running = if app.bambu.running {
                format!("{}  \u{00b7}  {}  \u{00b7}  {}", yes_no(true), status.version, format::datetime(&status.started))
            } else {
                yes_no(false).to_string()
            };
            let studio = app.bambu.installation.as_ref().map(|path| path.display().to_string());
            for (key, value) in [
                (lang.pick("Achtergrondprogramma actief", "Background program running"), running),
                (lang.pick("Start met Windows ingesteld", "Startup entry present"), yes_no(companion::autostart_registered()).to_string()),
                ("Bambu Studio", studio.unwrap_or_else(|| lang.pick("Niet gevonden", "Not found").to_string())),
                (lang.pick("Bewaakte map", "Watched folder"), bambu::watch_root().display().to_string()),
            ] {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 2.0);
                    ui.label(RichText::new(key).size(12.0).color(pal.muted));
                    ui.label(RichText::new(value).size(12.0).color(pal.text));
                });
            }
            if !status.error.is_empty() {
                ui.label(RichText::new(error_text(&status.error, lang)).size(12.0).color(pal.danger));
            }
            if theme::secondary_small(ui, pal, lang.pick("Logmap openen", "Open log folder")).clicked() {
                open_in_explorer(&app.paths.logs());
            }
        });

    if retry {
        let ids: Vec<i64> = app.bambu.jobs.iter().filter(|job| job.status == "failed").map(|job| job.id).collect();
        app.retry_slices(&ids);
    }
    if repair {
        companion::stop();
        bambu::end_self_test();
        app.bambu.test_result = None;
        app.sync_companion();
        app.toast(lang.pick("Koppeling opnieuw gestart", "Connection restarted"), ToastKind::Success);
    }
    if test {
        match bambu::start_self_test() {
            Ok(folder) => {
                app.bambu.test_result = None;
                app.bambu.test = Some((Instant::now(), folder));
            }
            Err(error) => app.toast(error.to_string(), ToastKind::Error),
        }
    }
    if let Some(id) = open_print {
        app.open_print_editor(id);
    }
}
