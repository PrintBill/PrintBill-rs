//! Import page: a clear drop zone for sliced 3MF files, the incoming folder,
//! automatic import and the import log.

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
                "Voeg geslicede 3MF-bestanden toe om kosten te berekenen",
                "Add sliced 3MF files to calculate costs",
            ),
            |ui| {
                if theme::secondary(ui, &pal, self.t("Open Incoming", "Open Incoming")).clicked() {
                    open_incoming = true;
                }
                if theme::primary(ui, &pal, self.t("Bestand kiezen", "Choose file")).clicked() {
                    choose = true;
                }
            },
        );

        let full = ui.available_width();
        let gap = 16.0;
        let stacked = full < 840.0;
        if stacked {
            drop_zone(self, ui, &pal, full, &mut choose);
            ui.add_space(gap);
            import_folder_card(self, ui, &pal, full);
            ui.add_space(10.0);
            import_auto_card(self, ui, &pal, full);
        } else {
            let left_w = ((full - gap) * 0.60).floor();
            let right_w = (full - gap - left_w).max(250.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        theme::constrain_width(ui, left_w);
                        drop_zone(self, ui, &pal, left_w, &mut choose);
                    },
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        theme::constrain_width(ui, right_w);
                        import_folder_card(self, ui, &pal, right_w);
                        ui.add_space(10.0);
                        import_auto_card(self, ui, &pal, right_w);
                    },
                );
            });
        }
        ui.add_space(18.0);

        // Import log
        let full = ui.available_width();
        let events = self.events.clone();
        theme::card(&pal).show(ui, |ui| {
            theme::constrain_width(ui, theme::card_content_width(full));
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    theme::heading(ui, self.t("Importlogboek", "Import log"), 15.5, pal.text);
                    ui.label(
                        RichText::new(self.t(
                            "Elke import met het resultaat, ook overgeslagen bestanden",
                            "Every import with its result, including skipped files",
                        ))
                        .size(11.5)
                        .color(pal.muted),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let count = format!("{} {}", events.len(), self.t("regels", "rows"));
                    egui::Frame::none()
                        .fill(pal.surface_alt)
                        .rounding(6.0)
                        .stroke(egui::Stroke::new(1.0, pal.border))
                        .inner_margin(egui::Margin::symmetric(9.0, 4.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(count)
                                    .size(11.0)
                                    .family(theme::bold())
                                    .color(pal.muted),
                            );
                        });
                });
            });
            ui.add_space(12.0);
            if events.is_empty() {
                egui::Frame::none()
                    .fill(pal.surface_alt)
                    .rounding(10.0)
                    .stroke(egui::Stroke::new(1.0, theme::alpha(pal.border, 170)))
                    .inner_margin(egui::Margin::symmetric(18.0, 22.0))
                    .show(ui, |ui| {
                        theme::constrain_width(ui, (full - 42.0).max(140.0));
                        ui.vertical_centered(|ui| {
                            let (rect, _) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::hover());
                            ui.painter().rect_filled(rect, 10.0, pal.surface);
                            theme::draw_icon(ui.painter(), rect.center(), theme::Icon::Import, pal.accent_dark);
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(self.t(
                                    "Nog geen bestanden geïmporteerd",
                                    "No files imported yet",
                                ))
                                .size(13.5)
                                .family(theme::bold())
                                .color(pal.text),
                            );
                            ui.label(
                                RichText::new(self.t(
                                    "Het logboek toont elke import met datum, bron en resultaat.",
                                    "The log shows every import with date, source and result.",
                                ))
                                .size(11.5)
                                .color(pal.muted),
                            );
                        });
                    });
                return;
            }
            let right_w = if ui.available_width() < 560.0 { 104.0 } else { 230.0 };
            for (index, event) in events.iter().enumerate() {
                if index > 0 {
                    theme::divider(ui, &pal);
                }
                let color = match event.status.as_str() {
                    "imported" => pal.success,
                    "duplicate" => pal.warning,
                    "skipped" => pal.info,
                    _ => pal.danger,
                };
                let label = match event.status.as_str() {
                    "imported" => self.t("Geïmporteerd", "Imported"),
                    "duplicate" => self.t("Dubbel", "Duplicate"),
                    "skipped" => self.t("Overgeslagen", "Skipped"),
                    _ => self.t("Fout", "Error"),
                };
                ui.add_space(8.0);
                ui.horizontal_top(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                    ui.painter().circle_filled(
                        rect.center(),
                        8.0,
                        theme::alpha(color, 36),
                    );
                    ui.painter().circle_filled(rect.center(), 3.2, color);
                    let text_w = (ui.available_width() - right_w - 42.0).max(120.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(text_w, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            theme::constrain_width(ui, text_w);
                            ui.label(
                                RichText::new(&event.file_name)
                                    .size(12.8)
                                    .family(theme::bold())
                                    .color(pal.text),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&event.message)
                                        .size(11.2)
                                        .color(pal.muted),
                                )
                                .wrap(),
                            );
                        },
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        ui.vertical(|ui| {
                            theme::status_badge(ui, &pal, color, label);
                            ui.add_space(3.0);
                            ui.label(
                                RichText::new(format::datetime(&event.created_at))
                                    .size(10.5)
                                    .color(pal.muted),
                            );
                        });
                    });
                });
                ui.add_space(8.0);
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

fn drop_zone(app: &App, ui: &mut egui::Ui, pal: &theme::Palette, outer_width: f32, choose: &mut bool) {
    let hovering = ui.ctx().input(|input| !input.raw.hovered_files.is_empty());
    let width = (outer_width - 52.0).max(160.0);
    egui::Frame::none()
        .fill(if hovering { pal.accent_soft } else { pal.surface })
        .rounding(12.0)
        .stroke(egui::Stroke::new(
            if hovering { 2.0 } else { 1.2 },
            if hovering { pal.accent } else { pal.border },
        ))
        .inner_margin(egui::Margin::symmetric(26.0, 24.0))
        .show(ui, |ui| {
            theme::constrain_width(ui, width);
            ui.label(
                RichText::new(app.t("STAP 01  \u{00b7}  PRINTBESTAND", "STEP 01  \u{00b7}  PRINT FILE"))
                    .size(10.0)
                    .family(theme::bold())
                    .color(if hovering { pal.accent_dark } else { pal.accent_dark }),
            );
            ui.add_space(12.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
                ui.painter().rect_filled(
                    rect,
                    12.0,
                    if hovering { pal.accent } else { pal.accent_soft },
                );
                theme::draw_icon(
                    ui.painter(),
                    rect.center(),
                    theme::Icon::Import,
                    if hovering { theme::on_accent(pal.accent) } else { pal.accent_dark },
                );
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(if hovering {
                            app.t("Laat los om te importeren", "Release to import")
                        } else {
                            app.t(
                                "Sleep geslicede 3MF-bestanden hierheen",
                                "Drop sliced 3MF files here",
                            )
                        })
                        .size(18.0)
                        .family(theme::bold())
                        .color(pal.text),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(app.t(
                                "Of kies hieronder een bestand. PrintBill leest printtijd, gewicht en filament uit het bestand.",
                                "Or choose a file below. PrintBill reads print time, weight and filament from the file.",
                            ))
                            .size(12.0)
                            .color(pal.muted),
                        )
                        .wrap(),
                    );
                });
            });
            ui.add_space(16.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                ui.label(
                    RichText::new(app.t("ONDERSTEUNDE BESTANDEN", "SUPPORTED FILES"))
                        .size(9.5)
                        .family(theme::bold())
                        .color(pal.muted),
                );
                for (ext, label) in [
                    (".3mf", app.t("gesliced 3MF", "sliced 3MF")),
                    (".gcode.3mf", app.t("Bambu Studio / OrcaSlicer", "Bambu Studio / OrcaSlicer")),
                ] {
                    egui::Frame::none()
                        .fill(pal.surface_alt)
                        .rounding(6.0)
                        .stroke(egui::Stroke::new(1.0, pal.border))
                        .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                ui.label(
                                    RichText::new(ext)
                                        .size(11.0)
                                        .family(theme::bold())
                                        .color(pal.text),
                                );
                                ui.label(RichText::new(label).size(10.5).color(pal.muted));
                            });
                        });
                }
            });
            ui.add_space(8.0);
            egui::Frame::none()
                .fill(pal.surface_alt)
                .rounding(7.0)
                .inner_margin(egui::Margin::symmetric(10.0, 7.0))
                .show(ui, |ui| {
                    theme::constrain_width(ui, (width - 20.0).max(120.0));
                    ui.horizontal_top(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                        theme::draw_icon(ui.painter(), rect.center(), theme::Icon::Alert, pal.warning);
                        ui.add(
                            egui::Label::new(
                                RichText::new(app.t(
                                    "Gebruik een bestand dat al gesliced is. Een niet-gesliced 3MF mist printtijd en filament en wordt overgeslagen.",
                                    "Use a file that is already sliced. An unsliced 3MF has no print time or filament and is skipped.",
                                ))
                                .size(11.2)
                                .color(pal.muted),
                            )
                            .wrap(),
                        );
                    });
                });
            ui.add_space(16.0);
            ui.horizontal_wrapped(|ui| {
                if theme::primary(ui, pal, app.t("Gesliced 3MF kiezen", "Choose sliced 3MF")).clicked() {
                    *choose = true;
                }
                ui.label(
                    RichText::new(app.t(
                        "Meerdere bestanden tegelijk is mogelijk",
                        "Several files at once is possible",
                    ))
                    .size(11.2)
                    .color(pal.muted),
                );
            });
        });
}

fn import_folder_card(app: &mut App, ui: &mut egui::Ui, pal: &theme::Palette, outer_width: f32) {
    let width = (outer_width - 40.0).max(140.0);
    let waiting = crate::import::incoming_files(&app.paths).len();
    egui::Frame::none()
        .fill(pal.surface)
        .rounding(12.0)
        .stroke(egui::Stroke::new(1.0, pal.border))
        .inner_margin(egui::Margin::same(18.0))
        .show(ui, |ui| {
            theme::constrain_width(ui, width);
            ui.horizontal(|ui| {
                theme::heading(ui, app.t("Inkomende map", "Incoming folder"), 13.5, pal.text);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let color = if waiting > 0 { pal.accent } else { pal.muted };
                    theme::status_badge(
                        ui,
                        pal,
                        color,
                        &format!("{} {}", waiting, app.t("wachten", "waiting")),
                    );
                });
            });
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    RichText::new(app.settings.import_folder.clone())
                        .size(11.5)
                        .color(pal.muted),
                )
                .wrap(),
            );
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if theme::secondary_small(ui, pal, app.t("Map openen", "Open folder")).clicked() {
                    crate::app::open_in_explorer(std::path::Path::new(&app.settings.import_folder));
                }
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(app.t(
                    "Nieuwe bestanden hier worden op de achtergrond opgepakt.",
                    "New files here are picked up in the background.",
                ))
                .size(11.0)
                .color(pal.muted),
            );
        });
}

fn import_auto_card(app: &mut App, ui: &mut egui::Ui, pal: &theme::Palette, outer_width: f32) {
    let width = (outer_width - 40.0).max(140.0);
    egui::Frame::none()
        .fill(pal.surface)
        .rounding(12.0)
        .stroke(egui::Stroke::new(1.0, pal.border))
        .inner_margin(egui::Margin::same(18.0))
        .show(ui, |ui| {
            theme::constrain_width(ui, width);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    theme::heading(
                        ui,
                        app.t("Automatisch importeren", "Automatic import"),
                        13.5,
                        pal.text,
                    );
                    ui.label(
                        RichText::new(app.t(
                            "Nieuwe bestanden in de map direct verwerken",
                            "Process new files in the folder at once",
                        ))
                        .size(11.2)
                        .color(pal.muted),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut value = app.settings.auto_import;
                    if ui.add(egui::Checkbox::without_text(&mut value)).changed() {
                        app.settings.auto_import = value;
                        app.settings_draft.auto_import = value;
                        let _ = app.settings.save(&app.db);
                    }
                });
            });
            ui.add_space(8.0);
            theme::divider(ui, pal);
            ui.add_space(8.0);
            ui.add(
                egui::Label::new(
                    RichText::new(app.t(
                        "Na import verhuist het bestand naar de map Processed. De oorspronkelijke bestandsnaam blijft behouden.",
                        "After import the file moves to the Processed folder. The original file name is kept.",
                    ))
                    .size(11.0)
                    .color(pal.muted),
                )
                .wrap(),
            );
        });
}
