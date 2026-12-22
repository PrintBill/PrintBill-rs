//! Filament library: price per kilogram, colour swatches, stock and roll
//! weights in one scannable shelf of profiles.

use eframe::egui;
use egui::{Color32, RichText, Sense, Vec2};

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
        let gap = 0.0;

        // One continuous metric strip, not three floating boxes.
        egui::Frame::none()
            .fill(pal.surface)
            .rounding(12.0)
            .stroke(egui::Stroke::new(1.0, pal.border))
            .show(ui, |ui| {
                theme::constrain_width(ui, full);
                let inner_w = (full - 2.0).max(160.0);
                let _ = gap;
                let cols = if inner_w >= 560.0 { 3 } else { 1 };
                let item_w = inner_w / cols as f32;
                let stats: [(&str, String, Color32); 3] = [
                    (self.t("Profielen", "Profiles"), self.filaments.len().to_string(), pal.accent),
                    (self.t("Met prijs", "With price"), with_price.to_string(), pal.success),
                    (
                        self.t("Prijs ontbreekt", "Price missing"),
                        missing.to_string(),
                        if missing > 0 { pal.warning } else { pal.muted },
                    ),
                ];
                let mut index = 0;
                while index < 3 {
                    let chunk = &stats[index..(index + cols).min(3)];
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        for (offset, (label, value, color)) in chunk.iter().enumerate() {
                            filament_metric(ui, &pal, item_w, label, value, *color);
                            if offset + 1 < chunk.len() {
                                let (rect, _) = ui.allocate_exact_size(Vec2::new(1.0, 56.0), Sense::hover());
                                ui.painter().rect_filled(rect, 0.0, pal.border);
                            }
                        }
                    });
                    index += cols;
                }
            });
        if missing > 0 {
            ui.add_space(10.0);
            theme::banner(&pal, pal.warning).show(ui, |ui| {
                theme::constrain_width(ui, (full - 26.0).max(160.0));
                ui.horizontal_top(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                    theme::draw_icon(ui.painter(), rect.center(), theme::Icon::Alert, pal.warning);
                    ui.add(
                        egui::Label::new(
                            RichText::new(self.t(
                                "Stel een prijs in om open prints compleet te kunnen afrekenen.",
                                "Set a price to settle open prints completely.",
                            ))
                            .size(11.8)
                            .color(pal.warning),
                        )
                        .wrap(),
                    );
                });
            });
        }
        ui.add_space(12.0);

        let full = ui.available_width();
        theme::plain_card(&pal).show(ui, |ui| {
            theme::constrain_width(ui, (full - 32.0).max(160.0));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                let hint = self.t("Zoek op merk, materiaal of kleur", "Search by brand, material or colour");
                if theme::search_field(ui, &pal, &mut self.filament_search, hint, 320.0) {
                    self.filaments = self.db.list_filaments(&self.filament_search);
                }
                ui.label(
                    RichText::new(format!(
                        "{} {}",
                        self.filaments.len(),
                        self.t("profielen", "profiles")
                    ))
                    .size(11.5)
                    .color(pal.muted),
                );
            });
        });
        ui.add_space(14.0);

        if self.filaments.is_empty() {
            let full = ui.available_width();
            theme::card(&pal).show(ui, |ui| {
                theme::constrain_width(ui, theme::card_content_width(full));
                crate::pages::dashboard::empty_state(
                    ui,
                    &pal,
                    self.t("Nog geen filamenten", "No filaments yet"),
                    self.t(
                        "Filamenten worden automatisch aangemaakt bij de eerste import. Je kunt ze hier aanvullen.",
                        "Filaments are created automatically on the first import. You can add them here.",
                    ),
                    self.t("Eerste filament", "First filament"),
                    &mut create,
                );
            });
        } else {
            let filaments = self.filaments.clone();
            let gap = 16.0;
            let available = ui.available_width();
            let cols = if available >= 1000.0 {
                3
            } else if available >= 650.0 {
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
                        filament_card(ui, &pal, filament, width, self, &mut edit_clicked, &mut delete_clicked);
                        if edit_clicked {
                            edit = filament.id;
                        }
                        if delete_clicked {
                            remove = filament.id;
                        }
                    }
                });
                ui.add_space(gap);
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

fn filament_metric(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    width: f32,
    label: &str,
    value: &str,
    color: Color32,
) {
    egui::Frame::none()
        .inner_margin(egui::Margin::symmetric(18.0, 12.0))
        .show(ui, |ui| {
            theme::constrain_width(ui, (width - 36.0).max(60.0));
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(label.to_uppercase())
                            .size(9.6)
                            .family(theme::bold())
                            .color(pal.muted),
                    );
                    ui.label(
                        RichText::new(value)
                            .size(20.0)
                            .family(theme::bold())
                            .color(pal.text),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
                    ui.painter().circle_filled(rect.center(), 4.0, color);
                });
            });
        });
}

fn filament_card(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    filament: &crate::models::FilamentProfile,
    width: f32,
    app: &App,
    edit_clicked: &mut bool,
    delete_clicked: &mut bool,
) {
    let inner_w = (width - 2.0).max(160.0);
    let color = theme::parse_hex(&filament.color_hex);
    let price_known = filament.price_set && filament.price_per_kg_cents() > 0;
    egui::Frame::none()
        .fill(pal.surface)
        .rounding(10.0)
        .stroke(egui::Stroke::new(1.0, pal.border))
        .show(ui, |ui| {
            ui.vertical(|ui| {
            theme::constrain_width(ui, inner_w);
            // Header: colour spool, name and tags.
            egui::Frame::none()
                .fill(pal.surface_alt)
                .rounding(egui::Rounding {
                    nw: 9.0,
                    ne: 9.0,
                    sw: 0.0,
                    se: 0.0,
                })
                .inner_margin(egui::Margin::symmetric(16.0, 13.0))
                .show(ui, |ui| {
                    theme::constrain_width(ui, (inner_w - 32.0).max(120.0));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 11.0;
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::hover());
                        ui.painter().rect_filled(rect, 10.0, color);
                        ui.painter().rect_stroke(
                            rect,
                            10.0,
                            egui::Stroke::new(1.0, Color32::from_black_alpha(34)),
                        );
                        ui.painter().circle_filled(rect.center(), 7.0, theme::alpha(Color32::WHITE, 150));
                        ui.painter().circle_filled(rect.center(), 3.5, color);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(filament.display_name())
                                    .size(14.0)
                                    .family(theme::bold())
                                    .color(pal.text),
                            );
                            let mut tags: Vec<String> = Vec::new();
                            if !filament.material.is_empty() {
                                tags.push(filament.material.clone());
                            }
                            if !filament.brand.is_empty() {
                                tags.push(filament.brand.clone());
                            }
                            if !filament.color_hex.is_empty() {
                                tags.push(filament.color_hex.clone());
                            }
                            ui.label(
                                RichText::new(tags.join("  \u{00b7}  "))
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
                    if price_known {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            ui.label(
                                RichText::new(format::money(filament.price_per_kg_cents()))
                                    .size(23.0)
                                    .family(theme::bold())
                                    .color(pal.text),
                            );
                            ui.label(RichText::new("/ kg").size(11.5).color(pal.muted));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                theme::status_badge(ui, pal, pal.success, app.t("Prijs bekend", "Price set"));
                            });
                        });
                    } else {
                        ui.horizontal(|ui| {
                            theme::status_badge(ui, pal, pal.warning, app.t("Prijs ontbreekt", "Price missing"));
                        });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(app.t(
                                "Open prints met dit filament missen materiaalkosten.",
                                "Open prints with this filament miss material costs.",
                            ))
                            .size(11.2)
                            .color(pal.muted),
                        );
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!(
                            "{}  \u{00b7}  {} g {}",
                            app.t("Rolgewicht", "Roll weight"),
                            format::number(filament.roll_weight_g, 0),
                            if price_known {
                                format!(
                                    "({} {})",
                                    app.t("rolprijs", "roll price"),
                                    format::money(filament.purchase_price_cents)
                                )
                            } else {
                                String::new()
                            }
                        ))
                        .size(11.2)
                        .color(pal.muted),
                    );
                    if let Some(remaining) = filament.remaining_g {
                        ui.add_space(10.0);
                        let share = if filament.roll_weight_g > 0.0 {
                            (remaining / filament.roll_weight_g).clamp(0.0, 1.0) as f32
                        } else {
                            0.0
                        };
                        theme::progress_bar(ui, pal, share, color, 6.0);
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!(
                                "{} {} {} g",
                                app.t("Nog", "Left"),
                                format::number(remaining, 0),
                                app.t("van", "of")
                            ))
                            .size(11.0)
                            .color(pal.muted),
                        );
                    }
                    if !filament.tray_info_idx.is_empty() {
                        ui.add_space(5.0);
                        ui.label(
                            RichText::new(format!("Tray {}", filament.tray_info_idx))
                                .size(10.5)
                                .color(pal.muted),
                        );
                    }
                    ui.add_space(12.0);
                    theme::divider(ui, pal);
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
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
