//! Import page: drop zone, folder watch and the import log.

use eframe::egui;
use egui::{RichText, Sense, Vec2};

use crate::app::{page_header, App};
use crate::format;
use crate::theme;

impl App {
    pub fn page_import(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal.clone();
        let mut choose = false;
        let mut open_incoming = false;
        page_header(
            ui,
            &pal,
            self.t("Importeren", "Import"),
            self.t(
                "Sleep 3MF-bestanden in het venster of kies ze hieronder",
                "Drop 3MF files on the window or choose them below",
            ),
            |ui| {
                if theme::primary(ui, &pal, self.t("Kies bestanden", "Choose files")).clicked() {
                    choose = true;
                }
                if theme::secondary(ui, &pal, self.t("Open Incoming", "Open Incoming")).clicked() {
                    open_incoming = true;
                }
            },
        );

        let hovering = ui.ctx().input(|input| !input.raw.hovered_files.is_empty());
        let border_color = if hovering { pal.accent } else { pal.border };
        egui::Frame::none()
            .fill(if hovering { pal.accent_soft } else { pal.surface })
            .rounding(16.0)
            .stroke(egui::Stroke::new(if hovering { 2.0 } else { 1.0 }, border_color))
            .inner_margin(egui::Margin::symmetric(24.0, 34.0))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(62.0), Sense::hover());
                    ui.painter().circle_filled(rect.center(), 31.0, pal.accent_soft);
                    theme::draw_icon(
                        ui.painter(),
                        rect.center(),
                        theme::Icon::Import,
                        pal.accent,
                    );
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(self.t("Sleep je 3MF-bestanden hierheen", "Drop your 3MF files here"))
                            .size(16.0)
                            .family(theme::bold())
                            .color(pal.text),
                    );
                    ui.label(
                        RichText::new(self.t(
                            "Bambu Studio en OrcaSlicer bestanden worden ondersteund, ook .gcode.3mf",
                            "Bambu Studio and OrcaSlicer files are supported, including .gcode.3mf",
                        ))
                        .size(11.5)
                        .color(pal.muted),
                    );
                    ui.add_space(12.0);
                    if theme::primary(ui, &pal, self.t("Bestanden kiezen", "Choose files")).clicked() {
                        choose = true;
                    }
                });
            });
        ui.add_space(14.0);

        // Folder and automation
        let width = (ui.available_width() - 12.0) / 2.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            egui::Frame::none()
                .fill(pal.surface)
                .rounding(14.0)
                .stroke(egui::Stroke::new(1.0, pal.border))
                .inner_margin(egui::Margin::same(16.0))
                .show(ui, |ui| {
                    ui.set_width(width - 32.0);
                    ui.vertical(|ui| {
                    theme::small_label(ui, self.t("Inkomende map", "Incoming folder"), &pal);
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new(self.settings.import_folder.clone())
                            .size(11.5)
                            .color(pal.text),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if theme::secondary_small(ui, &pal, self.t("Openen", "Open")).clicked() {
                            crate::app::open_in_explorer(std::path::Path::new(&self.settings.import_folder));
                        }
                        let waiting = crate::import::incoming_files(&self.paths).len();
                        ui.label(
                            RichText::new(format!(
                                "{} {}",
                                waiting,
                                self.t("bestanden wachten", "files waiting")
                            ))
                            .size(10.5)
                            .color(pal.muted),
                        );
                    });
                    });
                });
            egui::Frame::none()
                .fill(pal.surface)
                .rounding(14.0)
                .stroke(egui::Stroke::new(1.0, pal.border))
                .inner_margin(egui::Margin::same(16.0))
                .show(ui, |ui| {
                    ui.set_width(width - 32.0);
                    ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(self.t("Automatisch importeren", "Automatic import"))
                                    .size(13.0)
                                    .family(theme::bold())
                                    .color(pal.text),
                            );
                            ui.label(
                                RichText::new(self.t(
                                    "Nieuwe bestanden in de map worden direct verwerkt",
                                    "New files in the folder are processed at once",
                                ))
                                .size(10.5)
                                .color(pal.muted),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let mut value = self.settings.auto_import;
                            if ui.add(egui::Checkbox::without_text(&mut value)).changed() {
                                self.settings.auto_import = value;
                                self.settings_draft.auto_import = value;
                                let _ = self.settings.save(&self.db);
                            }
                        });
                    });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(self.t(
                            "Bestanden worden na import naar de map Processed verplaatst.",
                            "Files move to the Processed folder after import.",
                        ))
                        .size(10.5)
                        .color(pal.muted),
                    );
                    });
                });
        });
        ui.add_space(18.0);

        // Import log
        theme::card(&pal).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(self.t("Importlogboek", "Import log"))
                        .size(15.0)
                        .family(theme::bold())
                        .color(pal.text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{} {}", self.events.len(), self.t("regels", "rows")))
                            .size(10.5)
                            .color(pal.muted),
                    );
                });
            });
            ui.add_space(6.0);
            if self.events.is_empty() {
                ui.label(
                    RichText::new(self.t(
                        "Nog geen imports. Het logboek toont elke import met het resultaat.",
                        "No imports yet. The log shows every import with its result.",
                    ))
                    .size(11.5)
                    .color(pal.muted),
                );
                return;
            }
            let events = self.events.clone();
            for (index, event) in events.iter().enumerate() {
                if index > 0 {
                    theme::divider(ui, &pal);
                }
                ui.horizontal(|ui| {
                    let color = match event.status.as_str() {
                        "imported" => pal.success,
                        "duplicate" => pal.warning,
                        "skipped" => pal.info,
                        _ => pal.danger,
                    };
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
                    ui.painter().circle_filled(rect.center(), 4.0, color);
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&event.file_name)
                                .size(12.2)
                                .family(theme::bold())
                                .color(pal.text),
                        );
                        ui.label(
                            RichText::new(&event.message)
                                .size(10.5)
                                .color(pal.muted),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format::datetime(&event.created_at))
                                .size(10.0)
                                .color(pal.muted),
                        );
                        ui.add_space(8.0);
                        let label = match event.status.as_str() {
                            "imported" => self.t("Geïmporteerd", "Imported"),
                            "duplicate" => self.t("Dubbel", "Duplicate"),
                            "skipped" => self.t("Overgeslagen", "Skipped"),
                            _ => self.t("Fout", "Error"),
                        };
                        egui::Frame::none()
                            .fill(pal.soft(color))
                            .rounding(999.0)
                            .inner_margin(egui::Margin::symmetric(9.0, 3.0))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(label)
                                        .size(10.0)
                                        .family(theme::bold())
                                        .color(color),
                                );
                            });
                    });
                });
                ui.add_space(3.0);
            }
        });

        if choose {
            self.choose_and_import();
        }
        if open_incoming {
            crate::app::open_in_explorer(&self.paths.incoming());
        }
    }
}
