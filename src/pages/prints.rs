//! Print history: an integrated filter bar, a responsive list and a contextual
//! action strip for the focused print.

use eframe::egui;
use egui::{Color32, RichText, Sense, Vec2};

use crate::app::{page_header, thumbnail, App, ConfirmAction, Page, Thumbs};
use crate::format;
use crate::i18n::Lang;
use crate::models::{status_label, status_label_en, PrintJob};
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
            self.t(
                "Klik op een print voor acties of open de details om aan te passen",
                "Click a print for actions or open the details to edit",
            ),
            |ui| {
                if theme::secondary(
                    ui,
                    &pal,
                    self.t("Gesliced 3MF importeren", "Import sliced 3MF"),
                )
                .clicked()
                {
                    choose_import = true;
                }
                if theme::primary(ui, &pal, self.t("Nieuwe afrekening", "New statement")).clicked() {
                    start_wizard = true;
                }
            },
        );

        // Filter bar: one calm surface for search, status, project and count.
        let full = ui.available_width();
        theme::plain_card(&pal).show(ui, |ui| {
            theme::constrain_width(ui, (full - 32.0).max(160.0));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                let hint = self.t(
                    "Zoek op naam, project of document",
                    "Search by name, project or document",
                );
                if theme::search_field(ui, &pal, &mut self.print_search, hint, 286.0) {
                    self.reload_prints();
                }
                ui.add_space(4.0);
                let statuses: [(&str, &str); 5] = [
                    ("", self.lang.pick("Alles", "All")),
                    ("open", self.lang.pick("Open", "Open")),
                    ("new", self.lang.pick("Nieuw", "New")),
                    ("selected", self.lang.pick("Geselecteerd", "Selected")),
                    ("paid", self.lang.pick("Afgerond", "Settled")),
                ];
                for (value, label) in statuses {
                    if theme::chip(ui, &pal, label, self.print_status == value).clicked() {
                        self.print_status = value.to_string();
                        self.reload_prints();
                    }
                }
                ui.add_space(4.0);
                let mut chosen_project = self.print_project;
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
                    .width(178.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut chosen_project, 0, self.t("Alle projecten", "All projects"));
                        ui.selectable_value(&mut chosen_project, -1, self.t("Zonder project", "No project"));
                        for project in self.projects.clone() {
                            if let Some(id) = project.id {
                                ui.selectable_value(&mut chosen_project, id, project.name);
                            }
                        }
                    });
                if chosen_project != self.print_project {
                    self.print_project = chosen_project;
                    self.reload_prints();
                }
                ui.label(
                    RichText::new(format!(
                        "{} {}",
                        self.prints.len(),
                        self.print_word(self.prints.len() as i64)
                    ))
                    .size(11.5)
                    .color(pal.muted),
                );
            });
        });
        ui.add_space(12.0);

        // Bulk action bar
        if !self.selected.is_empty() {
            let selected_count = self.selected.len();
            let mut clear = false;
            let mut mark_selected = false;
            let mut mark_paid = false;
            egui::Frame::none()
                .fill(pal.ink)
                .rounding(10.0)
                .inner_margin(egui::Margin::symmetric(16.0, 10.0))
                .show(ui, |ui| {
                    theme::constrain_width(ui, (ui.available_width()).max(160.0));
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                        ui.painter().circle_filled(rect.center(), 4.0, pal.brand_cyan);
                        ui.label(
                            RichText::new(format!(
                                "{} {}",
                                selected_count,
                                self.t("geselecteerd", "selected")
                            ))
                            .size(13.0)
                            .family(theme::bold())
                            .color(pal.sidebar_text),
                        );
                        ui.add_space(6.0);
                        if dark_button(ui, &pal, self.t("Voor afrekening", "For settlement"), false).clicked() {
                            mark_selected = true;
                        }
                        if dark_button(ui, &pal, self.t("Markeer afgerond", "Mark settled"), false).clicked() {
                            mark_paid = true;
                        }
                        if dark_button(ui, &pal, self.t("Selectie wissen", "Clear selection"), false).clicked() {
                            clear = true;
                        }
                        if dark_button(ui, &pal, self.t("Nieuwe afrekening", "New statement"), true).clicked() {
                            start_wizard = true;
                        }
                    });
                });
            if clear {
                self.selected.clear();
            }
            if mark_selected {
                self.bulk_status("selected");
            }
            if mark_paid {
                self.bulk_status("paid");
            }
            ui.add_space(12.0);
        }

        if self.prints.is_empty() {
            let full = ui.available_width();
            theme::card(&pal).show(ui, |ui| {
                theme::constrain_width(ui, theme::card_content_width(full));
                crate::pages::dashboard::empty_state(
                    ui,
                    &pal,
                    self.t("Geen prints gevonden", "No prints found"),
                    self.t(
                        "Pas de filters aan of importeer een gesliced 3MF-bestand.",
                        "Change the filters or import a sliced 3MF file.",
                    ),
                    self.t("Gesliced 3MF importeren", "Import sliced 3MF"),
                    &mut choose_import,
                );
            });
        } else {
            let jobs = self.prints.clone();
            let mut selected = self.selected.clone();
            let mut focus = self.print_focus;
            let mut open_id: Option<i64> = None;
            let mut quantity_change: Option<(i64, i64)> = None;
            let mut quick_status: Option<(i64, String)> = None;
            let mut delete_id: Option<i64> = None;
            let full = ui.available_width();
            let compact = full < 980.0;
            let panel_w = full.max(160.0);
            let content_w = (panel_w - 32.0).max(120.0);
            let lang = self.lang;
            let thumbs = &mut self.thumbs;

            let panel = egui::Frame::none()
                .fill(pal.surface)
                .rounding(12.0)
                .stroke(egui::Stroke::new(1.0, pal.border))
                .show(ui, |ui| {
                    theme::constrain_width(ui, panel_w);
                    if !compact {
                        column_header(ui, &pal, content_w, lang);
                    }
                    for (index, job) in jobs.iter().enumerate() {
                        if index > 0 {
                            theme::divider(ui, &pal);
                        }
                        let job_id = job.id.unwrap_or(0);
                        let focused = focus == Some(job_id);
                        let row_fill = if focused {
                            pal.accent_soft
                        } else {
                            Color32::TRANSPARENT
                        };
                        egui::Frame::none()
                            .fill(row_fill)
                            .inner_margin(egui::Margin::symmetric(16.0, 10.0))
                            .show(ui, |ui| {
                                ui.set_width(content_w);
                                ui.set_max_width(content_w);
                                if compact {
                                    compact_row(
                                        ui,
                                        &pal,
                                        lang,
                                        thumbs,
                                        job,
                                        content_w,
                                        &mut selected,
                                        &mut focus,
                                        &mut open_id,
                                        &mut quantity_change,
                                    );
                                } else {
                                    wide_row(
                                        ui,
                                        &pal,
                                        lang,
                                        thumbs,
                                        job,
                                        content_w,
                                        &mut selected,
                                        &mut focus,
                                        &mut open_id,
                                        &mut quantity_change,
                                    );
                                }
                                if focused {
                                    ui.add_space(8.0);
                                    action_strip(
                                        ui,
                                        &pal,
                                        lang,
                                        job,
                                        &mut focus,
                                        &mut open_id,
                                        &mut quick_status,
                                        &mut delete_id,
                                    );
                                }
                            });
                    }
                });
            let _ = panel;

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                theme::draw_icon(ui.painter(), rect.center(), theme::Icon::Alert, pal.muted);
                ui.add(
                    egui::Label::new(
                        RichText::new(self.t(
                            "Klik op een print om de acties te openen. Met het aantal pas je identieke exemplaren aan; de kosten schalen mee.",
                            "Click a print to open its actions. The quantity sets identical copies; costs scale with it.",
                        ))
                        .size(11.2)
                        .color(pal.muted),
                    )
                    .wrap(),
                );
                if theme::ghost(ui, &pal, &format!("{}  \u{2192}", self.t("Naar afrekeningen", "Go to statements"))).clicked() {
                    self.page = Page::Invoices;
                }
            });

            self.selected = selected;
            self.print_focus = focus;
            if let Some((id, quantity)) = quantity_change {
                match self.db.set_print_quantity(id, quantity) {
                    Ok(_) => self.refresh_prints(),
                    Err(error) => self.toast(error, crate::app::ToastKind::Error),
                }
            }
            if let Some((id, status)) = quick_status {
                match self.db.update_print_status(id, &status) {
                    Ok(()) => self.refresh_prints(),
                    Err(error) => self.toast(error, crate::app::ToastKind::Error),
                }
            }
            if let Some(id) = delete_id {
                self.confirm = Some(ConfirmAction::DeletePrint(id));
            }
            if let Some(id) = open_id {
                self.open_print_editor(id);
            }
        }

        if choose_import {
            self.choose_and_import();
        }
        if start_wizard {
            self.start_wizard();
        }
    }
}

fn column_header(ui: &mut egui::Ui, pal: &theme::Palette, content_w: f32, lang: Lang) {
    egui::Frame::none()
        .fill(pal.surface_alt)
        .inner_margin(egui::Margin::symmetric(16.0, 9.0))
        .show(ui, |ui| {
            ui.set_width(content_w);
            ui.set_max_width(content_w);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let fixed = 26.0 + 118.0 + 78.0 + 84.0 + 86.0 + 90.0 + 126.0 + 78.0;
                let name_cell = (content_w - fixed - 64.0).max(150.0);
                let titles: [(&str, f32, bool); 8] = [
                    ("", 26.0, false),
                    (lang.pick("Print", "Print"), name_cell, false),
                    (lang.pick("Materiaal", "Material"), 118.0, false),
                    (lang.pick("Gewicht", "Weight"), 78.0, false),
                    (lang.pick("Tijd", "Time"), 84.0, false),
                    (lang.pick("Aantal", "Qty"), 86.0, false),
                    (lang.pick("Kosten", "Cost"), 90.0, true),
                    (lang.pick("Status", "Status"), 126.0, false),
                ];
                for (index, (title, width, right)) in titles.into_iter().enumerate() {
                    if right {
                        ui.allocate_ui_with_layout(
                            Vec2::new(width, 18.0),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                theme::constrain_width(ui, width);
                                theme::small_label(ui, title, pal);
                            },
                        );
                    } else {
                        ui.allocate_ui_with_layout(
                            Vec2::new(width, 18.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                theme::constrain_width(ui, width);
                                if index == 1 {
                                    ui.add_space(54.0);
                                }
                                if !title.is_empty() {
                                    theme::small_label(ui, title, pal);
                                }
                            },
                        );
                    }
                }
                ui.allocate_ui_with_layout(
                    Vec2::new(78.0, 18.0),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        theme::constrain_width(ui, 78.0);
                    },
                );
            });
        });
}

fn name_click(ui: &mut egui::Ui, pal: &theme::Palette, job: &PrintJob, focus: &mut Option<i64>, open_id: &mut Option<i64>) {
    let label = ui.add(
        egui::Label::new(
            RichText::new(&job.name)
                .size(13.0)
                .family(theme::bold())
                .color(pal.text),
        )
        .sense(Sense::click()),
    );
    if label.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if label.clicked() {
        if let Some(id) = job.id {
            *focus = if *focus == Some(id) { None } else { Some(id) };
        }
    }
    if label.double_clicked() {
        *open_id = job.id;
    }
}

#[allow(clippy::too_many_arguments)]
fn wide_row(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    lang: Lang,
    thumbs: &mut Thumbs,
    job: &PrintJob,
    content_w: f32,
    selected: &mut std::collections::BTreeSet<i64>,
    focus: &mut Option<i64>,
    open_id: &mut Option<i64>,
    quantity_change: &mut Option<(i64, i64)>,
) {
    let job_id = job.id.unwrap_or(0);
    let fixed = 26.0 + 118.0 + 78.0 + 84.0 + 86.0 + 90.0 + 126.0 + 78.0;
    let name_cell = (content_w - fixed - 64.0).max(150.0);
    let name_w = (name_cell - 54.0).max(80.0);
    let focused = *focus == Some(job_id);
    egui::Frame::none()
        .show(ui, |ui| {
            ui.set_width(content_w);
            ui.set_max_width(content_w);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let mut checked = selected.contains(&job_id);
                let checkbox_changed = ui
                    .allocate_ui_with_layout(
                        Vec2::new(26.0, 28.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            theme::constrain_width(ui, 26.0);
                            ui.add(egui::Checkbox::without_text(&mut checked)).changed()
                        },
                    )
                    .inner;
                if checkbox_changed {
                    if checked {
                        selected.insert(job_id);
                    } else {
                        selected.remove(&job_id);
                    }
                }
                ui.allocate_ui_with_layout(
                    Vec2::new(name_cell, 46.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        theme::constrain_width(ui, name_cell);
                        ui.spacing_mut().item_spacing.x = 10.0;
                        thumbnail(ui, thumbs, &job.thumbnail_path, 44.0, pal);
                        ui.allocate_ui_with_layout(
                            Vec2::new(name_w, 44.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                theme::constrain_width(ui, name_w);
                                name_click(ui, pal, job, focus, open_id);
                                let sub = if !job.project_name.is_empty() {
                                    format!("{}  \u{00b7}  {}", job.project_name, format::date(&job.imported_at))
                                } else {
                                    format::date(&job.imported_at)
                                };
                                ui.add(
                                    egui::Label::new(RichText::new(sub).size(11.0).color(pal.muted))
                                        .truncate(),
                                );
                            },
                        );
                    },
                );
                cell_text(ui, 118.0, if job.materials_summary.is_empty() { "\u{2014}" } else { &job.materials_summary }, pal.muted, 11.5);
                cell_text(ui, 78.0, &format::grams(job.total_grams), pal.text, 12.0);
                cell_text(ui, 84.0, &duration_for(lang, job.print_time_seconds), pal.muted, 11.5);
                ui.allocate_ui_with_layout(
                    Vec2::new(86.0, 28.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        theme::constrain_width(ui, 86.0);
                        quantity_control(ui, pal, job, quantity_change);
                    },
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(90.0, 28.0),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        theme::constrain_width(ui, 90.0);
                        ui.label(
                            RichText::new(format::money(job.effective_total_cost_cents()))
                                .size(12.8)
                                .family(theme::bold())
                                .color(pal.text),
                        );
                    },
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(126.0, 28.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        theme::constrain_width(ui, 126.0);
                        theme::status_pill(ui, pal, &job.status, status_for(lang, &job.status));
                    },
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(78.0, 28.0),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        theme::constrain_width(ui, 78.0);
                        if theme::ghost(ui, pal, &format!("{} \u{2192}", lang.pick("Openen", "Open"))).clicked() {
                            *open_id = job.id;
                        }
                    },
                );
            });
        });
    let _ = focused;
}

#[allow(clippy::too_many_arguments)]
fn compact_row(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    lang: Lang,
    thumbs: &mut Thumbs,
    job: &PrintJob,
    content_w: f32,
    selected: &mut std::collections::BTreeSet<i64>,
    focus: &mut Option<i64>,
    open_id: &mut Option<i64>,
    quantity_change: &mut Option<(i64, i64)>,
) {
    let job_id = job.id.unwrap_or(0);
    let block_w = (content_w - 26.0 - 46.0 - 86.0 - 36.0).max(120.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let mut checked = selected.contains(&job_id);
        if ui.add(egui::Checkbox::without_text(&mut checked)).changed() {
            if checked {
                selected.insert(job_id);
            } else {
                selected.remove(&job_id);
            }
        }
        ui.add_space(2.0);
        thumbnail(ui, thumbs, &job.thumbnail_path, 44.0, pal);
        ui.allocate_ui_with_layout(
            Vec2::new(block_w, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                theme::constrain_width(ui, block_w);
                name_click(ui, pal, job, focus, open_id);
                let mut meta: Vec<String> = Vec::new();
                if !job.project_name.is_empty() {
                    meta.push(job.project_name.clone());
                }
                meta.push(format::date(&job.imported_at));
                if !job.materials_summary.is_empty() {
                    meta.push(job.materials_summary.clone());
                }
                meta.push(format::grams(job.total_grams));
                meta.push(duration_for(lang, job.print_time_seconds));
                ui.add(
                    egui::Label::new(RichText::new(meta.join("  \u{00b7}  ")).size(11.0).color(pal.muted))
                        .wrap(),
                );
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                    quantity_control(ui, pal, job, quantity_change);
                    theme::status_pill(ui, pal, &job.status, status_for(lang, &job.status));
                    ui.label(
                        RichText::new(format::money(job.effective_total_cost_cents()))
                            .size(13.0)
                            .family(theme::bold())
                            .color(pal.text),
                    );
                });
            },
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            if theme::ghost(ui, pal, &format!("{} \u{2192}", lang.pick("Openen", "Open"))).clicked() {
                *open_id = job.id;
            }
        });
    });
}

fn cell_text(ui: &mut egui::Ui, width: f32, text: &str, color: Color32, size: f32) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, 28.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            theme::constrain_width(ui, width);
            ui.add(
                egui::Label::new(RichText::new(text).size(size).color(color))
                    .truncate(),
            );
        },
    );
}

fn quantity_control(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    job: &PrintJob,
    quantity_change: &mut Option<(i64, i64)>,
) {
    let job_id = job.id.unwrap_or(0);
    let editable = job.invoice_id.is_none();
    ui.spacing_mut().item_spacing.x = 3.0;
    let minus = ui.add_enabled(
        job.quantity > 1 && editable,
        egui::Button::new(RichText::new("\u{2212}").size(13.0).color(pal.text))
            .frame(false)
            .min_size(Vec2::new(22.0, 24.0)),
    );
    if minus.clicked() {
        *quantity_change = Some((job_id, job.quantity - 1));
    }
    ui.label(
        RichText::new(job.quantity.to_string())
            .size(12.5)
            .family(theme::bold())
            .color(if job.quantity > 1 { pal.text } else { pal.muted }),
    );
    let plus = ui.add_enabled(
        job.quantity < 999 && editable,
        egui::Button::new(RichText::new("+").size(13.0).color(pal.text))
            .frame(false)
            .min_size(Vec2::new(22.0, 24.0)),
    );
    if plus.clicked() {
        *quantity_change = Some((job_id, job.quantity + 1));
    }
}

#[allow(clippy::too_many_arguments)]
fn action_strip(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    lang: Lang,
    job: &PrintJob,
    focus: &mut Option<i64>,
    open_id: &mut Option<i64>,
    quick_status: &mut Option<(i64, String)>,
    delete_id: &mut Option<i64>,
) {
    let job_id = job.id.unwrap_or(0);
    ui.horizontal(|ui| {
        ui.add_space(36.0);
        let strip_w = (ui.available_width()).max(160.0);
        egui::Frame::none()
            .fill(pal.surface)
            .rounding(8.0)
            .stroke(egui::Stroke::new(1.0, theme::alpha(pal.accent, 90)))
            .inner_margin(egui::Margin::symmetric(10.0, 6.0))
            .show(ui, |ui| {
                theme::constrain_width(ui, (strip_w - 20.0).max(120.0));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                    ui.label(
                        RichText::new(lang.pick("Acties", "Actions"))
                            .size(10.0)
                            .family(theme::bold())
                            .color(pal.muted),
                    );
                    ui.add_space(2.0);
                    if theme::primary_small(ui, pal, lang.pick("Openen", "Open")).clicked() {
                        *open_id = job.id;
                    }
                    if job.invoice_id.is_none() {
                        if theme::secondary_small(ui, pal, lang.pick("Voor afrekening", "For settlement")).clicked() {
                            *quick_status = Some((job_id, "selected".to_string()));
                        }
                        if theme::secondary_small(ui, pal, lang.pick("Markeer afgerond", "Mark settled")).clicked() {
                            *quick_status = Some((job_id, "paid".to_string()));
                        }
                        let remove = ui.add(
                            egui::Button::new(
                                RichText::new(lang.pick("Verwijderen", "Delete"))
                                    .size(12.0)
                                    .family(theme::bold())
                                    .color(pal.danger),
                            )
                            .fill(pal.soft(pal.danger))
                            .rounding(6.0)
                            .stroke(egui::Stroke::new(1.0, theme::alpha(pal.danger, 55)))
                            .min_size(Vec2::new(0.0, 30.0)),
                        );
                        if remove.clicked() {
                            *delete_id = Some(job_id);
                        }
                    } else if !job.invoice_number.is_empty() {
                        ui.label(
                            RichText::new(format!(
                                "{} {}",
                                lang.pick("Op afrekening", "On statement"),
                                job.invoice_number
                            ))
                            .size(11.2)
                            .color(pal.muted),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::ghost(ui, pal, &format!("{} \u{00d7}", lang.pick("Sluiten", "Close"))).clicked() {
                            *focus = None;
                        }
                    });
                });
            });
    });
}

fn duration_for(lang: Lang, seconds: i64) -> String {
    match lang {
        Lang::Nl => format::duration(seconds),
        Lang::En => format::duration_en(seconds),
    }
}

fn status_for(lang: Lang, status: &str) -> &'static str {
    match lang {
        Lang::Nl => status_label(status),
        Lang::En => status_label_en(status),
    }
}

fn dark_button(ui: &mut egui::Ui, pal: &theme::Palette, text: &str, filled: bool) -> egui::Response {
    let (fill, stroke, color) = if filled {
        (pal.accent, egui::Stroke::NONE, theme::on_accent(pal.accent))
    } else {
        (
            theme::alpha(Color32::WHITE, 14),
            egui::Stroke::new(1.0, theme::alpha(Color32::WHITE, 36)),
            pal.sidebar_text,
        )
    };
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .size(12.0)
                .family(theme::bold())
                .color(color),
        )
        .fill(fill)
        .stroke(stroke)
        .rounding(6.0)
        .min_size(Vec2::new(0.0, 30.0)),
    )
}
