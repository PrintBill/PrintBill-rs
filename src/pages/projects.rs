//! Projects: group prints per assignment with their totals.

use eframe::egui;
use egui::RichText;

use crate::app::{page_header, App, ConfirmAction, Page};
use crate::format;
use crate::pages::widgets;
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

        ui.horizontal_wrapped(|ui| {
            let hint = self.t("Zoek op naam, school of nummer", "Search by name, school or number");
            if theme::search_field(ui, &pal, &mut self.project_search, hint, 300.0) {
                self.projects = self.db.list_projects(&self.project_search);
            }
            ui.label(
                RichText::new(format!("{} {}", self.projects.len(), self.t("projecten", "projects")))
                    .size(12.5)
                    .color(pal.muted),
            );
        });
        ui.add_space(8.0);

        if self.projects.is_empty() {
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
        } else {
            let wide = ui.available_width() >= 720.0;
            let widths: &[f32] = if wide { &[1.0, 92.0, 70.0, 90.0, 100.0, 30.0] } else { &[1.0, 90.0, 30.0] };
            if wide {
                let titles = [
                    (self.t("Project", "Project"), false),
                    (self.t("Datum", "Date"), false),
                    (self.t("Prints", "Prints"), true),
                    (self.t("Gewicht", "Weight"), true),
                    (self.t("Kosten", "Cost"), true),
                    ("", false),
                ];
                widgets::list_header(ui, &pal, &titles, widths);
            }
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for project in &self.projects {
                    let (rect, response) = widgets::list_row(ui, &pal, 60.0, false);
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &project.name));
                    if response.clicked() {
                        view = project.id;
                    }
                    let mut cells = widgets::columns(rect, widths).into_iter();
                    let mut next = || cells.next().unwrap_or(rect);
                    let mut details: Vec<String> = Vec::new();
                    if !project.project_number.is_empty() {
                        details.push(format!("#{}", project.project_number));
                    }
                    for text in [&project.school, &project.class_name, &project.description, &project.notes] {
                        if !text.trim().is_empty() {
                            details.push(text.trim().replace('\n', " "));
                        }
                    }
                    if details.is_empty() {
                        details.push(self.t("Geen omschrijving", "No description").to_string());
                    }
                    let area = next();
                    let middle = area.center().y;
                    widgets::text_cell(ui, area.with_max_y(middle + 1.0).with_min_y(middle - 21.0), false, &project.name, 14.0, true, pal.text);
                    widgets::text_cell(ui, area.with_min_y(middle + 1.0).with_max_y(middle + 19.0), false, &details.join("  \u{00b7}  "), 12.0, false, pal.muted);
                    if wide {
                        widgets::text_cell(ui, next(), false, &format::date(&project.project_date), 12.5, false, pal.muted);
                        widgets::text_cell(ui, next(), true, &project.print_count.to_string(), 13.0, false, pal.text);
                        widgets::text_cell(ui, next(), true, &format::grams(project.total_grams), 13.0, false, pal.text);
                    }
                    widgets::text_cell(ui, next(), true, &format::money(project.total_cost_cents), 13.5, true, pal.text);
                    widgets::cell(ui, next(), true, |ui| {
                        widgets::more_menu(ui, &pal, |ui| {
                            if ui.button(self.t("Bekijk prints", "View prints")).clicked() {
                                view = project.id;
                                ui.close_menu();
                            }
                            if ui.button(self.t("Bewerken", "Edit")).clicked() {
                                edit = project.id;
                                ui.close_menu();
                            }
                            if ui.button(RichText::new(self.t("Verwijderen", "Delete")).color(pal.danger)).clicked() {
                                remove = project.id;
                                ui.close_menu();
                            }
                        });
                    });
                }
            });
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
