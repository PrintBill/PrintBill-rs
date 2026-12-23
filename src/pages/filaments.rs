//! Filament library: price per kilogram, colour swatches, stock and roll
//! weights in one scannable shelf of profiles.

use eframe::egui;
use egui::{Color32, RichText, Sense, Vec2};

use crate::app::{page_header, App, ConfirmAction, ToastKind};
use crate::format;
use crate::theme;

impl App {
    pub fn page_filaments(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal.clone();
        let mut create = false;
        let mut edit: Option<i64> = None;
        let mut remove: Option<i64> = None;

        let mut add_purchase = false;
        page_header(
            ui,
            &pal,
            self.t("Filamenten", "Filaments"),
            self.t(
                "Voorraad, aankopen, verbruik en prijzen per kilogram",
                "Stock, purchases, usage and prices per kilogram",
            ),
            |ui| {
                if self.filament_tab == 1 {
                    if theme::primary(ui, &pal, self.t("Aankoop registreren", "Register purchase")).clicked() {
                        add_purchase = true;
                    }
                } else if theme::primary(ui, &pal, self.t("Nieuw filament", "New filament")).clicked() {
                    create = true;
                }
            },
        );
        let tab_labels = [
            self.t("Rollen", "Rolls"),
            self.t("Aankopen", "Purchases"),
            self.t("Overzicht", "Overview"),
        ];
        if let Some(tab) = crate::pages::widgets::tabs(ui, &pal, &tab_labels, self.filament_tab.min(2)) {
            self.filament_tab = tab;
        }
        ui.add_space(12.0);
        if add_purchase {
            self.open_purchase_editor(self.filaments.first().and_then(|f| f.id));
        }
        if self.filament_tab != 0 {
            self.filament_manager_tabs(ui, &pal);
            return;
        }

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

impl App {
    fn filament_manager_tabs(&mut self, ui: &mut egui::Ui, pal: &theme::Palette) {
        if self.filament_tab == 1 {
            let purchases = self.purchases.clone();
            let spent = self.db.total_filament_spent_cents();
            let total_grams: f64 = purchases.iter().map(|p| p.quantity_g * p.rolls.max(1) as f64).sum();
            let total_cost: i64 = purchases.iter().map(|p| p.price_cents * p.rolls.max(1)).sum::<i64>().max(spent);
            let avg_kg = if total_grams > 0.0 { (total_cost as f64 * 1000.0 / total_grams).round() as i64 } else { 0 };
            crate::pages::widgets::metrics(
                ui,
                pal,
                &[
                    (self.t("Aankopen", "Purchases"), purchases.len().to_string(), None),
                    (self.t("Totaal uitgegeven", "Total spent"), format::money(total_cost), Some(pal.warning)),
                    (self.t("Gemiddelde prijs", "Average price"), format!("{} / kg", format::money(avg_kg)), Some(pal.accent)),
                    (self.t("Totaal gekocht", "Total bought"), format!("{} g", format::number(total_grams, 0)), None),
                ],
            );
            ui.add_space(12.0);
            let headers = vec![
                self.t("Datum", "Date").to_string(),
                self.t("Filament", "Filament").to_string(),
                self.t("Merk", "Brand").to_string(),
                self.t("Materiaal", "Material").to_string(),
                self.t("Rollen", "Rolls").to_string(),
                self.t("Gewicht", "Weight").to_string(),
                self.t("Prijs", "Price").to_string(),
                format!("{} / kg", self.t("Prijs", "Price")),
            ];
            let rows: Vec<Vec<String>> = purchases
                .iter()
                .map(|p| {
                    let kg = if p.quantity_g > 0.0 { (p.price_cents as f64 * 1000.0 / p.quantity_g).round() as i64 } else { 0 };
                    vec![
                        format::date(&p.purchase_date),
                        p.name.clone(),
                        p.brand.clone(),
                        p.material.clone(),
                        p.rolls.max(1).to_string(),
                        format!("{} g", format::number(p.quantity_g, 0)),
                        format::money(p.price_cents),
                        format::money(kg),
                    ]
                })
                .collect();
            if let Some(index) = crate::pages::widgets::table(ui, pal, &headers, &[1.0, 1.4, 1.0, 0.9, 0.6, 0.9, 1.0, 1.0], &rows, self.t("Nog geen aankopen geregistreerd.", "No purchases registered yet.")) {
                self.purchase_selected = purchases.get(index).and_then(|p| p.id);
            }
            if let Some(id) = self.purchase_selected {
                if purchases.iter().any(|p| p.id == Some(id)) {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if theme::danger(ui, pal, self.t("Geselecteerde aankoop verwijderen", "Delete selected purchase")).clicked() {
                            match self.db.delete_filament_purchase(id) {
                                Ok(()) => {
                                    self.purchase_selected = None;
                                    self.toast(self.t("Aankoop verwijderd", "Purchase deleted"), ToastKind::Success);
                                    self.reload();
                                }
                                Err(error) => self.toast(crate::i18n::error_text(&error, self.lang), ToastKind::Error),
                            }
                        }
                    });
                }
            }
        } else {
            let low = self.db.low_stock_filaments(self.settings.low_stock_g);
            let active = self.filaments.iter().filter(|f| f.status == "active").count();
            let stock_g: f64 = self.filaments.iter().filter(|f| f.status != "archived").map(|f| f.remaining_g.unwrap_or(f.roll_weight_g)).sum();
            let stock_value: i64 = self
                .filaments
                .iter()
                .filter(|f| f.status != "archived")
                .map(|f| {
                    let grams = f.remaining_g.unwrap_or(f.roll_weight_g);
                    if f.roll_weight_g > 0.0 && f.price_set {
                        (f.purchase_price_cents as f64 * grams / f.roll_weight_g).round() as i64
                    } else {
                        0
                    }
                })
                .sum();
            crate::pages::widgets::metrics(
                ui,
                pal,
                &[
                    (self.t("Actieve rollen", "Active rolls"), active.to_string(), Some(pal.accent)),
                    (self.t("Totale voorraad", "Total stock"), format!("{} g", format::number(stock_g, 0)), None),
                    (self.t("Voorraadwaarde", "Stock value"), format::money(stock_value), Some(pal.success)),
                    (self.t("Totaal uitgegeven", "Total spent"), format::money(self.db.total_filament_spent_cents()), Some(pal.warning)),
                    (self.t("Lage voorraad", "Low stock"), low.len().to_string(), Some(if low.is_empty() { pal.muted } else { pal.danger })),
                ],
            );
            ui.add_space(12.0);
            if !low.is_empty() {
                theme::banner(pal, pal.danger).show(ui, |ui| {
                    let full = ui.available_width();
                    theme::constrain_width(ui, (full - 26.0).max(160.0));
                    let names: Vec<String> = low.iter().map(|f| format!("{} ({} g)", f.display_name(), format::number(f.remaining_g.unwrap_or(0.0), 0))).collect();
                    ui.label(RichText::new(format!("{}: {}", self.t("Lage voorraad", "Low stock"), names.join(", "))).size(11.5).color(pal.danger));
                });
                ui.add_space(12.0);
            }
            ui.label(RichText::new(self.t("Verbruik per materiaal", "Usage per material")).size(13.5).family(theme::bold()).color(pal.text));
            ui.add_space(6.0);
            let materials = self.db.total_consumption_by_material();
            let rows: Vec<Vec<String>> = materials.iter().map(|m| vec![m.material.clone(), format!("{} g", format::number(m.grams, 0)), format::money(m.cost_cents)]).collect();
            crate::pages::widgets::table(
                ui,
                pal,
                &[self.t("Materiaal", "Material").to_string(), self.t("Gram", "Grams").to_string(), self.t("Kosten", "Cost").to_string()],
                &[2.0, 1.0, 1.2],
                &rows,
                self.t("Nog geen verbruik.", "No usage yet."),
            );
            ui.add_space(12.0);
            ui.label(RichText::new(self.t("Verbruik per kleur", "Usage per colour")).size(13.5).family(theme::bold()).color(pal.text));
            ui.add_space(6.0);
            let colors = self.db.total_consumption_by_color();
            let rows: Vec<Vec<String>> = colors
                .iter()
                .map(|c| {
                    vec![
                        format::color_label(&c.color_hex, self.lang),
                        c.material.clone(),
                        format!("{} g", format::number(c.grams, 0)),
                        format::money(c.cost_cents),
                    ]
                })
                .collect();
            let swatches: Vec<String> = colors.iter().map(|c| c.color_hex.clone()).collect();
            crate::pages::widgets::table_with_swatches(
                ui,
                pal,
                &[self.t("Kleur", "Colour").to_string(), self.t("Materiaal", "Material").to_string(), self.t("Gram", "Grams").to_string(), self.t("Kosten", "Cost").to_string()],
                &[1.2, 1.3, 1.0, 1.2],
                &rows,
                0,
                &swatches,
                self.t("Nog geen kleurgegevens.", "No colour data yet."),
            );
            ui.add_space(12.0);
            ui.label(RichText::new(self.t("Recente aankopen", "Recent purchases")).size(13.5).family(theme::bold()).color(pal.text));
            ui.add_space(6.0);
            let rows: Vec<Vec<String>> = self
                .purchases
                .iter()
                .take(8)
                .map(|p| vec![format::date(&p.purchase_date), format!("{} {}", p.brand, p.name), p.material.clone(), format::money(p.price_cents), format!("{} g", format::number(p.quantity_g, 0))])
                .collect();
            crate::pages::widgets::table(
                ui,
                pal,
                &[self.t("Datum", "Date").to_string(), self.t("Filament", "Filament").to_string(), self.t("Materiaal", "Material").to_string(), self.t("Prijs", "Price").to_string(), self.t("Gewicht", "Weight").to_string()],
                &[1.0, 2.0, 1.0, 1.0, 0.9],
                &rows,
                self.t("Nog geen aankopen.", "No purchases yet."),
            );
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
    let color = theme::swatch_fill(&filament.color_hex);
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
                        theme::color_swatch_sized(ui, pal, 42.0, 10.0, &filament.color_hex);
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
                                tags.push(format::color_label(&filament.color_hex, app.lang));
                            }
                            tags.push(match filament.status.as_str() {
                                "used_up" => app.t("Opgebruikt", "Used up").to_string(),
                                "archived" => app.t("Gearchiveerd", "Archived").to_string(),
                                _ => app.t("Actief", "Active").to_string(),
                            });
                            if filament.remaining_g.unwrap_or(filament.roll_weight_g) <= app.settings.low_stock_g {
                                tags.push(app.t("Lage voorraad", "Low stock").to_string());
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
