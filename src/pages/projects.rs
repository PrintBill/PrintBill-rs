//! Projects: group prints per assignment and show their totals.

use eframe::egui;
use egui::{RichText, Vec2};

use crate::app::{page_header, App, ConfirmAction, Page};
use crate::format;
use crate::theme;

impl App {
    pub fn page_projects(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal.clone();
        let mut create = false;
        let mut edit: Option<i64> = None;
        let mut remove: Option<i64> = None;
        let mut view: Option<i64> = None;
        page_header(
            ui,
            &pal,
            self.t("Projecten", "Projects"),
            self.t("Groepeer prints per opdracht, klas of klant", "Group prints per assignment, class or customer"),
            |ui| {
                if theme::primary(ui, &pal, self.t("Nieuw project", "New project")).clicked() {
                    create = true;
                }
            },
        );

        ui.horizontal_wrapped(|ui| {
            let hint = self.t("Zoek op naam, school of nummer", "Search by name, school or number");
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.project_search)
                    .hint_text(hint)
                    .desired_width(320.0)
                    .margin(Vec2::new(10.0, 7.0)),
            );
            if response.changed() {
                self.projects = self.db.list_projects(&self.project_search);
            }
            ui.label(
                RichText::new(format!("{} {}", self.projects.len(), self.t("projecten", "projects")))
                    .size(10.5)
                    .color(pal.muted),
            );
        });
        ui.add_space(14.0);

        if self.projects.is_empty() {
            let full = ui.available_width();
            theme::card(&pal).show(ui, |ui| {
                theme::constrain_width(ui, theme::card_content_width(full));
                ui.vertical_centered(|ui| {
                    ui.add_space(14.0);
                    ui.label(
                        RichText::new(self.t("Nog geen projecten", "No projects yet"))
                            .size(15.0)
                            .family(theme::bold())
                            .color(pal.text),
                    );
                    ui.label(
                        RichText::new(self.t(
                            "Maak een project om verwante prints samen te bewaren en af te rekenen.",
                            "Create a project to keep related prints together and settle them.",
                        ))
                        .size(11.5)
                        .color(pal.muted),
                    );
                    ui.add_space(10.0);
                    if theme::primary(ui, &pal, self.t("Eerste project maken", "Create first project")).clicked() {
                        create = true;
                    }
                    ui.add_space(14.0);
                });
            });
        } else {
            let projects = self.projects.clone();
            let gap = 12.0;
            let available = ui.available_width();
            let cols = if available >= 960.0 {
                3
            } else if available >= 640.0 {
                2
            } else {
                1
            };
            let width = ((available - gap * (cols as f32 - 1.0)) / cols as f32).floor();
            for chunk in projects.chunks(cols) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for project in chunk {
                        let mut open = false;
                        let mut edit_clicked = false;
                        let mut delete_clicked = false;
                        egui::Frame::none()
                            .fill(pal.surface)
                            .rounding(14.0)
                            .stroke(egui::Stroke::new(1.0, pal.border))
                            .inner_margin(egui::Margin::same(16.0))
                            .show(ui, |ui| {
                                theme::constrain_width(ui, width - 32.0);
                                ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), egui::Sense::hover());
                                    ui.painter().rect_filled(rect, 9.0, pal.accent_soft);
                                    ui.painter().text(
                                        rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        project
                                            .name
                                            .chars()
                                            .next()
                                            .unwrap_or('P')
                                            .to_uppercase()
                                            .to_string(),
                                        egui::FontId::new(14.0, theme::bold()),
                                        pal.accent_dark,
                                    );
                                    ui.add_space(2.0);
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(&project.name)
                                                .size(13.5)
                                                .family(theme::bold())
                                                .color(pal.text),
                                        );
                                        let sub = if !project.project_number.is_empty() {
                                            format!("#{}", project.project_number)
                                        } else if !project.school.is_empty() {
                                            project.school.clone()
                                        } else {
                                            self.t("Geen nummer", "No number").to_string()
                                        };
                                        ui.label(RichText::new(sub).size(10.0).color(pal.muted));
                                    });
                                });
                                ui.add_space(8.0);
                                if !project.description.is_empty() {
                                    let text = if project.description.chars().count() > 90 {
                                        format!("{}...", project.description.chars().take(87).collect::<String>())
                                    } else {
                                        project.description.clone()
                                    };
                                    ui.label(RichText::new(text).size(10.5).color(pal.muted));
                                } else if !project.class_name.is_empty() {
                                    ui.label(
                                        RichText::new(&project.class_name).size(10.5).color(pal.muted),
                                    );
                                }
                                ui.add_space(10.0);
                                theme::divider(ui, &pal);
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        theme::small_label(ui, self.t("Prints", "Prints"), &pal);
                                        ui.label(
                                            RichText::new(project.print_count.to_string())
                                                .size(14.0)
                                                .family(theme::bold())
                                                .color(pal.text),
                                        );
                                    });
                                    ui.add_space(18.0);
                                    ui.vertical(|ui| {
                                        theme::small_label(ui, self.t("Gewicht", "Weight"), &pal);
                                        ui.label(
                                            RichText::new(format::grams(project.total_grams))
                                                .size(14.0)
                                                .family(theme::bold())
                                                .color(pal.text),
                                        );
                                    });
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.vertical(|ui| {
                                            theme::small_label(ui, self.t("Kosten", "Cost"), &pal);
                                            ui.label(
                                                RichText::new(format::money(project.total_cost_cents))
                                                    .size(14.0)
                                                    .family(theme::bold())
                                                    .color(pal.accent_dark),
                                            );
                                        });
                                    });
                                });
                                ui.add_space(10.0);
                                ui.horizontal(|ui| {
                                    if theme::primary_small(ui, &pal, self.t("Bekijk prints", "View prints")).clicked() {
                                        open = true;
                                    }
                                    if theme::secondary_small(ui, &pal, self.t("Bewerken", "Edit")).clicked() {
                                        edit_clicked = true;
                                    }
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if theme::danger(ui, &pal, self.t("Verwijderen", "Delete")).clicked() {
                                            delete_clicked = true;
                                        }
                                    });
                                });
                                });
                            });
                        if open {
                            if let Some(id) = project.id {
                                view = Some(id);
                            }
                        }
                        if edit_clicked {
                            edit = project.id;
                        }
                        if delete_clicked {
                            remove = project.id;
                        }
                    }
                    if chunk.len() < cols {
                        ui.add_space(width * (cols - chunk.len()) as f32);
                    }
                });
                ui.add_space(12.0);
            }
        }

        if create {
            self.open_project_editor(None);
        }
        if let Some(id) = edit {
            self.open_project_editor(Some(id));
        }
        if let Some(id) = remove {
            self.confirm = Some(ConfirmAction::DeleteProject(id));
        }
        if let Some(id) = view {
            self.print_project = id;
            self.print_status.clear();
            self.print_search.clear();
            self.page = Page::Prints;
            self.reload_prints();
        }
    }
}
