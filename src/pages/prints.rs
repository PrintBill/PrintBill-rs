//! Print history with filters, selection and a clear table.

use eframe::egui;
use egui::{Color32, RichText, Sense, Vec2};
use egui_extras::{Column, TableBuilder};

use crate::app::{page_header, thumbnail, App, ConfirmAction, Page};
use crate::format;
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
                "Klik op een print om gegevens, filament en kosten aan te passen",
                "Click a print to edit details, filament and costs",
            ),
            |ui| {
                if theme::primary(ui, &pal, self.t("Nieuwe afrekening", "New statement")).clicked() {
                    start_wizard = true;
                }
                if theme::secondary(ui, &pal, self.t("3MF importeren", "Import 3MF")).clicked() {
                    choose_import = true;
                }
            },
        );

        // Filters
        ui.horizontal_wrapped(|ui| {
            let hint = self.t("Zoek op naam, project of document", "Search by name, project or document");
            let search = ui.add(
                egui::TextEdit::singleline(&mut self.print_search)
                    .hint_text(hint)
                    .desired_width(300.0)
                    .margin(Vec2::new(10.0, 7.0)),
            );
            if search.changed() {
                self.reload_prints();
            }
            ui.add_space(2.0);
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
            ui.add_space(6.0);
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
                .width(190.0)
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
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} {}",
                        self.prints.len(),
                        self.print_word(self.prints.len() as i64)
                    ))
                    .size(10.5)
                    .color(pal.muted),
                );
            });
        });
        ui.add_space(10.0);

        // Bulk selection bar
        if !self.selected.is_empty() {
            let selected_count = self.selected.len();
            let mut clear = false;
            let mut mark_selected = false;
            let mut mark_paid = false;
            egui::Frame::none()
                .fill(pal.accent_soft)
                .rounding(12.0)
                .stroke(egui::Stroke::new(1.0, pal.accent.gamma_multiply(0.35)))
                .inner_margin(egui::Margin::symmetric(14.0, 9.0))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} {}",
                                selected_count,
                                self.t("geselecteerd", "selected")
                            ))
                            .size(12.0)
                            .family(theme::bold())
                            .color(pal.accent_dark),
                        );
                        ui.add_space(6.0);
                        if theme::secondary_small(ui, &pal, self.t("Voor afrekening", "For settlement")).clicked() {
                            mark_selected = true;
                        }
                        if theme::secondary_small(ui, &pal, self.t("Markeer afgerond", "Mark settled")).clicked() {
                            mark_paid = true;
                        }
                        if theme::ghost(ui, &pal, self.t("Selectie wissen", "Clear selection")).clicked() {
                            clear = true;
                        }
                        if theme::primary_small(ui, &pal, self.t("Nieuwe afrekening", "New statement")).clicked() {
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
            ui.add_space(10.0);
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
                        "Pas de filters aan of importeer een nieuw 3MF-bestand.",
                        "Change the filters or import a new 3MF file.",
                    ),
                    self.t("3MF importeren", "Import 3MF"),
                    &mut choose_import,
                );
            });
        } else {
            let jobs = self.prints.clone();
            let mut selected = self.selected.clone();
            let mut open_id: Option<i64> = None;
            let mut quantity_change: Option<(i64, i64)> = None;
            let mut toggle_selection: Option<(i64, bool)> = None;
            let mut quick_status: Option<(i64, String)> = None;
            let mut delete_id: Option<i64> = None;

            let card_width = ui.available_width();
            egui::Frame::none()
                .fill(pal.surface)
                .rounding(14.0)
                .stroke(egui::Stroke::new(1.0, pal.border))
                .inner_margin(egui::Margin::symmetric(14.0, 8.0))
                .show(ui, |ui| {
                    theme::constrain_width(ui, (card_width - 28.0).max(120.0));
                    egui::ScrollArea::horizontal()
                        .id_salt("prints_table")
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.set_min_width(820.0);
                            TableBuilder::new(ui)
                        .striped(false)
                        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                        .column(Column::exact(28.0))
                        .column(Column::remainder().at_least(230.0))
                        .column(Column::exact(78.0))
                        .column(Column::exact(74.0))
                        .column(Column::exact(70.0))
                        .column(Column::exact(96.0))
                        .column(Column::exact(86.0))
                        .column(Column::exact(108.0))
                        .column(Column::exact(30.0))
                        .header(30.0, |mut header| {
                            for title in ["", self.t("Print", "Print"), self.t("Materiaal", "Material"), self.t("Gewicht", "Weight"), self.t("Tijd", "Time"), self.t("Aantal", "Qty"), self.t("Kosten", "Cost"), self.t("Status", "Status"), ""] {
                                header.col(|ui| {
                                    if !title.is_empty() {
                                        theme::small_label(ui, title, &pal);
                                    }
                                });
                            }
                        })
                        .body(|mut body| {
                            body.rows(52.0, jobs.len(), |mut row| {
                                let index = row.index();
                                let job = &jobs[index];
                                let job_id = job.id.unwrap_or(0);
                                row.col(|ui| {
                                    let mut checked = selected.contains(&job_id);
                                    if ui.add(egui::Checkbox::without_text(&mut checked)).changed() {
                                        toggle_selection = Some((job_id, checked));
                                    }
                                });
                                row.col(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    thumbnail(ui, &mut self.thumbs, &job.thumbnail_path, 34.0, &pal);
                                    ui.vertical(|ui| {
                                        let label = ui.add(
                                            egui::Label::new(
                                                RichText::new(&job.name)
                                                    .size(12.6)
                                                    .family(theme::bold())
                                                    .color(pal.text),
                                            )
                                            .sense(Sense::click()),
                                        );
                                        if label.clicked() {
                                            open_id = Some(job_id);
                                        }
                                        if label.hovered() {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        let sub = if !job.project_name.is_empty() {
                                            format!("{}  \u{00b7}  {}", job.project_name, format::date(&job.imported_at))
                                        } else {
                                            format::date(&job.imported_at)
                                        };
                                        ui.label(RichText::new(sub).size(10.0).color(pal.muted));
                                    });
                                });
                                row.col(|ui| {
                                    let material = if job.materials_summary.is_empty() {
                                        "\u{2014}".to_string()
                                    } else {
                                        job.materials_summary.clone()
                                    };
                                    ui.label(RichText::new(material).size(11.0).color(pal.muted));
                                });
                                row.col(|ui| {
                                    ui.label(
                                        RichText::new(format::grams(job.total_grams))
                                            .size(11.5)
                                            .color(pal.text),
                                    );
                                });
                                row.col(|ui| {
                                    ui.label(
                                        RichText::new(self.duration_text(job.print_time_seconds))
                                            .size(11.5)
                                            .color(pal.muted),
                                    );
                                });
                                row.col(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 2.0;
                                        if ui
                                            .add_enabled(
                                                job.quantity > 1 && job.invoice_id.is_none(),
                                                egui::Button::new("-").frame(false).min_size(Vec2::new(18.0, 24.0)),
                                            )
                                            .clicked()
                                        {
                                            quantity_change = Some((job_id, job.quantity - 1));
                                        }
                                        ui.label(
                                            RichText::new(job.quantity.to_string())
                                                .size(12.0)
                                                .family(theme::bold())
                                                .color(if job.quantity > 1 { pal.text } else { pal.muted }),
                                        );
                                        if ui
                                            .add_enabled(
                                                job.quantity < 999 && job.invoice_id.is_none(),
                                                egui::Button::new("+").frame(false).min_size(Vec2::new(18.0, 24.0)),
                                            )
                                            .clicked()
                                        {
                                            quantity_change = Some((job_id, job.quantity + 1));
                                        }
                                    });
                                });
                                row.col(|ui| {
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(format::money(job.effective_total_cost_cents()))
                                                .size(12.2)
                                                .family(theme::bold())
                                                .color(pal.text),
                                        );
                                    });
                                });
                                row.col(|ui| {
                                    theme::status_pill(ui, &pal, &job.status, self.status_label(&job.status));
                                });
                                row.col(|ui| {
                                    ui.menu_button("...", |ui| {
                                        ui.set_min_width(170.0);
                                        if ui.button(self.t("Openen", "Open")).clicked() {
                                            open_id = Some(job_id);
                                            ui.close_menu();
                                        }
                                        if job.invoice_id.is_none() {
                                            if ui.button(self.t("Selecteren", "Select")).clicked() {
                                                quick_status = Some((job_id, "selected".to_string()));
                                                ui.close_menu();
                                            }
                                            if ui.button(self.t("Markeer afgerond", "Mark settled")).clicked() {
                                                quick_status = Some((job_id, "paid".to_string()));
                                                ui.close_menu();
                                            }
                                            if let Some(filament) = job.missing_price_filaments().first() {
                                                let _ = filament;
                                            }
                                            if ui.button(self.t("Verwijderen", "Delete")).clicked() {
                                                delete_id = Some(job_id);
                                                ui.close_menu();
                                            }
                                        }
                                        if !job.invoice_number.is_empty() {
                                            ui.label(
                                                RichText::new(&job.invoice_number)
                                                    .size(10.5)
                                                    .color(pal.muted),
                                            );
                                        }
                                    });
                                });
                            });
                        });
                        });
                });
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(self.t(
                            "Tip: met het aantal pas je identieke exemplaren aan. De kosten schalen mee.",
                            "Tip: the quantity sets identical copies. Costs scale with it.",
                        ))
                        .size(10.5)
                        .color(pal.muted),
                    )
                    .wrap(),
                );
                if theme::ghost(ui, &pal, self.t("Naar afrekeningen", "Go to statements")).clicked() {
                    self.page = Page::Invoices;
                }
            });

            self.selected = selected;
            if let Some((id, checked)) = toggle_selection {
                if checked {
                    self.selected.insert(id);
                } else {
                    self.selected.remove(&id);
                }
            }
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
        let _ = Color32::BLACK;
    }
}
