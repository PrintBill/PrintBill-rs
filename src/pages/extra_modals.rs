//! Editors for purchases, energy profiles, printers, cost items, clients,
//! quotes and orders. The quote and order editors include a line editor.

use eframe::egui;
use egui::{RichText, Vec2};

use crate::app::{App, ClientReturn};
use crate::format::{self, Currency};
use crate::i18n::Lang;
use crate::models::*;
use crate::pages::widgets;
use crate::theme;

impl App {
    pub fn extra_modals_visible(&self) -> bool {
        self.purchase_editor.is_some()
            || self.energy_editor.is_some()
            || self.printer_editor.is_some()
            || self.cost_editor.is_some()
            || self.client_editor.is_some()
            || self.quote_editor.is_some()
            || self.order_editor.is_some()
            || self.payment_editor.is_some()
    }

    pub fn extra_modals(&mut self, ctx: &egui::Context) {
        self.purchase_modal(ctx);
        self.energy_modal(ctx);
        self.printer_modal(ctx);
        self.cost_modal(ctx);
        self.quote_modal(ctx);
        self.order_modal(ctx);
        // The client dialog is drawn after the quote/order editor so it sits on
        // top when it was opened from the client dropdown.
        self.client_modal(ctx);
        self.payment_modal(ctx);
    }

    fn purchase_modal(&mut self, ctx: &egui::Context) {
        let Some(mut purchase) = self.purchase_editor.take() else { return };
        let pal = self.pal.clone();
        let mut close = false;
        let mut save = false;
        let title = self.t("Aankoop registreren", "Register purchase").to_string();
        let subtitle = self.t("Aankopen bepalen de gemiddelde aankoopprijs per rol.", "Purchases determine the average purchase price per roll.").to_string();
        let profiles: Vec<(i64, String)> = self
            .filaments
            .iter()
            .filter_map(|f| f.id.map(|id| (id, format!("{} - {} ({})", f.display_name(), f.material, format::money(f.price_per_kg_cents())))))
            .collect();
        let mut price_euro = purchase.price_cents as f64 / 100.0;
        widgets::modal_with_footer(ctx, &pal, &title, &subtitle, 560.0, |ui| {
            ui.vertical(|ui| {
                theme::small_label(ui, self.t("Filamentrol", "Filament roll"), &pal);
                let mut selected = purchase.profile_id.unwrap_or(0);
                widgets::dropdown(ui, &pal, "purchase_profile", &mut selected, &profiles.iter().map(|(id, label)| (*id, label.clone())).collect::<Vec<_>>());
                if selected != 0 && purchase.profile_id != Some(selected) {
                    purchase.profile_id = Some(selected);
                    if let Some(profile) = self.filaments.iter().find(|f| f.id == Some(selected)) {
                        purchase.brand = profile.brand.clone();
                        purchase.name = profile.name.clone();
                        purchase.material = profile.material.clone();
                        purchase.color_hex = profile.color_hex.clone();
                        purchase.price_cents = profile.purchase_price_cents;
                        price_euro = purchase.price_cents as f64 / 100.0;
                        if purchase.quantity_g <= 0.0 {
                            purchase.quantity_g = profile.roll_weight_g;
                        }
                    }
                }
            });
            ui.add_space(8.0);
            let mut rolls_text = purchase.rolls.max(1).to_string();
            theme::field_row(
                ui,
                &pal,
                &mut [
                    (self.t("Aankoopdatum", "Purchase date"), &mut purchase.purchase_date, "YYYY-MM-DD", 1.0),
                    (self.t("Aantal rollen", "Number of rolls"), &mut rolls_text, "1", 1.0),
                ],
            );
            purchase.rolls = rolls_text.trim().parse::<i64>().unwrap_or(1).clamp(1, 9999);
            ui.add_space(6.0);
            theme::field_row(
                ui,
                &pal,
                &mut [
                    (self.t("Merk", "Brand"), &mut purchase.brand, "", 1.0),
                    (self.t("Naam", "Name"), &mut purchase.name, "", 1.0),
                ],
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    theme::small_label(ui, self.t("Prijs per rol", "Price per roll"), &pal);
                    if ui
                        .add(
                            egui::DragValue::new(&mut price_euro)
                                .speed(0.1)
                                .fixed_decimals(2)
                                .range(0.0..=100000.0)
                                .suffix(format!(" {}", self.settings.currency_code)),
                        )
                        .changed()
                    {
                        purchase.price_cents = (price_euro * 100.0).round() as i64;
                    }
                });
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    theme::small_label(ui, self.t("Gewicht per rol (g)", "Weight per roll (g)"), &pal);
                    ui.add(
                        egui::DragValue::new(&mut purchase.quantity_g)
                            .speed(10.0)
                            .fixed_decimals(0)
                            .range(1.0..=100000.0)
                            .suffix(" g"),
                    );
                });
            });
            if let Some(profile) = purchase.profile_id.and_then(|id| self.filaments.iter().find(|f| f.id == Some(id))) {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!(
                        "{}: {} - {}: {}/kg",
                        self.t("Huidige voorraad", "Current stock"),
                        format!("{} g", format::number(profile.remaining_g.unwrap_or(profile.roll_weight_g), 0)),
                        self.t("Gemiddelde prijs", "Average price"),
                        format::money(self.db.average_purchase_price_per_kg_cents(profile.id.unwrap_or(0)).unwrap_or(profile.price_per_kg_cents()))
                    ))
                    .size(12.0)
                    .color(pal.muted),
                );
            }
            widgets::error_banner(ui, &pal, &self.editor_error);
        }, |ui| {
            widgets::footer_buttons(ui, &pal, &mut close, &mut save, self.t("Annuleren", "Cancel"), self.t("Opslaan", "Save"));
        });
        if save {
            self.purchase_editor = Some(purchase);
            self.save_purchase_editor();
        } else if close {
            self.purchase_editor = None;
            self.editor_error = None;
        } else {
            self.purchase_editor = Some(purchase);
        }
    }

    fn energy_modal(&mut self, ctx: &egui::Context) {
        let Some(mut profile) = self.energy_editor.take() else { return };
        let pal = self.pal.clone();
        let mut close = false;
        let mut save = false;
        let title = if profile.id.is_some() {
            self.t("Elektriciteitsprofiel bewerken", "Edit electricity profile").to_string()
        } else {
            self.t("Nieuw elektriciteitsprofiel", "New electricity profile").to_string()
        };
        let subtitle = self.t("Tarief per kWh. Bestaande prints behouden hun eigen tarief.", "Rate per kWh. Existing prints keep their own rate.").to_string();
        let mut price_euro = profile.price_cents_per_kwh as f64 / 100.0;
        widgets::modal_with_footer(ctx, &pal, &title, &subtitle, 520.0, |ui| {
            theme::text_field(ui, self.t("Naam", "Name"), &mut profile.name, &pal, self.t("Bijv. Dagtarief", "E.g. Day tariff"));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    theme::small_label(ui, self.t("Tarief per kWh", "Rate per kWh"), &pal);
                    if ui
                        .add(
                            egui::DragValue::new(&mut price_euro)
                                .speed(0.01)
                                .fixed_decimals(2)
                                .range(0.0..=100.0)
                                .suffix(format!(" {}/kWh", format::current_currency().symbol())),
                        )
                        .changed()
                    {
                        profile.price_cents_per_kwh = (price_euro * 100.0).round() as i64;
                    }
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    theme::small_label(ui, self.t("Standaardprofiel", "Default profile"), &pal);
                    let mut is_default = profile.is_default;
                    if ui.checkbox(&mut is_default, self.t("Gebruik als standaard", "Use as default")).changed() {
                        profile.is_default = is_default;
                    }
                });
            });
            ui.add_space(6.0);
            ui.checkbox(&mut profile.archived, self.t("Gearchiveerd (niet beschikbaar voor nieuwe printers)", "Archived (not available for new printers)"));
            ui.add_space(6.0);
            theme::multiline_field(ui, self.t("Notities", "Notes"), &mut profile.notes, &pal, 2);
            widgets::error_banner(ui, &pal, &self.editor_error);
        }, |ui| {
            widgets::footer_buttons(ui, &pal, &mut close, &mut save, self.t("Annuleren", "Cancel"), self.t("Opslaan", "Save"));
        });
        if save {
            self.energy_editor = Some(profile);
            self.save_energy_editor();
        } else if close {
            self.energy_editor = None;
            self.editor_error = None;
        } else {
            self.energy_editor = Some(profile);
        }
    }

    fn printer_modal(&mut self, ctx: &egui::Context) {
        let Some(mut printer) = self.printer_editor.take() else { return };
        let pal = self.pal.clone();
        let mut close = false;
        let mut save = false;
        let title = if printer.id.is_some() {
            self.t("Printer bewerken", "Edit printer").to_string()
        } else {
            self.t("Nieuwe printer", "New printer").to_string()
        };
        let subtitle = self.t("Eigen vermogen, elektriciteitsprofiel en machine-uurtarief.", "Own power, electricity profile and machine hourly rate.").to_string();
        let profiles: Vec<(i64, String)> = self
            .energy_profiles
            .iter()
            .filter(|p| !p.archived || p.id == printer.electricity_profile_id)
            .filter_map(|p| p.id.map(|id| (id, format!("{} ({}/kWh)", p.name, format::money(p.price_cents_per_kwh)))))
            .collect();
        let mut rate_euro = printer.machine_rate_cents_per_hour as f64 / 100.0;
        widgets::modal_with_footer(ctx, &pal, &title, &subtitle, 560.0, |ui| {
            theme::field_row(
                ui,
                &pal,
                &mut [
                    (self.t("Naam", "Name"), &mut printer.name, "P1S", 1.0),
                    (self.t("Merk", "Brand"), &mut printer.brand, "Bambu Lab", 1.0),
                ],
            );
            ui.add_space(6.0);
            theme::text_field(ui, self.t("Model", "Model"), &mut printer.model, &pal, "X1 Carbon");
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    theme::small_label(ui, self.t("Max. vermogen (W)", "Max. power (W)"), &pal);
                    ui.add(egui::DragValue::new(&mut printer.max_power_watts).speed(5.0).range(0..=20000).suffix(" W"));
                });
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    theme::small_label(ui, self.t("Machine-uurtarief", "Machine hourly rate"), &pal);
                    if ui
                        .add(
                            egui::DragValue::new(&mut rate_euro)
                                .speed(0.05)
                                .fixed_decimals(2)
                                .range(0.0..=1000.0)
                                .suffix(format!(" {}/h", format::current_currency().symbol())),
                        )
                        .changed()
                    {
                        printer.machine_rate_cents_per_hour = (rate_euro * 100.0).round() as i64;
                    }
                });
            });
            ui.add_space(8.0);
            ui.vertical(|ui| {
                theme::small_label(ui, self.t("Elektriciteitsprofiel", "Electricity profile"), &pal);
                let mut selected = printer.electricity_profile_id.unwrap_or(0);
                let mut options = vec![(0, self.t("Geen profiel", "No profile").to_string())];
                options.extend(profiles.iter().cloned());
                widgets::dropdown(ui, &pal, "printer_energy", &mut selected, &options);
                printer.electricity_profile_id = if selected == 0 { None } else { Some(selected) };
            });
            ui.add_space(6.0);
            ui.checkbox(&mut printer.active, self.t("Actieve printer", "Active printer"));
            ui.add_space(6.0);
            theme::multiline_field(ui, self.t("Notities", "Notes"), &mut printer.notes, &pal, 2);
            widgets::error_banner(ui, &pal, &self.editor_error);
        }, |ui| {
            widgets::footer_buttons(ui, &pal, &mut close, &mut save, self.t("Annuleren", "Cancel"), self.t("Opslaan", "Save"));
        });
        if save {
            self.printer_editor = Some(printer);
            self.save_printer_editor();
        } else if close {
            self.printer_editor = None;
            self.editor_error = None;
        } else {
            self.printer_editor = Some(printer);
        }
    }

    fn cost_modal(&mut self, ctx: &egui::Context) {
        let Some(mut cost) = self.cost_editor.take() else { return };
        let pal = self.pal.clone();
        let mut close = false;
        let mut save = false;
        let title = if cost.id.is_some() {
            self.t("Kostenpost bewerken", "Edit cost item").to_string()
        } else {
            self.t("Nieuwe kostenpost", "New cost item").to_string()
        };
        let subtitle = self.t("Eigen kosten zoals lijm, tape of verpakking.", "Custom costs such as glue, tape or packaging.").to_string();
        let mut amount_euro = cost.amount_cents as f64 / 100.0;
        let prints: Vec<(i64, String)> = self
            .prints
            .iter()
            .filter_map(|p| p.id.map(|id| (id, p.name.clone())))
            .collect();
        let projects: Vec<(i64, String)> = self.projects.iter().filter_map(|p| p.id.map(|id| (id, p.name.clone()))).collect();
        widgets::modal_with_footer(ctx, &pal, &title, &subtitle, 540.0, |ui| {
            theme::field_row(
                ui,
                &pal,
                &mut [
                    (self.t("Naam", "Name"), &mut cost.name, self.t("Lijm", "Glue"), 1.2),
                    (self.t("Datum", "Date"), &mut cost.cost_date, "YYYY-MM-DD", 0.8),
                ],
            );
            ui.add_space(6.0);
            ui.vertical(|ui| {
                theme::small_label(ui, self.t("Bedrag", "Amount"), &pal);
                ui.add(
                    egui::DragValue::new(&mut amount_euro)
                        .speed(0.1)
                        .fixed_decimals(2)
                        .range(0.0..=100000.0)
                        .suffix(format!(" {}", self.settings.currency_code)),
                );
                cost.amount_cents = (amount_euro * 100.0).round() as i64;
            });
            ui.add_space(6.0);
            theme::text_field(ui, self.t("Omschrijving", "Description"), &mut cost.description, &pal, "");
            ui.add_space(6.0);
            ui.horizontal_top(|ui| {
                let half = (ui.available_width() - 24.0) / 2.0;
                ui.vertical(|ui| {
                    ui.set_max_width(half);
                    theme::small_label(ui, self.t("Koppelen aan print (optioneel)", "Link to print (optional)"), &pal);
                    let mut selected = cost.print_id.unwrap_or(0);
                    let mut options = vec![(0, self.t("Geen print", "No print").to_string())];
                    options.extend(prints.iter().cloned());
                    widgets::dropdown(ui, &pal, "cost_print", &mut selected, &options);
                    cost.print_id = if selected == 0 { None } else { Some(selected) };
                });
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.set_max_width(half);
                    theme::small_label(ui, self.t("Koppelen aan project (optioneel)", "Link to project (optional)"), &pal);
                    let mut selected = cost.project_id.unwrap_or(0);
                    let mut options = vec![(0, self.t("Geen project", "No project").to_string())];
                    options.extend(projects.iter().cloned());
                    widgets::dropdown(ui, &pal, "cost_project", &mut selected, &options);
                    cost.project_id = if selected == 0 { None } else { Some(selected) };
                });
            });
            ui.add_space(8.0);
            ui.label(
                RichText::new(self.t(
                    "Gekoppelde kostenposten worden bij de print opgeteld als eigen kosten en blijven zichtbaar in rapporten.",
                    "Linked cost items are added to the print as custom costs and stay visible in reports.",
                ))
                .size(11.5)
                .color(pal.muted),
            );
            widgets::error_banner(ui, &pal, &self.editor_error);
        }, |ui| {
            widgets::footer_buttons(ui, &pal, &mut close, &mut save, self.t("Annuleren", "Cancel"), self.t("Opslaan", "Save"));
        });
        if save {
            self.cost_editor = Some(cost);
            self.save_cost_editor();
        } else if close {
            self.cost_editor = None;
            self.editor_error = None;
        } else {
            self.cost_editor = Some(cost);
        }
    }

    fn client_modal(&mut self, ctx: &egui::Context) {
        let Some(mut client) = self.client_editor.take() else { return };
        let pal = self.pal.clone();
        let mut close = false;
        let mut save = false;
        let title = if client.id.is_some() {
            self.t("Klant bewerken", "Edit client").to_string()
        } else {
            self.t("Nieuwe klant", "New client").to_string()
        };
        let subtitle = self.t("Contactgegevens en notities.", "Contact details and notes.").to_string();
        widgets::modal_with_footer(ctx, &pal, &title, &subtitle, 620.0, |ui| {
            theme::field_row(
                ui,
                &pal,
                &mut [
                    (self.t("Naam", "Name"), &mut client.name, "", 1.2),
                    (self.t("Contactpersoon", "Contact person"), &mut client.contact_person, "", 1.0),
                ],
            );
            ui.add_space(6.0);
            theme::field_row(
                ui,
                &pal,
                &mut [
                    (self.t("E-mail", "Email"), &mut client.email, "", 1.0),
                    (self.t("Telefoon", "Phone"), &mut client.phone, "", 1.0),
                ],
            );
            ui.add_space(6.0);
            theme::text_field(ui, self.t("Adres", "Address"), &mut client.address, &pal, "");
            ui.add_space(6.0);
            theme::field_row(
                ui,
                &pal,
                &mut [
                    (self.t("Postcode", "Postal code"), &mut client.postal_code, "", 0.6),
                    (self.t("Plaats", "City"), &mut client.city, "", 1.0),
                    (self.t("Land", "Country"), &mut client.country, "", 0.8),
                ],
            );
            ui.add_space(6.0);
            theme::text_field(ui, self.t("Btw-nummer", "VAT number"), &mut client.vat_number, &pal, "");
            ui.add_space(6.0);
            theme::multiline_field(ui, self.t("Notities", "Notes"), &mut client.notes, &pal, 3);
            ui.add_space(6.0);
            ui.checkbox(&mut client.archived, self.t("Gearchiveerd", "Archived"));
            widgets::error_banner(ui, &pal, &self.editor_error);
        }, |ui| {
            widgets::footer_buttons(ui, &pal, &mut close, &mut save, self.t("Annuleren", "Cancel"), self.t("Opslaan", "Save"));
        });
        if save {
            self.client_editor = Some(client);
            self.save_client_editor();
        } else if close {
            self.client_editor = None;
            self.client_return = None;
            self.editor_error = None;
        } else {
            self.client_editor = Some(client);
        }
    }

    fn quote_modal(&mut self, ctx: &egui::Context) {
        let Some(mut quote) = self.quote_editor.take() else { return };
        let pal = self.pal.clone();
        let mut close = false;
        let mut save = false;
        let title = if quote.id.is_some() {
            self.t("Offerte bewerken", "Edit quote").to_string()
        } else {
            self.t("Nieuwe offerte", "New quote").to_string()
        };
        let subtitle = self.t("Regels, prijzen en btw. Bij opslaan wordt een PDF gemaakt.", "Lines, prices and VAT. A PDF is made on save.").to_string();
        let client_options: Vec<(i64, String)> = self
            .clients
            .iter()
            .filter(|c| !c.archived || c.id == quote.client_id)
            .filter_map(|c| {
                c.id.map(|id| {
                    let name = if c.archived {
                        format!("{} ({})", c.name, self.t("Gearchiveerd", "Archived"))
                    } else {
                        c.name.clone()
                    };
                    (id, name)
                })
            })
            .collect();
        for item in quote.items.iter_mut() {
            item.unit = format::normalize_unit(&item.unit).to_string();
        }
        let mut remove_line: Option<usize> = None;
        let mut add_client = false;
        widgets::modal_with_footer(ctx, &pal, &title, &subtitle, 780.0, |ui| {
            let total_w = ui.available_width();
            let client_w = ((total_w - 8.0) * 0.68).max(160.0);
            let status_w = (total_w - 8.0 - client_w).max(120.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.allocate_ui_with_layout(egui::vec2(client_w, 40.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(client_w);
                    theme::small_label(ui, self.t("Klant", "Client"), &pal);
                    let mut selected = quote.client_id.unwrap_or(0);
                    let current_client = if selected == 0 {
                        self.t("Geen klant", "No client").to_string()
                    } else {
                        client_options
                            .iter()
                            .find(|(id, _)| *id == selected)
                            .map(|(_, name)| name.clone())
                            .unwrap_or_else(|| self.t("Geen klant", "No client").to_string())
                    };
                    egui::ComboBox::from_id_salt("quote_client")
                        .selected_text(RichText::new(current_client).size(12.0).color(pal.text))
                        .width((client_w - 4.0).max(110.0))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut selected, 0i64, self.t("Geen klant", "No client"));
                            for (id, name) in &client_options {
                                ui.selectable_value(&mut selected, *id, name);
                            }
                            ui.separator();
                            if ui
                                .selectable_label(false, format!("+ {}", self.t("Klant toevoegen", "Add client")))
                                .clicked()
                            {
                                add_client = true;
                            }
                        });
                    quote.client_id = if selected == 0 { None } else { Some(selected) };
                });
                ui.allocate_ui_with_layout(egui::vec2(status_w, 40.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(status_w);
                    theme::small_label(ui, self.t("Status", "Status"), &pal);
                    let mut status = quote.status.clone();
                    let options: Vec<(String, String)> = vec![
                        ("draft".to_string(), self.t("Concept", "Draft").to_string()),
                        ("sent".to_string(), self.t("Verzonden", "Sent").to_string()),
                        ("accepted".to_string(), self.t("Akkoord", "Accepted").to_string()),
                        ("rejected".to_string(), self.t("Afgewezen", "Rejected").to_string()),
                        ("expired".to_string(), self.t("Verlopen", "Expired").to_string()),
                    ];
                    widgets::dropdown(ui, &pal, "quote_status", &mut status, &options);
                    quote.status = status;
                });
            });
            ui.add_space(6.0);
            theme::text_field(ui, self.t("Titel", "Title"), &mut quote.title, &pal, "");
            ui.add_space(6.0);
            theme::field_row(
                ui,
                &pal,
                &mut [
                    (self.t("Offertedatum", "Quote date"), &mut quote.quote_date, "YYYY-MM-DD", 1.0),
                    (self.t("Geldig tot", "Valid until"), &mut quote.valid_until, "YYYY-MM-DD", 1.0),
                ],
            );
            ui.add_space(8.0);
            theme::divider(ui, &pal);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(self.t("Regels", "Lines")).size(12.5).family(theme::bold()).color(pal.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::secondary_small(ui, &pal, self.t("+ Regel", "+ Line")).clicked() {
                        let position = quote.items.len() as i64 + 1;
                        quote.items.push(QuoteItem { position, quantity: 1, unit: "piece".to_string(), ..Default::default() });
                    }
                });
            });
            ui.add_space(4.0);
            let qty_w = 56.0;
            let unit_w = 112.0;
            let price_w = 88.0;
            let cost_w = 88.0;
            let total_w = 96.0;
            let fixed = 16.0 + qty_w + unit_w + price_w + cost_w + total_w + 6.0 * 4.0;
            let row_w = ui.available_width().max(fixed + 160.0);
            let desc_w = (row_w - fixed).max(160.0);
            egui::ScrollArea::horizontal()
                .id_salt("quote_lines_scroll")
                .auto_shrink([true, true])
                .show(ui, |ui| {
                    ui.set_width(row_w);
                    line_items_header(
                        ui,
                        &pal,
                        desc_w,
                        qty_w,
                        unit_w,
                        price_w,
                        cost_w,
                        total_w,
                        (
                            self.t("Omschrijving", "Description"),
                            self.t("Aantal", "Qty"),
                            self.t("Eenheid", "Unit"),
                            self.t("Verkoopprijs", "Sale price"),
                            self.t("Kostprijs", "Cost price"),
                            self.t("Regeltotaal", "Line total"),
                        ),
                    );
                    ui.add_space(2.0);
                    for (index, item) in quote.items.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if ui.add(egui::Button::new(RichText::new("x").color(pal.danger)).frame(false)).clicked() {
                                remove_line = Some(index);
                            }
                            ui.add_sized(
                                [desc_w, 32.0],
                                egui::TextEdit::singleline(&mut item.description)
                                    .hint_text(egui::RichText::new(self.t("Omschrijving", "Description")).color(pal.muted))
                                    .margin(Vec2::new(9.0, 7.0)),
                            );
                            ui.add_sized([qty_w, 32.0], egui::DragValue::new(&mut item.quantity).speed(1.0).range(1..=100000));
                            let mut unit_code = format::normalize_unit(&item.unit).to_string();
                            ui.scope(|ui| {
                                ui.spacing_mut().interact_size.y = 32.0;
                                ui.spacing_mut().button_padding = Vec2::new(8.0, 6.0);
                                egui::ComboBox::from_id_salt(("quote_unit", index))
                                    .selected_text(RichText::new(format::unit_label(&unit_code, self.lang)).size(12.0).color(pal.text))
                                    .width(unit_w - 8.0)
                                    .show_ui(ui, |ui| {
                                        for code in format::UNITS {
                                            ui.selectable_value(&mut unit_code, code.to_string(), format::unit_label(code, self.lang));
                                        }
                                    });
                            });
                            item.unit = format::normalize_unit(&unit_code).to_string();
                            let mut unit = item.unit_price_cents as f64 / 100.0;
                            if ui
                                .add_sized([price_w, 32.0], egui::DragValue::new(&mut unit).speed(0.5).fixed_decimals(2).range(0.0..=1_000_000.0))
                                .changed()
                            {
                                item.unit_price_cents = (unit * 100.0).round() as i64;
                            }
                            let mut cost = item.cost_cents as f64 / 100.0;
                            if ui
                                .add_sized([cost_w, 32.0], egui::DragValue::new(&mut cost).speed(0.5).fixed_decimals(2).range(0.0..=1_000_000.0))
                                .changed()
                            {
                                item.cost_cents = (cost * 100.0).round() as i64;
                            }
                            ui.allocate_ui_with_layout(egui::vec2(total_w, 32.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.set_width(total_w);
                                ui.label(RichText::new(format::money(item.line_total_cents())).size(11.5).color(pal.text));
                            });
                        });
                    }
                });
            if let Some(index) = remove_line {
                if index < quote.items.len() {
                    quote.items.remove(index);
                }
            }
            if quote.items.is_empty() {
                ui.label(RichText::new(self.t("Voeg minstens een regel toe.", "Add at least one line.")).size(12.0).color(pal.muted));
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    theme::small_label(ui, self.t("Btw-tarief (%)", "VAT rate (%)"), &pal);
                    let mut percent = quote.vat_rate_bp as f64 / 100.0;
                    if ui.add(egui::DragValue::new(&mut percent).speed(0.5).fixed_decimals(2).range(0.0..=100.0).suffix(" %")).changed() {
                        quote.vat_rate_bp = (percent * 100.0).round() as i64;
                    }
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    theme::small_label(ui, self.t("Btw inbegrepen in prijzen", "VAT included in prices"), &pal);
                    ui.checkbox(&mut quote.vat_inclusive, self.t("Prijzen zijn inclusief btw", "Prices include VAT"));
                });
            });
            ui.add_space(6.0);
            theme::multiline_field(ui, self.t("Notities", "Notes"), &mut quote.notes, &pal, 2);
            let total: i64 = quote.items.iter().map(|i| i.line_total_cents()).sum();
            quote.subtotal_cents = total;
            quote.total_cents = total;
            ui.add_space(6.0);
            let (excl, vat, incl) = quote.vat_breakdown();
            ui.label(
                RichText::new(format!(
                    "{}: {}   {}: {}   {}: {}",
                    self.t("Excl. btw", "Excl. VAT"), format::money(excl),
                    self.t("Btw", "VAT"), format::money(vat),
                    self.t("Incl. btw", "Incl. VAT"), format::money(incl)
                ))
                .size(12.0)
                .family(theme::bold())
                .color(pal.text),
            );
            widgets::error_banner(ui, &pal, &self.editor_error);
        }, |ui| {
            widgets::footer_buttons(ui, &pal, &mut close, &mut save, self.t("Annuleren", "Cancel"), self.t("Opslaan en PDF maken", "Save and make PDF"));
        });
        if save {
            self.quote_editor = Some(quote);
            self.save_quote_editor();
        } else if close {
            self.quote_editor = None;
            self.editor_error = None;
        } else {
            self.quote_editor = Some(quote);
            if add_client {
                // Reuse the existing client dialog and return to this quote with
                // the new client selected once it is saved.
                self.open_client_editor(None);
                self.client_return = Some(ClientReturn::Quote);
            }
        }
    }

    fn order_modal(&mut self, ctx: &egui::Context) {
        let Some(mut order) = self.order_editor.take() else { return };
        let pal = self.pal.clone();
        let mut close = false;
        let mut save = false;
        let title = if order.id.is_some() {
            self.t("Order bewerken", "Edit order").to_string()
        } else {
            self.t("Nieuwe order", "New order").to_string()
        };
        let subtitle = self.t("Klant, regels, kostprijs en deadline.", "Client, lines, cost price and deadline.").to_string();
        let client_options: Vec<(i64, String)> = self
            .clients
            .iter()
            .filter(|c| !c.archived || c.id == order.client_id)
            .filter_map(|c| {
                c.id.map(|id| {
                    let name = if c.archived {
                        format!("{} ({})", c.name, self.t("Gearchiveerd", "Archived"))
                    } else {
                        c.name.clone()
                    };
                    (id, name)
                })
            })
            .collect();
        for item in order.items.iter_mut() {
            item.unit = format::normalize_unit(&item.unit).to_string();
        }
        let mut remove_line: Option<usize> = None;
        let mut add_client = false;
        widgets::modal_with_footer(ctx, &pal, &title, &subtitle, 780.0, |ui| {
            let total_w = ui.available_width();
            let client_w = ((total_w - 8.0) * 0.68).max(160.0);
            let status_w = (total_w - 8.0 - client_w).max(120.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.allocate_ui_with_layout(egui::vec2(client_w, 40.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(client_w);
                    theme::small_label(ui, self.t("Klant", "Client"), &pal);
                    let mut selected = order.client_id.unwrap_or(0);
                    let current_client = if selected == 0 {
                        self.t("Geen klant", "No client").to_string()
                    } else {
                        client_options
                            .iter()
                            .find(|(id, _)| *id == selected)
                            .map(|(_, name)| name.clone())
                            .unwrap_or_else(|| self.t("Geen klant", "No client").to_string())
                    };
                    egui::ComboBox::from_id_salt("order_client")
                        .selected_text(RichText::new(current_client).size(12.0).color(pal.text))
                        .width((client_w - 4.0).max(110.0))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut selected, 0i64, self.t("Geen klant", "No client"));
                            for (id, name) in &client_options {
                                ui.selectable_value(&mut selected, *id, name);
                            }
                            ui.separator();
                            if ui
                                .selectable_label(false, format!("+ {}", self.t("Klant toevoegen", "Add client")))
                                .clicked()
                            {
                                add_client = true;
                            }
                        });
                    order.client_id = if selected == 0 { None } else { Some(selected) };
                });
                ui.allocate_ui_with_layout(egui::vec2(status_w, 40.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(status_w);
                    theme::small_label(ui, self.t("Status", "Status"), &pal);
                    let mut status = order.status.clone();
                    let options = vec![
                        ("new".to_string(), self.t("Nieuw", "New").to_string()),
                        ("in_progress".to_string(), self.t("In uitvoering", "In progress").to_string()),
                        ("ready".to_string(), self.t("Klaar", "Ready").to_string()),
                        ("delivered".to_string(), self.t("Geleverd", "Delivered").to_string()),
                        ("cancelled".to_string(), self.t("Geannuleerd", "Cancelled").to_string()),
                    ];
                    widgets::dropdown(ui, &pal, "order_status", &mut status, &options);
                    order.status = status;
                });
            });
            ui.add_space(6.0);
            theme::text_field(ui, self.t("Titel", "Title"), &mut order.title, &pal, "");
            ui.add_space(6.0);
            theme::field_row(
                ui,
                &pal,
                &mut [
                    (self.t("Orderdatum", "Order date"), &mut order.order_date, "YYYY-MM-DD", 1.0),
                    (self.t("Deadline", "Deadline"), &mut order.deadline, "YYYY-MM-DD", 1.0),
                ],
            );
            ui.add_space(8.0);
            theme::divider(ui, &pal);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(self.t("Regels", "Lines")).size(12.5).family(theme::bold()).color(pal.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::secondary_small(ui, &pal, self.t("+ Regel", "+ Line")).clicked() {
                        let position = order.items.len() as i64 + 1;
                        order.items.push(OrderItem { position, quantity: 1, unit: "piece".to_string(), ..Default::default() });
                    }
                });
            });
            ui.add_space(4.0);
            let qty_w = 56.0;
            let unit_w = 112.0;
            let price_w = 88.0;
            let cost_w = 88.0;
            let total_w = 96.0;
            let fixed = 16.0 + qty_w + unit_w + price_w + cost_w + total_w + 6.0 * 4.0;
            let row_w = ui.available_width().max(fixed + 160.0);
            let desc_w = (row_w - fixed).max(160.0);
            egui::ScrollArea::horizontal()
                .id_salt("order_lines_scroll")
                .auto_shrink([true, true])
                .show(ui, |ui| {
                    ui.set_width(row_w);
                    line_items_header(
                        ui,
                        &pal,
                        desc_w,
                        qty_w,
                        unit_w,
                        price_w,
                        cost_w,
                        total_w,
                        (
                            self.t("Omschrijving", "Description"),
                            self.t("Aantal", "Qty"),
                            self.t("Eenheid", "Unit"),
                            self.t("Verkoopprijs", "Sale price"),
                            self.t("Kostprijs", "Cost price"),
                            self.t("Regeltotaal", "Line total"),
                        ),
                    );
                    ui.add_space(2.0);
                    for (index, item) in order.items.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if ui.add(egui::Button::new(RichText::new("x").color(pal.danger)).frame(false)).clicked() {
                                remove_line = Some(index);
                            }
                            ui.add_sized(
                                [desc_w, 32.0],
                                egui::TextEdit::singleline(&mut item.description)
                                    .hint_text(egui::RichText::new(self.t("Omschrijving", "Description")).color(pal.muted))
                                    .margin(Vec2::new(9.0, 7.0)),
                            );
                            ui.add_sized([qty_w, 32.0], egui::DragValue::new(&mut item.quantity).speed(1.0).range(1..=100000));
                            let mut unit_code = format::normalize_unit(&item.unit).to_string();
                            ui.scope(|ui| {
                                ui.spacing_mut().interact_size.y = 32.0;
                                ui.spacing_mut().button_padding = Vec2::new(8.0, 6.0);
                                egui::ComboBox::from_id_salt(("order_unit", index))
                                    .selected_text(RichText::new(format::unit_label(&unit_code, self.lang)).size(12.0).color(pal.text))
                                    .width(unit_w - 8.0)
                                    .show_ui(ui, |ui| {
                                        for code in format::UNITS {
                                            ui.selectable_value(&mut unit_code, code.to_string(), format::unit_label(code, self.lang));
                                        }
                                    });
                            });
                            item.unit = format::normalize_unit(&unit_code).to_string();
                            let mut unit = item.unit_price_cents as f64 / 100.0;
                            if ui
                                .add_sized([price_w, 32.0], egui::DragValue::new(&mut unit).speed(0.5).fixed_decimals(2).range(0.0..=1_000_000.0))
                                .changed()
                            {
                                item.unit_price_cents = (unit * 100.0).round() as i64;
                            }
                            let mut cost = item.cost_cents as f64 / 100.0;
                            if ui
                                .add_sized([cost_w, 32.0], egui::DragValue::new(&mut cost).speed(0.5).fixed_decimals(2).range(0.0..=1_000_000.0))
                                .changed()
                            {
                                item.cost_cents = (cost * 100.0).round() as i64;
                            }
                            ui.allocate_ui_with_layout(egui::vec2(total_w, 32.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.set_width(total_w);
                                ui.label(RichText::new(format::money(item.line_total_cents())).size(11.5).color(pal.text));
                            });
                        });
                    }
                });
            if let Some(index) = remove_line {
                if index < order.items.len() {
                    order.items.remove(index);
                }
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    theme::small_label(ui, self.t("Btw-tarief (%)", "VAT rate (%)"), &pal);
                    let mut percent = order.vat_rate_bp as f64 / 100.0;
                    if ui.add(egui::DragValue::new(&mut percent).speed(0.5).fixed_decimals(2).range(0.0..=100.0).suffix(" %")).changed() {
                        order.vat_rate_bp = (percent * 100.0).round() as i64;
                    }
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    theme::small_label(ui, self.t("Btw inbegrepen in prijzen", "VAT included in prices"), &pal);
                    ui.checkbox(&mut order.vat_inclusive, self.t("Prijzen zijn inclusief btw", "Prices include VAT"));
                });
            });
            ui.add_space(6.0);
            theme::multiline_field(ui, self.t("Notities", "Notes"), &mut order.notes, &pal, 2);
            order.total_cents = order.items.iter().map(|i| i.line_total_cents()).sum();
            order.cost_cents = order.items.iter().map(|i| i.cost_cents * i.quantity.max(1)).sum();
            ui.add_space(6.0);
            let (excl, vat, incl) = order.vat_breakdown();
            ui.label(
                RichText::new(format!(
                    "{}: {}   {}: {}   {}: {}   {}: {}",
                    self.t("Omzet excl. btw", "Revenue excl. VAT"), format::money(excl),
                    self.t("Btw", "VAT"), format::money(vat),
                    self.t("Incl. btw", "Incl. VAT"), format::money(incl),
                    self.t("Kosten", "Costs"), format::money(order.cost_cents)
                ))
                .size(12.0)
                .family(theme::bold())
                .color(pal.text),
            );
            widgets::error_banner(ui, &pal, &self.editor_error);
        }, |ui| {
            widgets::footer_buttons(ui, &pal, &mut close, &mut save, self.t("Annuleren", "Cancel"), self.t("Opslaan", "Save"));
        });
        if save {
            self.order_editor = Some(order);
            self.save_order_editor();
        } else if close {
            self.order_editor = None;
            self.editor_error = None;
        } else {
            self.order_editor = Some(order);
            if add_client {
                // Reuse the existing client dialog and return to this order with
                // the new client selected once it is saved.
                self.open_client_editor(None);
                self.client_return = Some(ClientReturn::Order);
            }
        }
    }

    fn payment_modal(&mut self, ctx: &egui::Context) {
        let Some(mut invoice) = self.payment_editor.take() else { return };
        let pal = self.pal.clone();
        let total = invoice.grand_total_cents();
        let title = self.t("Betaling bijwerken", "Update payment").to_string();
        let subtitle = format!(
            "{}  \u{00b7}  {}  \u{00b7}  {}",
            invoice.document_number,
            self.t("Totaal", "Total"),
            format::money(total)
        );
        if invoice.payment_status.trim().is_empty() {
            invoice.payment_status = "open".to_string();
        }
        let mut close = false;
        let mut save = false;
        widgets::modal_with_footer(ctx, &pal, &title, &subtitle, 500.0, |ui| {
            theme::small_label(ui, self.t("Betalingsstatus", "Payment status"), &pal);
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                for (status, label) in [
                    ("open", self.t("Nog te betalen", "To pay")),
                    ("partial", self.t("Gedeeltelijk betaald", "Partially paid")),
                    ("paid", self.t("Betaald", "Paid")),
                    ("cancelled", self.t("Geannuleerd", "Cancelled")),
                ] {
                    let active = invoice.payment_label() == status;
                    if theme::chip(ui, &pal, label, active).clicked() {
                        invoice.payment_status = status.to_string();
                        match status {
                            "open" => {
                                invoice.amount_paid_cents = 0;
                                invoice.paid_date.clear();
                            }
                            "partial" => {
                                invoice.paid_date.clear();
                                if invoice.amount_paid_cents <= 0 || invoice.amount_paid_cents >= total {
                                    invoice.amount_paid_cents = (total / 2).max(1);
                                }
                            }
                            "paid" => {
                                invoice.amount_paid_cents = total;
                                if invoice.paid_date.trim().is_empty() {
                                    invoice.paid_date = format::today_iso();
                                }
                            }
                            "cancelled" => {
                                invoice.amount_paid_cents = 0;
                                invoice.paid_date.clear();
                            }
                            _ => {}
                        }
                    }
                }
            });
            ui.add_space(8.0);
            egui::Frame::none()
                .fill(pal.surface_alt)
                .rounding(8.0)
                .stroke(egui::Stroke::new(1.0, theme::alpha(pal.border, 160)))
                .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                .show(ui, |ui| {
                    theme::constrain_width(ui, ui.available_width());
                    theme::kv(ui, &pal, self.t("Totaal", "Total"), &format::money(total));
                    ui.add_space(2.0);
                    theme::kv(ui, &pal, self.t("Betaald", "Paid"), &format::money(invoice.amount_paid_cents));
                    ui.add_space(2.0);
                    theme::kv(ui, &pal, self.t("Openstaand", "Outstanding"), &format::money(invoice.outstanding_cents()));
                });
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    theme::small_label(ui, self.t("Betaald bedrag", "Amount paid"), &pal);
                    let mut paid = invoice.amount_paid_cents as f64 / 100.0;
                    let editable = matches!(invoice.payment_status.as_str(), "open" | "partial");
                    if ui
                        .add_enabled(
                            editable,
                            egui::DragValue::new(&mut paid)
                                .speed(0.5)
                                .fixed_decimals(2)
                                .range(0.0..=1_000_000.0)
                                .suffix(format!(" {}", format::current_currency().symbol())),
                        )
                        .changed()
                    {
                        invoice.amount_paid_cents = (paid * 100.0).round() as i64;
                        if invoice.payment_status == "open" {
                            invoice.payment_status = "partial".to_string();
                        }
                    }
                });
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    theme::small_label(ui, self.t("Vervaldatum", "Due date"), &pal);
                    ui.add(
                        egui::TextEdit::singleline(&mut invoice.due_date)
                            .desired_width(118.0)
                            .margin(egui::vec2(9.0, 7.0))
                            .hint_text(egui::RichText::new("YYYY-MM-DD").color(pal.muted)),
                    );
                });
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    theme::small_label(ui, self.t("Betaald op", "Paid on"), &pal);
                    let paid_enabled = invoice.payment_status == "paid";
                    if ui
                        .add_enabled(
                            paid_enabled,
                            egui::TextEdit::singleline(&mut invoice.paid_date)
                                .desired_width(118.0)
                                .margin(egui::vec2(9.0, 7.0))
                                .hint_text(egui::RichText::new("YYYY-MM-DD").color(pal.muted)),
                        )
                        .changed()
                        && invoice.paid_date.trim().is_empty()
                        && paid_enabled
                    {
                        invoice.paid_date = format::today_iso();
                    }
                });
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new(self.t(
                    "De betaalstatus staat los van het document. De PDF en de printkosten blijven ongewijzigd.",
                    "Payment status is separate from the document. The PDF and print costs stay unchanged.",
                ))
                .size(11.5)
                .color(pal.muted),
            );
            widgets::error_banner(ui, &pal, &self.editor_error);
        }, |ui| {
            widgets::footer_buttons(
                ui,
                &pal,
                &mut close,
                &mut save,
                self.t("Annuleren", "Cancel"),
                self.t("Betaling opslaan", "Save payment"),
            );
        });
        if save {
            let partial_invalid = invoice.payment_status == "partial"
                && (invoice.amount_paid_cents <= 0 || invoice.amount_paid_cents >= total);
            if partial_invalid {
                self.editor_error = Some(self.t(
                    "Vul een betaald bedrag in dat groter is dan 0 en kleiner dan het totaal.",
                    "Enter a paid amount greater than zero and less than the total.",
                ).to_string());
                self.payment_editor = Some(invoice);
            } else {
                self.editor_error = None;
                self.save_invoice_payment(&invoice);
            }
        } else if close {
            self.payment_editor = None;
            self.editor_error = None;
        } else {
            self.payment_editor = Some(invoice);
        }
    }
}

fn line_items_header(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    desc_w: f32,
    qty_w: f32,
    unit_w: f32,
    price_w: f32,
    cost_w: f32,
    total_w: f32,
    labels: (&str, &str, &str, &str, &str, &str),
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.allocate_ui_with_layout(
            egui::vec2(16.0, 14.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_width(16.0);
            },
        );
        for (width, label) in [
            (desc_w, labels.0),
            (qty_w, labels.1),
            (unit_w, labels.2),
            (price_w, labels.3),
            (cost_w, labels.4),
        ] {
            ui.allocate_ui_with_layout(
                egui::vec2(width, 14.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_width(width);
                    theme::small_label(ui, label, pal);
                },
            );
        }
        ui.allocate_ui_with_layout(
            egui::vec2(total_w, 14.0),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                ui.set_width(total_w);
                theme::small_label(ui, labels.5, pal);
            },
        );
    });
}

pub fn currency_options() -> Vec<(String, String)> {
    ["EUR", "USD", "GBP", "CHF", "CAD"]
        .iter()
        .map(|code| (code.to_string(), Currency::from_code(code).name(Lang::En).to_string()))
        .collect()
}
