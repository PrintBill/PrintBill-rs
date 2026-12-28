//! Import page: slices from Bambu Studio, 3MF files and the import log.

use eframe::egui;
use egui::{RichText, Sense, Vec2};

use crate::app::{page_header, App};
use crate::format;
use crate::pages::settings_page::toggle_row;
use crate::pages::widgets;
use crate::theme;

impl App {
    pub fn page_import(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal.clone();
        let mut choose = false;
        page_header(
            ui,
            &pal,
            self.t("Importeren", "Import"),
            self.t(
                "Slices komen vanzelf uit Bambu Studio; bestanden van elders voeg je hier toe",
                "Slices arrive by themselves from Bambu Studio; add files from elsewhere here",
            ),
            |ui| {
                if theme::primary(ui, &pal, self.t("3MF-bestand kiezen", "Choose 3MF file")).clicked() {
                    choose = true;
                }
            },
        );

        let (color, state) = self.bambu_state();
        ui.horizontal(|ui| {
            widgets::section(ui, &pal, "Bambu Studio");
            ui.add_space(4.0);
            theme::dot(ui, color, 4.5);
            ui.label(RichText::new(state).size(12.5).color(pal.muted));
        });
        self.slice_history(ui, &pal, 8);
        ui.add_space(28.0);

        widgets::section(ui, &pal, self.t("Gesliced 3MF-bestand", "Sliced 3MF file"));
        self.drop_area(ui, &pal, &mut choose);
        ui.add_space(8.0);
        let mut value = self.settings.auto_import;
        let folder = self.settings.import_folder.clone();
        toggle_row(ui, &pal, self.t("Inkomende map automatisch verwerken", "Process the incoming folder automatically"), &folder, &mut value);
        if value != self.settings.auto_import {
            self.settings.auto_import = value;
            self.settings_draft.auto_import = value;
            if let Err(error) = self.settings.save(&self.db) {
                self.toast(crate::i18n::error_text(&error, self.lang), crate::app::ToastKind::Error);
            }
        }
        let waiting = crate::import::incoming_files(&self.paths).len();
        ui.horizontal_wrapped(|ui| {
            if theme::secondary_small(ui, &pal, self.t("Map openen", "Open folder")).clicked() {
                crate::app::open_in_explorer(std::path::Path::new(&folder));
            }
            if waiting > 0 {
                ui.label(RichText::new(format!("{waiting} {}", self.t("wachten", "waiting"))).size(12.5).color(pal.warning));
            }
            ui.label(
                RichText::new(self.t(
                    "Na de import verhuist het bestand naar de map Processed.",
                    "After the import the file moves to the Processed folder.",
                ))
                .size(12.0)
                .color(pal.muted),
            );
        });
        ui.add_space(28.0);

        widgets::section(ui, &pal, self.t("Importlogboek", "Import log"));
        self.import_log(ui, &pal);

        if choose {
            self.choose_and_import();
        }
    }

    fn drop_area(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, choose: &mut bool) {
        let hovering = ui.ctx().input(|input| !input.raw.hovered_files.is_empty());
        let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 116.0), Sense::click());
        let title = if hovering {
            self.t("Laat los om te importeren", "Release to import")
        } else {
            self.t("Sleep bestanden hierheen of klik om te kiezen", "Drop files here or click to choose")
        };
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, title));
        let active = hovering || response.hovered() || response.has_focus();
        ui.painter().rect_filled(rect, 10.0, if active { pal.accent_soft } else { pal.surface_alt });
        let corners = [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom(), rect.left_top()];
        let line = egui::Stroke::new(1.5, if active { pal.accent } else { theme::alpha(pal.muted, 130) });
        ui.painter().extend(egui::Shape::dashed_line(&corners, line, 7.0, 5.0));
        let center = rect.center();
        ui.painter().text(center - Vec2::new(0.0, 12.0), egui::Align2::CENTER_CENTER, title, egui::FontId::new(15.0, theme::bold()), pal.text);
        ui.painter().text(
            center + Vec2::new(0.0, 14.0),
            egui::Align2::CENTER_CENTER,
            self.t(
                ".3mf of .gcode.3mf uit Bambu Studio of OrcaSlicer, al gesliced",
                ".3mf or .gcode.3mf from Bambu Studio or OrcaSlicer, already sliced",
            ),
            egui::FontId::proportional(12.5),
            pal.muted,
        );
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            *choose = true;
        }
    }

    fn import_log(&mut self, ui: &mut egui::Ui, pal: &theme::Palette) {
        if self.events.is_empty() {
            ui.label(RichText::new(self.t("Nog geen bestanden geïmporteerd", "No files imported yet")).size(12.5).color(pal.muted));
            return;
        }
        let wide = ui.available_width() >= 640.0;
        let widths: &[f32] = if wide { &[1.0, 126.0, 112.0] } else { &[1.0, 112.0] };
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for event in &self.events {
                let (color, label) = match event.status.as_str() {
                    "imported" => (pal.success, self.t("Geïmporteerd", "Imported")),
                    "duplicate" => (pal.warning, self.t("Dubbel", "Duplicate")),
                    "skipped" => (pal.info, self.t("Overgeslagen", "Skipped")),
                    _ => (pal.danger, self.t("Fout", "Error")),
                };
                let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 54.0), Sense::hover());
                ui.painter().hline(rect.x_range(), rect.bottom(), egui::Stroke::new(1.0, theme::alpha(pal.border, 150)));
                let cells = widgets::columns(rect.shrink2(Vec2::new(10.0, 0.0)), widths);
                let (area, middle) = (cells[0], rect.center().y);
                let message = crate::i18n::error_text(&event.message, self.lang);
                widgets::text_cell(ui, area.with_max_y(middle).with_min_y(middle - 20.0), false, &event.file_name, 13.0, true, pal.text);
                widgets::cell(ui, area.with_min_y(middle).with_max_y(middle + 18.0), false, |ui| {
                    ui.add(egui::Label::new(RichText::new(&message).size(12.0).color(pal.muted)).truncate()).on_hover_text(&message);
                });
                if wide {
                    widgets::text_cell(ui, cells[1], false, &format::datetime(&event.created_at), 12.0, false, pal.muted);
                }
                widgets::cell(ui, cells[widths.len() - 1], false, |ui| theme::status_badge(ui, pal, color, label));
            }
        });
    }
}
