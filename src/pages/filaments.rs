//! Filament profiles: stock, colours and the price per kilogram.

use eframe::egui;
use egui::{RichText, Sense, Vec2};

use crate::app::{page_header, App, ConfirmAction};
use crate::format;
use crate::theme;

impl App {
    pub fn page_filaments(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal.clone();
        let mut create = false;
        let mut edit: Option<i64> = None;
        let mut remove: Option<i64> = None;
        page_header(
            ui,
            &pal,
            self.t("Filamenten", "Filaments"),
            self.t(
                "Prijzen per kilogram worden gebruikt bij import en herberekening",
                "Prices per kilogram are used on import and recalculation",
            ),
            |ui| {
                if theme::primary(ui, &pal, self.t("Nieuw filament", "New filament")).clicked() {
                    create = true;
                }
            },
        );

        let with_price = self.filaments.iter().filter(|f| f.price_set && f.price_per_kg_cents() > 0).count();
        let missing = self.filaments.len().saturating_sub(with_price);
        let full = ui.available_width();
        let gap = 12.0;
        let cols = if full >= 640.0 { 3 } else if full >= 420.0 { 2 } else { 1 };
        let width = ((full - gap * (cols as f32 - 1.0)) / cols as f32).floor();
        let stats: Vec<(&str, String, egui::Color32)> = vec![
            (self.t("Profielen", "Profiles"), self.filaments.len().to_string(), pal.accent),
            (self.t("Met prijs", "With price"), with_price.to_string(), pal.success),
            (self.t("Prijs ontbreekt", "Price missing"), missing.to_string(), if missing > 0 { pal.warning } else { pal.muted }),
        ];
        for chunk in stats.chunks(cols) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (label, value, color) in chunk {
                    mini_stat(ui, &pal, width, label, value, *color);
                }
            });
            ui.add_space(gap);
        }
        ui.add_space(2.0);

        ui.horizontal_wrapped(|ui| {
            let hint = self.t("Zoek op merk, materiaal of kleur", "Search by brand, material or colour");
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.filament_search)
                    .hint_text(hint)
                    .desired_width(320.0)
                    .margin(Vec2::new(10.0, 7.0)),
            );
            if response.changed() {
                self.filaments = self.db.list_filaments(&self.filament_search);
            }
            if missing > 0 {
                ui.label(
                    RichText::new(self.t(
                        "Stel een prijs in om open prints compleet te kunnen afrekenen.",
                        "Set a price to settle open prints completely.",
                    ))
                    .size(10.5)
                    .color(pal.warning),
                );
            }
        });
        ui.add_space(14.0);

        if self.filaments.is_empty() {
            let full = ui.available_width();
            theme::card(&pal).show(ui, |ui| {
                theme::constrain_width(ui, theme::card_content_width(full));
                ui.vertical_centered(|ui| {
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(self.t("Nog geen filamenten", "No filaments yet"))
                            .size(15.0)
                            .family(theme::bold())
                            .color(pal.text),
                    );
                    ui.label(
                        RichText::new(self.t(
                            "Filamenten worden automatisch aangemaakt bij de eerste import. Je kunt ze hier aanvullen.",
                            "Filaments are created automatically on the first import. You can add them here.",
                        ))
                        .size(11.5)
                        .color(pal.muted),
                    );
                    ui.add_space(10.0);
                    if theme::primary(ui, &pal, self.t("Eerste filament", "First filament")).clicked() {
                        create = true;
                    }
                    ui.add_space(12.0);
                });
            });
        } else {
            let filaments = self.filaments.clone();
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
            for chunk in filaments.chunks(cols) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for filament in chunk {
                        let mut edit_clicked = false;
                        let mut delete_clicked = false;
                        let color = theme::parse_hex(&filament.color_hex);
                        let price_known = filament.price_set && filament.price_per_kg_cents() > 0;
                        egui::Frame::none()
                            .fill(pal.surface)
                            .rounding(14.0)
                            .stroke(egui::Stroke::new(1.0, pal.border))
                            .inner_margin(egui::Margin::same(16.0))
                            .show(ui, |ui| {
                                theme::constrain_width(ui, width - 32.0);
                                ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                                    ui.painter().rect_filled(rect, 10.0, color);
                                    ui.painter().rect_stroke(
                                        rect,
                                        10.0,
                                        egui::Stroke::new(1.0, egui::Color32::from_black_alpha(30)),
                                    );
                                    ui.add_space(2.0);
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(filament.display_name())
                                                .size(13.0)
                                                .family(theme::bold())
                                                .color(pal.text),
                                        );
                                        let mut tags: Vec<String> = Vec::new();
                                        if !filament.material.is_empty() {
                                            tags.push(filament.material.clone());
                                        }
                                        if !filament.color_hex.is_empty() {
                                            tags.push(filament.color_hex.clone());
                                        }
                                        ui.label(
                                            RichText::new(tags.join("  \u{00b7}  "))
                                                .size(10.0)
                                                .color(pal.muted),
                                        );
                                    });
                                });
                                ui.add_space(10.0);
                                if price_known {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format::money(filament.price_per_kg_cents()))
                                                .size(19.0)
                                                .family(theme::bold())
                                                .color(pal.text),
                                        );
                                        ui.label(
                                            RichText::new(format!("/kg  \u{00b7}  {} g", format::number(filament.roll_weight_g, 0)))
                                                .size(10.5)
                                                .color(pal.muted),
                                        );
                                    });
                                } else {
                                    egui::Frame::none()
                                        .fill(pal.soft(pal.warning))
                                        .rounding(8.0)
                                        .inner_margin(egui::Margin::symmetric(9.0, 5.0))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(self.t("Prijs ontbreekt", "Price missing"))
                                                    .size(11.0)
                                                    .family(theme::bold())
                                                    .color(pal.warning),
                                            );
                                        });
                                }
                                if let Some(remaining) = filament.remaining_g {
                                    ui.add_space(8.0);
                                    let share = if filament.roll_weight_g > 0.0 {
                                        (remaining / filament.roll_weight_g).clamp(0.0, 1.0) as f32
                                    } else {
                                        0.0
                                    };
                                    progress(ui, &pal, share);
                                    ui.label(
                                        RichText::new(format!(
                                            "{} {} {} g",
                                            self.t("Nog", "Left"),
                                            format::number(remaining, 0),
                                            self.t("van", "of")
                                        ))
                                        .size(10.0)
                                        .color(pal.muted),
                                    );
                                }
                                if !filament.tray_info_idx.is_empty() {
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(format!("Tray {}", filament.tray_info_idx))
                                            .size(9.5)
                                            .color(pal.muted),
                                    );
                                }
                                ui.add_space(10.0);
                                ui.horizontal(|ui| {
                                    if theme::secondary_small(ui, &pal, self.t("Bewerken", "Edit")).clicked() {
                                        edit_clicked = true;
                                    }
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if theme::ghost(ui, &pal, self.t("Verwijderen", "Delete")).clicked() {
                                            delete_clicked = true;
                                        }
                                    });
                                });
                                });
                            });
                        if edit_clicked {
                            edit = filament.id;
                        }
                        if delete_clicked {
                            remove = filament.id;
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
            self.open_filament_editor(None);
        }
        if let Some(id) = edit {
            self.open_filament_editor(Some(id));
        }
        if let Some(id) = remove {
            self.confirm = Some(ConfirmAction::DeleteFilament(id));
        }
    }
}

fn mini_stat(ui: &mut egui::Ui, pal: &theme::Palette, width: f32, label: &str, value: &str, color: egui::Color32) {
    egui::Frame::none()
        .fill(pal.surface)
        .rounding(12.0)
        .stroke(egui::Stroke::new(1.0, pal.border))
        .inner_margin(egui::Margin::symmetric(14.0, 10.0))
        .show(ui, |ui| {
            theme::constrain_width(ui, width - 28.0);
            ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    theme::small_label(ui, label, pal);
                    ui.label(
                        RichText::new(value)
                            .size(18.0)
                            .family(theme::bold())
                            .color(pal.text),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
                    ui.painter().circle_filled(rect.center(), 4.5, color);
                });
            });
            });
        });
}

fn progress(ui: &mut egui::Ui, pal: &theme::Palette, share: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), Sense::hover());
    ui.painter().rect_filled(rect, 999.0, pal.surface_alt);
    let filled = egui::Rect::from_min_size(rect.min, Vec2::new(rect.width() * share, rect.height()));
    ui.painter().rect_filled(filled, 999.0, pal.accent);
}
