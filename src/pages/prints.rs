//! Print history: filters, the list of prints and actions on a selection.

use eframe::egui;
use egui::{RichText, Vec2};

use crate::app::{page_header, thumbnail, App, ConfirmAction, Thumbs, ToastKind};
use crate::format;
use crate::i18n::Lang;
use crate::models::PrintJob;
use crate::pages::widgets;
use crate::theme;

impl App {
    pub fn page_prints(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal.clone();
        let mut choose_import = false;
        let mut start_wizard = false;
        page_header(
            ui,
            &pal,
            self.t("Printgeschiedenis", "Print history"),
            self.t("Klik op een print om de details en kosten te openen", "Click a print to open its details and costs"),
            |ui| {
                if theme::primary(ui, &pal, self.t("Nieuwe afrekening", "New statement")).clicked() {
                    start_wizard = true;
                }
                if theme::secondary(ui, &pal, self.t("3MF importeren", "Import 3MF")).clicked() {
                    choose_import = true;
                }
            },
        );

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 8.0);
            let search_width = (ui.available_width() - 590.0).clamp(180.0, 280.0);
            let hint = self.t("Zoek op naam, project of document", "Search by name, project or document");
            if theme::search_field(ui, &pal, &mut self.print_search, hint, search_width) {
                self.reload_prints();
            }
            ui.add_space(6.0);
            for (value, label) in [
                ("", self.lang.pick("Alles", "All")),
                ("open", self.lang.pick("Open", "Open")),
                ("new", self.lang.pick("Nieuw", "New")),
                ("selected", self.lang.pick("Geselecteerd", "Selected")),
                ("paid", self.lang.pick("Afgerond", "Settled")),
            ] {
                if theme::chip(ui, &pal, label, self.print_status == value).clicked() {
                    self.print_status = value.to_string();
                    self.reload_prints();
                }
            }
            ui.add_space(6.0);
            let mut chosen = self.print_project;
            egui::ComboBox::from_id_salt("project_filter")
                .selected_text(match self.print_project {
                    0 => self.t("Alle projecten", "All projects").to_string(),
                    -1 => self.t("Zonder project", "No project").to_string(),
                    id => self
                        .projects
                        .iter()
                        .find(|project| project.id == Some(id))
                        .map(|project| project.name.clone())
                        .unwrap_or_else(|| self.t("Project", "Project").to_string()),
                })
                .width(170.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut chosen, 0, self.t("Alle projecten", "All projects"));
                    ui.selectable_value(&mut chosen, -1, self.t("Zonder project", "No project"));
                    for project in &self.projects {
                        if let Some(id) = project.id {
                            ui.selectable_value(&mut chosen, id, &project.name);
                        }
                    }
                });
            if chosen != self.print_project {
                self.print_project = chosen;
                self.reload_prints();
            }
        });
        ui.add_space(8.0);
        self.selection_bar(ui, &pal, &mut start_wizard);

        if self.prints.is_empty() {
            widgets_empty(self, ui, &pal, &mut choose_import);
        } else {
            let jobs = self.prints.clone();
            let lang = self.lang;
            let mut result = None;
            let widths = row_widths(ui.available_width(), true);
            if widths.len() > 5 {
                let titles = [
                    ("", false),
                    ("", false),
                    (lang.pick("Print", "Print"), false),
                    (lang.pick("Filament", "Filament"), false),
                    (lang.pick("Gewicht", "Weight"), true),
                    (lang.pick("Tijd", "Time"), true),
                    (lang.pick("Aantal", "Qty"), false),
                    (lang.pick("Kosten", "Cost"), true),
                    (lang.pick("Status", "Status"), false),
                    ("", false),
                ];
                widgets::list_header(ui, &pal, &titles, &widths);
            }
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for job in &jobs {
                    let mut checked = job.id.is_some_and(|id| self.selected.contains(&id));
                    let actions = print_row(ui, &pal, lang, &mut self.thumbs, job, Some(&mut checked));
                    if let Some(id) = job.id {
                        if checked {
                            self.selected.insert(id);
                        } else {
                            self.selected.remove(&id);
                        }
                    }
                    if actions.any() {
                        result = Some((job.id.unwrap_or(0), actions));
                    }
                }
            });
            ui.add_space(8.0);
            let total: i64 = jobs.iter().map(|job| job.total_cost_cents * job.copies()).sum();
            ui.label(
                RichText::new(format!("{} {}  \u{00b7}  {}", jobs.len(), self.print_word(jobs.len() as i64), format::money(total)))
                    .size(12.5)
                    .color(pal.muted),
            );
            if let Some((id, actions)) = result {
                self.apply_row_actions(id, actions);
            }
        }

        if choose_import {
            self.choose_and_import();
        }
        if start_wizard {
            self.start_wizard();
        }
    }

    fn apply_row_actions(&mut self, id: i64, actions: RowActions) {
        if let Some(quantity) = actions.quantity {
            match self.db.set_print_quantity(id, quantity) {
                Ok(_) => self.refresh_prints(),
                Err(error) => self.toast(error, ToastKind::Error),
            }
        }
        if let Some(status) = actions.status {
            match self.db.update_print_status(id, status) {
                Ok(()) => self.refresh_prints(),
                Err(error) => self.toast(error, ToastKind::Error),
            }
        }
        if actions.delete {
            self.confirm = Some(ConfirmAction::DeletePrint(id));
        }
        if actions.open {
            self.open_print_editor(id);
        }
    }

    fn selection_bar(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, start_wizard: &mut bool) {
        if self.selected.is_empty() {
            return;
        }
        let total: i64 = self.selected_prints().iter().map(|job| job.total_cost_cents * job.copies()).sum();
        let mut status = None;
        let mut clear = false;
        egui::Frame::none()
            .fill(pal.accent_soft)
            .rounding(8.0)
            .inner_margin(egui::Margin::symmetric(14.0, 8.0))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                    ui.label(
                        RichText::new(format!("{} {}, {}", self.selected.len(), self.t("geselecteerd", "selected"), format::money(total)))
                            .size(13.0)
                            .family(theme::bold())
                            .color(pal.text),
                    );
                    ui.add_space(6.0);
                    if theme::primary_small(ui, pal, self.t("Afrekenen", "Settle")).clicked() {
                        *start_wizard = true;
                    }
                    if theme::secondary_small(ui, pal, self.t("Voor afrekening bewaren", "Keep for settlement")).clicked() {
                        status = Some("selected");
                    }
                    if theme::secondary_small(ui, pal, self.t("Markeer afgerond", "Mark settled")).clicked() {
                        status = Some("paid");
                    }
                    clear = theme::ghost(ui, pal, self.t("Selectie wissen", "Clear selection")).clicked();
                });
            });
        ui.add_space(8.0);
        if clear {
            self.selected.clear();
        }
        if let Some(status) = status {
            self.bulk_status(status);
        }
    }
}

fn widgets_empty(app: &App, ui: &mut egui::Ui, pal: &theme::Palette, choose_import: &mut bool) {
    let filtered = !app.print_search.trim().is_empty() || !app.print_status.is_empty() || app.print_project != 0;
    let (title, body) = if filtered {
        (
            app.t("Geen prints gevonden", "No prints found"),
            app.t("Geen enkele print past bij deze filters.", "No print matches these filters."),
        )
    } else {
        (
            app.t("Nog geen prints", "No prints yet"),
            app.t(
                "Slice een model in Bambu Studio; het verschijnt hier vanzelf. Of importeer een gesliced 3MF-bestand.",
                "Slice a model in Bambu Studio and it appears here by itself. Or import a sliced 3MF file.",
            ),
        )
    };
    crate::pages::dashboard::empty_state(ui, pal, title, body, app.t("3MF importeren", "Import 3MF"), choose_import);
}

#[derive(Default)]
pub struct RowActions {
    pub open: bool,
    pub delete: bool,
    pub status: Option<&'static str>,
    pub quantity: Option<i64>,
}

impl RowActions {
    fn any(&self) -> bool {
        self.open || self.delete || self.status.is_some() || self.quantity.is_some()
    }
}

/// Column widths by available space: full table, or name and cost only.
fn row_widths(width: f32, editable: bool) -> Vec<f32> {
    match (width >= 900.0, editable) {
        (true, true) => vec![22.0, 48.0, 2.2, 1.2, 74.0, 84.0, 78.0, 82.0, 134.0, 30.0],
        (true, false) => vec![48.0, 2.2, 1.2, 74.0, 84.0, 82.0, 134.0],
        (false, true) => vec![22.0, 48.0, 1.0, 84.0, 30.0],
        (false, false) => vec![48.0, 1.0, 84.0],
    }
}

/// One print in a list. With `checked` the row also shows selection, quantity
/// and the action menu; without it (overview) it only opens the print.
pub fn print_row(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    lang: Lang,
    thumbs: &mut Thumbs,
    job: &PrintJob,
    checked: Option<&mut bool>,
) -> RowActions {
    let mut actions = RowActions::default();
    let editable = checked.is_some();
    let open = job.invoice_id.is_none();
    let widths = row_widths(ui.available_width(), editable);
    let wide = widths.len() > 5;
    let marked = checked.as_ref().is_some_and(|value| **value);
    let (rect, response) = widgets::list_row(ui, pal, 62.0, marked);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &job.name));
    actions.open = response.clicked();
    let mut cells = widgets::columns(rect, &widths).into_iter();
    let mut next = || cells.next().unwrap_or(rect);

    if let Some(checked) = checked {
        widgets::cell(ui, next(), false, |ui| {
            if open {
                ui.add(egui::Checkbox::without_text(checked));
            }
        });
    }
    widgets::cell(ui, next(), false, |ui| thumbnail(ui, thumbs, &job.thumbnail_path, 48.0, pal));

    let area = next();
    let mut meta = Vec::new();
    if !job.project_name.trim().is_empty() {
        meta.push(job.project_name.trim().to_string());
    }
    meta.push(format::date(&job.imported_at));
    if !wide {
        meta.push(format::grams(job.total_grams * job.copies() as f64));
        meta.push(format::duration_for(job.print_time_seconds, lang));
    }
    let middle = area.center().y;
    widgets::text_cell(ui, area.with_max_y(middle + 1.0).with_min_y(middle - 21.0), false, &job.name, 13.5, true, pal.text);
    widgets::text_cell(ui, area.with_min_y(middle + 1.0).with_max_y(middle + 19.0), false, &meta.join("  \u{00b7}  "), 12.0, false, pal.muted);

    if wide {
        let area = next();
        widgets::cell(ui, area.with_max_y(middle - 1.0).with_min_y(middle - 15.0), false, |ui| {
            theme::layer_bar(ui, pal, &job.colors, area.width().min(150.0), 8.0);
        });
        widgets::text_cell(ui, area.with_min_y(middle).with_max_y(middle + 18.0), false, &job.materials_summary, 12.0, false, pal.muted);
        widgets::text_cell(ui, next(), true, &format::grams(job.total_grams), 13.0, false, pal.text);
        widgets::text_cell(ui, next(), true, &format::duration_for(job.print_time_seconds, lang), 13.0, false, pal.text);
        if editable {
            widgets::cell(ui, next(), false, |ui| quantity_control(ui, pal, lang, job, &mut actions));
        }
    }
    widgets::text_cell(ui, next(), true, &format::money(job.total_cost_cents * job.copies()), 13.5, true, pal.text);
    if wide {
        widgets::cell(ui, next(), false, |ui| {
            theme::status_pill(ui, pal, &job.status, crate::i18n::status_text(lang, &job.status));
        });
    }
    if editable {
        widgets::cell(ui, next(), true, |ui| {
            widgets::more_menu(ui, pal, |ui| {
                if ui.button(lang.pick("Details openen", "Open details")).clicked() {
                    actions.open = true;
                    ui.close_menu();
                }
                if open {
                    if ui.button(lang.pick("Voor afrekening bewaren", "Keep for settlement")).clicked() {
                        actions.status = Some("selected");
                        ui.close_menu();
                    }
                    if ui.button(lang.pick("Markeer afgerond", "Mark settled")).clicked() {
                        actions.status = Some("paid");
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button(RichText::new(lang.pick("Verwijderen", "Delete")).color(pal.danger)).clicked() {
                        actions.delete = true;
                        ui.close_menu();
                    }
                } else {
                    ui.label(
                        RichText::new(format!("{} {}", lang.pick("Op afrekening", "On statement"), job.invoice_number))
                            .size(12.0)
                            .color(pal.muted),
                    );
                }
            });
        });
    }
    actions
}

fn quantity_control(ui: &mut egui::Ui, pal: &theme::Palette, lang: Lang, job: &PrintJob, actions: &mut RowActions) {
    ui.spacing_mut().item_spacing.x = 2.0;
    ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
    let editable = job.invoice_id.is_none();
    for (text, change) in [("\u{2212}", -1), ("+", 1)] {
        if change == 1 {
            ui.add_sized(
                Vec2::new(22.0, 24.0),
                egui::Label::new(
                    RichText::new(job.quantity.to_string())
                        .size(13.0)
                        .family(theme::bold())
                        .color(if job.quantity > 1 { pal.text } else { pal.muted }),
                )
                .selectable(false),
            );
        }
        let allowed = editable && (1..=999).contains(&(job.quantity + change));
        let button = egui::Button::new(RichText::new(text).size(13.0)).frame(false).min_size(Vec2::splat(24.0));
        let hint = lang.pick("Aantal identieke exemplaren", "Number of identical copies");
        if ui.add_enabled(allowed, button).on_hover_text(hint).clicked() {
            actions.quantity = Some(job.quantity + change);
        }
    }
}
