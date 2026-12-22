//! Projects: group prints per assignment and show their totals as case files.

use eframe::egui;
use egui::{Color32, RichText, Sense, Vec2};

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
            self.t(
                "Groepeer prints per opdracht, klas of klant",
                "Group prints per assignment, class or customer",
            ),
            |ui| {
                if theme::primary(ui, &pal, self.t("Nieuw project", "New project")).clicked() {
                    create = true;
                }
            },
        );

        let full = ui.available_width();
        theme::plain_card(&pal).show(ui, |ui| {
            theme::constrain_width(ui, (full - 32.0).max(160.0));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                let hint = self.t("Zoek op naam, school of nummer", "Search by name, school or number");
                if theme::search_field(ui, &pal, &mut self.project_search, hint, 320.0) {
                    self.projects = self.db.list_projects(&self.project_search);
                }
                ui.label(
                    RichText::new(format!("{} {}", self.projects.len(), self.t("projecten", "projects")))
                        .size(11.5)
                        .color(pal.muted),
                );
            });
        });
        ui.add_space(14.0);

        if self.projects.is_empty() {
            let full = ui.available_width();
            theme::card(&pal).show(ui, |ui| {
                theme::constrain_width(ui, theme::card_content_width(full));
                crate::pages::dashboard::empty_state(
                    ui,
                    &pal,
                    self.t("Nog geen projecten", "No projects yet"),
                    self.t(
                        "Maak een project om verwante prints samen te bewaren en af te rekenen.",
                        "Create a project to keep related prints together and settle them.",
                    ),
                    self.t("Eerste project maken", "Create first project"),
                    &mut create,
                );
            });
        } else {
            let projects = self.projects.clone();
            let gap = 16.0;
            let available = ui.available_width();
            let cols = if available >= 980.0 {
                3
            } else if available >= 650.0 {
                2
            } else {
                1
            };
            let width = ((available - gap * (cols as f32 - 1.0)) / cols as f32).floor();
            for (chunk_index, chunk) in projects.chunks(cols).enumerate() {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (offset, project) in chunk.iter().enumerate() {
                        let index = chunk_index * cols + offset + 1;
                        let mut open = false;
                        let mut edit_clicked = false;
                        let mut delete_clicked = false;
                        project_card(
                            ui,
                            &pal,
                            project,
                            index,
                            width,
                            self,
                            &mut open,
                            &mut edit_clicked,
                            &mut delete_clicked,
                        );
                        if open {
                            view = project.id;
                        }
                        if edit_clicked {
                            edit = project.id;
                        }
                        if delete_clicked {
                            remove = project.id;
                        }
                    }
                });
                ui.add_space(gap);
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

#[allow(clippy::too_many_arguments)]
fn project_card(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    project: &crate::models::Project,
    index: usize,
    width: f32,
    app: &App,
    open: &mut bool,
    edit_clicked: &mut bool,
    delete_clicked: &mut bool,
) {
    let inner_w = (width - 2.0).max(160.0);
    egui::Frame::none()
        .fill(pal.surface)
        .rounding(10.0)
        .stroke(egui::Stroke::new(1.0, pal.border))
        .show(ui, |ui| {
            ui.vertical(|ui| {
            theme::constrain_width(ui, inner_w);
            // Case-file header band
            egui::Frame::none()
                .fill(pal.surface_alt)
                .rounding(egui::Rounding {
                    nw: 9.0,
                    ne: 9.0,
                    sw: 0.0,
                    se: 0.0,
                })
                .inner_margin(egui::Margin::symmetric(16.0, 12.0))
                .show(ui, |ui| {
                    theme::constrain_width(ui, (inner_w - 32.0).max(120.0));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                        ui.painter().rect_filled(rect, 8.0, pal.ink);
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            format!("{:02}", index),
                            egui::FontId::new(12.0, theme::bold()),
                            pal.brand_cyan,
                        );
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(&project.name)
                                    .size(14.2)
                                    .family(theme::bold())
                                    .color(pal.text),
                            );
                            let mut sub: Vec<String> = Vec::new();
                            if !project.project_number.is_empty() {
                                sub.push(format!("#{}", project.project_number));
                            }
                            if !project.school.is_empty() {
                                sub.push(project.school.clone());
                            }
                            if !project.class_name.is_empty() {
                                sub.push(project.class_name.clone());
                            }
                            if sub.is_empty() {
                                sub.push(format::date(&project.project_date));
                            }
                            ui.label(
                                RichText::new(sub.join("  \u{00b7}  "))
                                    .size(11.0)
                                    .color(pal.muted),
                            );
                        });
                    });
                });
            let body_w = (inner_w - 32.0).max(120.0);
            egui::Frame::none()
                .inner_margin(egui::Margin::symmetric(16.0, 14.0))
                .show(ui, |ui| {
                    theme::constrain_width(ui, body_w);
                    let description = if !project.description.trim().is_empty() {
                        project.description.trim().to_string()
                    } else if !project.notes.trim().is_empty() {
                        project.notes.trim().to_string()
                    } else {
                        app.t("Geen omschrijving", "No description").to_string()
                    };
                    let short = if description.chars().count() > 108 {
                        format!("{}...", description.chars().take(105).collect::<String>())
                    } else {
                        description
                    };
                    ui.add(
                        egui::Label::new(RichText::new(short).size(11.8).color(pal.muted)).wrap(),
                    );
                    ui.add_space(12.0);
                    theme::divider(ui, pal);
                    ui.add_space(10.0);
                    let col_w = (body_w - 16.0) / 3.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        metric(ui, pal, app.t("Prints", "Prints"), &project.print_count.to_string(), col_w, pal.text);
                        metric(ui, pal, app.t("Gewicht", "Weight"), &format::grams(project.total_grams), col_w, pal.text);
                        metric(ui, pal, app.t("Kosten", "Cost"), &format::money(project.total_cost_cents), col_w, pal.accent_dark);
                    });
                    ui.add_space(12.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                        if theme::primary_small(ui, pal, app.t("Bekijk prints", "View prints")).clicked() {
                            *open = true;
                        }
                        if theme::secondary_small(ui, pal, app.t("Bewerken", "Edit")).clicked() {
                            *edit_clicked = true;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let response = ui.add(
                                egui::Button::new(
                                    RichText::new(app.t("Verwijderen", "Delete"))
                                        .size(11.8)
                                        .family(theme::bold())
                                        .color(pal.danger),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(egui::Stroke::NONE)
                                .rounding(6.0)
                                .min_size(Vec2::new(0.0, 30.0)),
                            );
                            if response.clicked() {
                                *delete_clicked = true;
                            }
                        });
                    });
                });
            });
        });
}

fn metric(ui: &mut egui::Ui, pal: &theme::Palette, label: &str, value: &str, width: f32, color: Color32) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            theme::constrain_width(ui, width);
            ui.label(
                RichText::new(label.to_uppercase())
                    .size(9.3)
                    .family(theme::bold())
                    .color(pal.muted),
            );
            ui.add(
                egui::Label::new(
                    RichText::new(value)
                        .size(13.5)
                        .family(theme::bold())
                        .color(color),
                )
                .truncate(),
            );
        },
    );
}
