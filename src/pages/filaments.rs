//! Filament library: price per kilogram, colour swatches, stock and roll
//! weights in one scannable shelf of profiles.

use eframe::egui;
use egui::RichText;

use crate::app::{page_header, App, ConfirmAction, ToastKind};
use crate::format;
use crate::models::FilamentProfile;
use crate::pages::charts::{self, Columns, Figure, Rank, Series, Unit};
use crate::pages::widgets;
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
        if let Some(tab) = widgets::tabs(ui, &pal, &tab_labels, self.filament_tab.min(2)) {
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

        ui.horizontal_wrapped(|ui| {
            let hint = self.t("Zoek op merk, materiaal of kleur", "Search by brand, material or colour");
            if theme::search_field(ui, &pal, &mut self.filament_search, hint, 300.0) {
                self.filaments = self.db.list_filaments(&self.filament_search);
            }
            let missing = self.filaments.iter().filter(|f| !has_price(f)).count();
            let mut text = format!("{} {}", self.filaments.len(), self.t("profielen", "profiles"));
            if missing > 0 {
                text += &format!("  \u{00b7}  {missing} {}", self.t("zonder prijs", "without a price"));
            }
            ui.label(RichText::new(text).size(12.5).color(if missing > 0 { pal.warning } else { pal.muted }));
        });
        ui.add_space(8.0);

        if self.filaments.is_empty() {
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
        } else {
            let wide = ui.available_width() >= 780.0;
            let widths: &[f32] = if wide { &[52.0, 1.5, 150.0, 1.0, 110.0, 30.0] } else { &[52.0, 1.0, 110.0, 30.0] };
            if wide {
                let titles = [
                    ("", false),
                    (self.t("Filament", "Filament"), false),
                    (self.t("Prijs per kg", "Price per kg"), true),
                    (self.t("Voorraad", "Stock"), false),
                    (self.t("Status", "Status"), false),
                    ("", false),
                ];
                widgets::list_header(ui, &pal, &titles, widths);
            }
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for filament in &self.filaments {
                    match self.filament_row(ui, &pal, filament, widths) {
                        Some(RowChoice::Edit) => edit = filament.id,
                        Some(RowChoice::Delete) => remove = filament.id,
                        None => {}
                    }
                }
            });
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

fn has_price(filament: &FilamentProfile) -> bool {
    filament.price_set && filament.price_per_kg_cents() > 0
}

enum RowChoice {
    Edit,
    Delete,
}

impl App {
    fn filament_row(&self, ui: &mut egui::Ui, pal: &theme::Palette, filament: &FilamentProfile, widths: &[f32]) -> Option<RowChoice> {
        let wide = widths.len() > 4;
        let mut choice = None;
        let name = filament.display_name();
        let (rect, response) = widgets::list_row(ui, pal, 66.0, false);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &name));
        if response.clicked() {
            choice = Some(RowChoice::Edit);
        }
        let share = filament
            .remaining_g
            .filter(|_| filament.roll_weight_g > 0.0)
            .map(|left| (left / filament.roll_weight_g).clamp(0.0, 1.0) as f32);
        let mut cells = widgets::columns(rect, widths).into_iter();
        let mut next = || cells.next().unwrap_or(rect);
        widgets::cell(ui, next(), false, |ui| theme::spool(ui, pal, &filament.color_hex, share, 46.0));

        let area = next();
        let middle = area.center().y;
        let mut tags: Vec<String> = [&filament.brand, &filament.material].into_iter().filter(|tag| !tag.is_empty()).cloned().collect();
        if !filament.color_hex.is_empty() {
            tags.push(format::color_label(&filament.color_hex, self.lang));
        }
        if !filament.tray_info_idx.is_empty() {
            tags.push(format!("Tray {}", filament.tray_info_idx));
        }
        widgets::text_cell(ui, area.with_max_y(middle + 1.0).with_min_y(middle - 21.0), false, &name, 14.0, true, pal.text);
        widgets::text_cell(ui, area.with_min_y(middle + 1.0).with_max_y(middle + 19.0), false, &tags.join("  \u{00b7}  "), 12.0, false, pal.muted);

        let area = next();
        if has_price(filament) {
            widgets::text_cell(ui, area.with_max_y(middle + 1.0).with_min_y(middle - 21.0), true, &format::money(filament.price_per_kg_cents()), 14.0, true, pal.text);
            let roll = format!("{} / {} g", format::money(filament.purchase_price_cents), format::number(filament.roll_weight_g, 0));
            widgets::text_cell(ui, area.with_min_y(middle + 1.0).with_max_y(middle + 19.0), true, &roll, 12.0, false, pal.muted);
        } else {
            widgets::cell(ui, area, true, |ui| theme::status_badge(ui, pal, pal.warning, self.t("Prijs ontbreekt", "Price missing")));
        }

        if wide {
            let area = next();
            let low = filament.remaining_g.is_some_and(|left| left <= self.settings.low_stock_g);
            match (share, filament.remaining_g) {
                (Some(share), Some(left)) => {
                    let bar = area.with_max_y(middle - 5.0).with_min_y(middle - 13.0);
                    ui.painter().rect_filled(bar, 2.0, pal.surface_alt);
                    ui.painter().rect_filled(bar.with_max_x(bar.left() + bar.width() * share), 2.0, theme::swatch_fill(&filament.color_hex));
                    ui.painter().rect_stroke(bar, 2.0, egui::Stroke::new(1.0, theme::alpha(pal.text, 50)));
                    let text = format!("{} {} {} g", format::number(left, 0), self.t("van", "of"), format::number(filament.roll_weight_g, 0));
                    widgets::text_cell(ui, area.with_min_y(middle).with_max_y(middle + 18.0), false, &text, 12.0, false, if low { pal.warning } else { pal.muted });
                }
                _ => widgets::text_cell(ui, area, false, self.t("Niet bijgehouden", "Not tracked"), 12.0, false, pal.muted),
            }
            let (color, label) = match filament.status.as_str() {
                "used_up" => (pal.muted, self.t("Opgebruikt", "Used up")),
                "archived" => (pal.muted, self.t("Gearchiveerd", "Archived")),
                _ if low => (pal.warning, self.t("Lage voorraad", "Low stock")),
                _ => (pal.success, self.t("Actief", "Active")),
            };
            widgets::cell(ui, next(), false, |ui| theme::status_badge(ui, pal, color, label));
        }
        widgets::cell(ui, next(), true, |ui| {
            widgets::more_menu(ui, pal, |ui| {
                if ui.button(self.t("Bewerken", "Edit")).clicked() {
                    choice = Some(RowChoice::Edit);
                    ui.close_menu();
                }
                if ui.button(RichText::new(self.t("Verwijderen", "Delete")).color(pal.danger)).clicked() {
                    choice = Some(RowChoice::Delete);
                    ui.close_menu();
                }
            });
        });
        choice
    }

    fn filament_manager_tabs(&mut self, ui: &mut egui::Ui, pal: &theme::Palette) {
        if self.filament_tab == 1 {
            let purchases = self.purchases.clone();
            let spent = self.db.total_filament_spent_cents();
            let total_grams: f64 = purchases.iter().map(|p| p.quantity_g * p.rolls.max(1) as f64).sum();
            let total_cost: i64 = purchases.iter().map(|p| p.price_cents * p.rolls.max(1)).sum::<i64>().max(spent);
            let avg_kg = if total_grams > 0.0 { (total_cost as f64 * 1000.0 / total_grams).round() as i64 } else { 0 };
            charts::figures(
                ui,
                pal,
                &[
                    Figure::plain(self.t("Aankopen", "Purchases"), purchases.len().to_string(), String::new()),
                    Figure::plain(self.t("Totaal uitgegeven", "Total spent"), format::money(total_cost), String::new()),
                    Figure::plain(self.t("Gemiddelde prijs", "Average price"), format!("{} / kg", format::money(avg_kg)), String::new()),
                    Figure::plain(self.t("Totaal gekocht", "Total bought"), format::grams(total_grams), String::new()),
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
            if let Some(index) = widgets::table(ui, pal, &headers, &[1.0, 1.4, 1.0, 0.9, 0.6, 0.9, 1.0, 1.0], &rows, self.t("Nog geen aankopen geregistreerd.", "No purchases registered yet.")) {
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
            let low_names: Vec<String> = low.iter().map(|f| format!("{} ({})", f.display_name(), format::grams(f.remaining_or_weight()))).collect();
            charts::figures(
                ui,
                pal,
                &[
                    Figure::plain(self.t("Totale voorraad", "Total stock"), format::grams(stock_g), format!("{active} {}", if active == 1 { self.t("actieve rol", "active roll") } else { self.t("actieve rollen", "active rolls") })),
                    Figure::plain(self.t("Voorraadwaarde", "Stock value"), format::money(stock_value), String::new()),
                    Figure::plain(self.t("Totaal uitgegeven", "Total spent"), format::money(self.db.total_filament_spent_cents()), String::new()),
                    Figure::plain(self.t("Lage voorraad", "Low stock"), low.len().to_string(), low_names.join(", ")),
                ],
            );
            ui.add_space(10.0);
            let mut stock: Vec<Rank> = self
                .filaments
                .iter()
                .filter(|f| f.status == "active")
                .map(|f| Rank { name: f.display_name(), hex: Some(f.color_hex.clone()), value: f.remaining_or_weight(), note: String::new() })
                .collect();
            stock.sort_by(|a, b| b.value.total_cmp(&a.value));
            let months = self.months.clone();
            let labels: Vec<String> = months.iter().map(|(key, _)| format::month_label(key)).collect();
            let used = [Series::new(self.t("Filament", "Filament"), pal.accent, months.iter().map(|(_, s)| s.grams).collect())];
            let height = 42.0 * stock.len().clamp(4, 10) as f32 + 36.0;
            charts::pair(
                ui,
                0.5,
                |ui| charts::panel(ui, pal, self.t("Voorraad per rol", "Stock per roll"), "", |ui| charts::ranking(ui, pal, &stock, Unit::Grams, 10)),
                |ui| {
                    charts::panel(ui, pal, self.t("Verbruik per maand", "Usage per month"), "", |ui| {
                        charts::columns(ui, pal, &labels, &used, Columns::Stacked, Unit::Grams, height - 40.0, None);
                    })
                },
            );
            let (materials, colors) = self.usage_ranks(&self.db.total_consumption_by_material(), &self.db.total_consumption_by_color());
            charts::pair(
                ui,
                0.5,
                |ui| charts::panel(ui, pal, self.t("Verbruik per materiaal", "Usage per material"), "", |ui| charts::ranking(ui, pal, &materials, Unit::Grams, 8)),
                |ui| charts::panel(ui, pal, self.t("Verbruik per kleur", "Usage per colour"), "", |ui| charts::ranking(ui, pal, &colors, Unit::Grams, 8)),
            );
            ui.add_space(8.0);
            widgets::section(ui, pal, self.t("Recente aankopen", "Recent purchases"));
            let rows: Vec<Vec<String>> = self
                .purchases
                .iter()
                .take(8)
                .map(|p| vec![format::date(&p.purchase_date), format!("{} {}", p.brand, p.name), p.material.clone(), format::money(p.price_cents), format!("{} g", format::number(p.quantity_g, 0))])
                .collect();
            widgets::table(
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
