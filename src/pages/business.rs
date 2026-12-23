//! PrintBill Business: clients, quotes, orders and the print farm overview.
//! Only reachable when the application runs in Business (professional) mode.

use eframe::egui;
use egui::RichText;

use crate::app::{page_header, App, ConfirmAction, ToastKind};
use crate::format;
use crate::i18n::Lang;
use crate::models::*;
use crate::pages::widgets;
use crate::theme;

impl App {
    pub fn page_business(&mut self, ui: &mut egui::Ui) {
        if !self.settings.is_professional() {
            return;
        }
        let pal = self.pal.clone();
        let mut new_client = false;
        let mut edit_client: Option<i64> = None;
        let mut delete_client: Option<i64> = None;
        let mut new_quote = false;
        let mut edit_quote: Option<i64> = None;
        let mut quote_pdf: Option<i64> = None;
        let mut convert_quote: Option<i64> = None;
        let mut quote_status: Option<(i64, &'static str)> = None;
        let mut delete_quote: Option<i64> = None;
        let mut new_order = false;
        let mut edit_order: Option<i64> = None;
        let mut convert_order: Option<i64> = None;
        let mut order_status: Option<(i64, &'static str)> = None;
        let mut delete_order: Option<i64> = None;
        let mut open_invoice: Option<i64> = None;
        let mut reload_clients = false;
        let mut add_printer = false;
        let mut delete_printer: Option<i64> = None;

        page_header(
            ui,
            &pal,
            self.t("Zakelijk", "Business"),
            self.t(
                "Klanten, offertes, orders en printfarm",
                "Clients, quotes, orders and print farm",
            ),
            |ui| match self.business_tab {
                0 => {
                    if theme::primary(ui, &pal, self.t("Nieuwe klant", "New client")).clicked() {
                        new_client = true;
                    }
                }
                1 => {
                    if theme::primary(ui, &pal, self.t("Nieuwe offerte", "New quote")).clicked() {
                        new_quote = true;
                    }
                }
                2 => {
                    if theme::primary(ui, &pal, self.t("Nieuwe order", "New order")).clicked() {
                        new_order = true;
                    }
                }
                _ => {
                    if theme::primary(ui, &pal, self.t("Printer toevoegen", "Add printer")).clicked() {
                        add_printer = true;
                    }
                }
            },
        );

        let tabs = [
            self.t("Klanten", "Clients"),
            self.t("Offertes", "Quotes"),
            self.t("Orders", "Orders"),
            self.t("Printfarm", "Print farm"),
        ];
        if let Some(tab) = widgets::tabs(ui, &pal, &tabs, self.business_tab.min(3)) {
            self.business_tab = tab;
        }
        ui.add_space(12.0);

        match self.business_tab {
            0 => {
                egui::Frame::none()
                    .fill(pal.surface)
                    .rounding(10.0)
                    .stroke(egui::Stroke::new(1.0, pal.border))
                    .inner_margin(egui::Margin::symmetric(14.0, 8.0))
                    .show(ui, |ui| {
                        let hint = self.t("Zoek op naam, contact of plaats", "Search by name, contact or city");
                        if theme::search_field(ui, &pal, &mut self.client_search, hint, 320.0) {
                            self.clients = self.db.list_clients(true, &self.client_search);
                            reload_clients = true;
                        }
                    });
                ui.add_space(12.0);
                let headers = vec![
                    self.t("Klant", "Client").to_string(),
                    self.t("Contact", "Contact").to_string(),
                    self.t("Plaats", "City").to_string(),
                    self.t("Status", "Status").to_string(),
                ];
                let rows: Vec<Vec<String>> = self
                    .clients
                    .iter()
                    .map(|c| {
                        vec![
                            c.name.clone(),
                            if c.contact_person.is_empty() { c.email.clone() } else { c.contact_person.clone() },
                            c.city.clone(),
                            if c.archived { self.t("Gearchiveerd", "Archived").to_string() } else { self.t("Actief", "Active").to_string() },
                        ]
                    })
                    .collect();
                if let Some(index) = widgets::table(ui, &pal, &headers, &[2.0, 1.7, 1.2, 1.0], &rows, self.t("Nog geen klanten.", "No clients yet.")) {
                    self.selected_client = self.clients.get(index).and_then(|c| c.id);
                }
                ui.add_space(14.0);
                let selected = self
                    .selected_client
                    .and_then(|id| self.clients.iter().find(|c| c.id == Some(id)))
                    .cloned();
                if let Some(client) = selected {
                    let Some(id) = client.id else { return };
                    theme::plain_card(&pal).show(ui, |ui| {
                        let full = ui.available_width();
                        theme::constrain_width(ui, (full - 28.0).max(160.0));
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&client.name).size(15.0).family(theme::bold()).color(pal.text));
                                ui.label(
                                    RichText::new([
                                        client.contact_person.clone(),
                                        client.email.clone(),
                                        client.phone.clone(),
                                    ].into_iter().filter(|s| !s.trim().is_empty()).collect::<Vec<_>>().join(" - "))
                                    .size(11.5)
                                    .color(pal.muted),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if theme::secondary(ui, &pal, self.t("Bewerken", "Edit")).clicked() {
                                    edit_client = Some(id);
                                }
                                if theme::secondary(
                                    ui,
                                    &pal,
                                    if client.archived { self.t("Herstellen", "Restore") } else { self.t("Archiveren", "Archive") },
                                ).clicked() {
                                    match self.db.set_client_archived(id, !client.archived) {
                                        Ok(()) => {
                                            self.toast(self.t("Klant bijgewerkt", "Client updated"), ToastKind::Success);
                                            self.reload();
                                        }
                                        Err(error) => self.toast(crate::i18n::error_text(&error, self.lang), ToastKind::Error),
                                    }
                                }
                                if theme::danger_small(ui, &pal, self.t("Verwijderen", "Delete")).clicked() {
                                    delete_client = Some(id);
                                }
                            });
                        });
                        ui.add_space(6.0);
                        for (label, value) in [
                            (self.t("Adres", "Address"), format!("{} {} {}", client.address, client.postal_code, client.city)),
                            (self.t("Land", "Country"), client.country.clone()),
                            (self.t("Btw-nummer", "VAT number"), client.vat_number.clone()),
                            (self.t("Notities", "Notes"), client.notes.clone()),
                        ] {
                            if !value.trim().is_empty() {
                                theme::kv(ui, &pal, label, value.trim());
                            }
                        }
                        ui.add_space(8.0);
                        let history = self.db.client_invoices(id);
                        ui.label(RichText::new(self.t("Afrekeningen", "Statements")).size(12.5).family(theme::bold()).color(pal.text));
                        ui.add_space(4.0);
                        let rows: Vec<Vec<String>> = history
                            .iter()
                            .map(|i| {
                                vec![
                                    i.document_number.clone(),
                                    format::date(&i.created_at.get(0..10).unwrap_or("").to_string()),
                                    format::money(i.grand_total_cents()),
                                    i.payment_label_for(self.lang).to_string(),
                                    i.status_label_for(self.lang).to_string(),
                                ]
                            })
                            .collect();
                        widgets::table(
                            ui,
                            &pal,
                            &[
                                self.t("Nummer", "Number").to_string(),
                                self.t("Datum", "Date").to_string(),
                                self.t("Totaal", "Total").to_string(),
                                self.t("Betaling", "Payment").to_string(),
                                self.t("Status", "Status").to_string(),
                            ],
                            &[1.2, 1.1, 1.1, 1.1, 1.0],
                            &rows,
                            self.t("Geen afrekeningen voor deze klant.", "No statements for this client."),
                        );
                    });
                }
            }
            1 => {
                let headers = vec![
                    self.t("Offerte", "Quote").to_string(),
                    self.t("Klant", "Client").to_string(),
                    self.t("Titel", "Title").to_string(),
                    self.t("Status", "Status").to_string(),
                    self.t("Geldig tot", "Valid until").to_string(),
                    self.t("Totaal incl. btw", "Total incl. VAT").to_string(),
                ];
                let rows: Vec<Vec<String>> = self
                    .quotes
                    .iter()
                    .map(|q| {
                        let (_, _, incl) = q.vat_breakdown();
                        vec![
                            q.quote_number.clone(),
                            if q.client_name.is_empty() { "-".to_string() } else { q.client_name.clone() },
                            q.title.clone(),
                            q.status_label(self.lang).to_string(),
                            if q.valid_until.is_empty() { "-".to_string() } else { format::date(&q.valid_until) },
                            format::money(incl),
                        ]
                    })
                    .collect();
                if let Some(index) = widgets::table(ui, &pal, &headers, &[1.0, 1.5, 1.9, 1.0, 1.0, 1.2], &rows, self.t("Nog geen offertes.", "No quotes yet.")) {
                    self.selected_quote = self.quotes.get(index).and_then(|q| q.id);
                }
                ui.add_space(14.0);
                let selected = self
                    .selected_quote
                    .and_then(|id| self.quotes.iter().find(|q| q.id == Some(id)))
                    .cloned();
                if let Some(quote) = selected {
                    let Some(id) = quote.id else { return };
                    let (excl, vat, incl) = quote.vat_breakdown();
                    theme::plain_card(&pal).show(ui, |ui| {
                        let full = ui.available_width();
                        theme::constrain_width(ui, (full - 28.0).max(160.0));
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(format!("{} - {}", quote.quote_number, quote.title)).size(14.5).family(theme::bold()).color(pal.text));
                                ui.label(RichText::new(format!(
                                    "{} - {} - {}",
                                    if quote.client_name.is_empty() { self.t("Geen klant", "No client") } else { &quote.client_name },
                                    quote.status_label(self.lang),
                                    format::date(&quote.quote_date)
                                )).size(11.5).color(pal.muted));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if theme::secondary(ui, &pal, self.t("Bewerken", "Edit")).clicked() {
                                    edit_quote = Some(id);
                                }
                                if theme::secondary(ui, &pal, self.t("PDF", "PDF")).clicked() {
                                    quote_pdf = Some(id);
                                }
                            });
                        });
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(self.t("Status:", "Status:")).size(11.0).color(pal.muted));
                            for (status, label) in [
                                ("draft", self.t("Concept", "Draft")),
                                ("sent", self.t("Verzonden", "Sent")),
                                ("accepted", self.t("Akkoord", "Accepted")),
                                ("rejected", self.t("Afgewezen", "Rejected")),
                                ("expired", self.t("Verlopen", "Expired")),
                            ] {
                                if theme::chip(ui, &pal, label, quote.status == status).clicked() {
                                    quote_status = Some((id, status));
                                }
                            }
                        });
                        ui.add_space(8.0);
                        let item_rows: Vec<Vec<String>> = quote
                            .items
                            .iter()
                            .map(|item| {
                                vec![
                                    item.description.clone(),
                                    format::quantity_with_unit(item.quantity, &item.unit, self.lang),
                                    format::money(item.unit_price_cents),
                                    format::money(item.line_total_cents()),
                                ]
                            })
                            .collect();
                        widgets::table(
                            ui,
                            &pal,
                            &[
                                self.t("Omschrijving", "Description").to_string(),
                                self.t("Aantal", "Qty").to_string(),
                                self.t("Prijs", "Price").to_string(),
                                self.t("Totaal", "Total").to_string(),
                            ],
                            &[3.0, 0.7, 1.1, 1.2],
                            &item_rows,
                            "-",
                        );
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(format!("{}: {}", self.t("Excl. btw", "Excl. VAT"), format::money(excl))).size(11.5).color(pal.muted));
                            if quote.vat_rate_bp > 0 {
                                ui.label(RichText::new(format!("{} {:.2}%: {}", self.t("Btw", "VAT"), quote.vat_rate_bp as f64 / 100.0, format::money(vat))).size(11.5).color(pal.muted));
                            }
                            ui.label(RichText::new(format!("{}: {}", self.t("Incl. btw", "Incl. VAT"), format::money(incl))).size(12.0).family(theme::bold()).color(pal.text));
                        });
                        if !quote.notes.trim().is_empty() {
                            ui.add_space(4.0);
                            ui.label(RichText::new(&quote.notes).size(11.5).color(pal.muted));
                        }
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            if quote.order_id.is_none() && theme::primary(ui, &pal, self.t("Omzetten naar order", "Convert to order")).clicked() {
                                convert_quote = Some(id);
                            }
                            if quote.order_id.is_some() {
                                ui.label(RichText::new(format!("{} {}", self.t("Order", "Order"), quote.order_id.unwrap_or(0))).size(11.5).color(pal.success));
                            }
                            if theme::danger(ui, &pal, self.t("Verwijderen", "Delete")).clicked() {
                                delete_quote = Some(id);
                            }
                        });
                    });
                }
            }
            2 => {
                let headers = vec![
                    self.t("Order", "Order").to_string(),
                    self.t("Klant", "Client").to_string(),
                    self.t("Titel", "Title").to_string(),
                    self.t("Status", "Status").to_string(),
                    self.t("Deadline", "Deadline").to_string(),
                    self.t("Winst", "Profit").to_string(),
                    self.t("Factuur", "Invoice").to_string(),
                ];
                let rows: Vec<Vec<String>> = self
                    .orders
                    .iter()
                    .map(|o| {
                        vec![
                            o.order_number.clone(),
                            if o.client_name.is_empty() { "-".to_string() } else { o.client_name.clone() },
                            o.title.clone(),
                            o.status_label(self.lang).to_string(),
                            if o.deadline.is_empty() { "-".to_string() } else { format::date(&o.deadline) },
                            format::money(o.profit_cents()),
                            if o.invoice_number.is_empty() { "-".to_string() } else { o.invoice_number.clone() },
                        ]
                    })
                    .collect();
                if let Some(index) = widgets::table(ui, &pal, &headers, &[1.0, 1.3, 1.7, 1.0, 1.0, 1.0, 1.0], &rows, self.t("Nog geen orders.", "No orders yet.")) {
                    self.selected_order = self.orders.get(index).and_then(|o| o.id);
                }
                ui.add_space(14.0);
                let selected = self
                    .selected_order
                    .and_then(|id| self.orders.iter().find(|o| o.id == Some(id)))
                    .cloned();
                if let Some(order) = selected {
                    let Some(id) = order.id else { return };
                    let (excl, vat, incl) = order.vat_breakdown();
                    theme::plain_card(&pal).show(ui, |ui| {
                        let full = ui.available_width();
                        theme::constrain_width(ui, (full - 28.0).max(160.0));
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(format!("{} - {}", order.order_number, order.title)).size(14.5).family(theme::bold()).color(pal.text));
                                ui.label(RichText::new(format!(
                                    "{} - {} - {}",
                                    if order.client_name.is_empty() { self.t("Geen klant", "No client") } else { &order.client_name },
                                    order.status_label(self.lang),
                                    format::date(&order.order_date)
                                )).size(11.5).color(pal.muted));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if theme::secondary(ui, &pal, self.t("Bewerken", "Edit")).clicked() {
                                    edit_order = Some(id);
                                }
                            });
                        });
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(self.t("Status:", "Status:")).size(11.0).color(pal.muted));
                            for (status, label) in [
                                ("new", self.t("Nieuw", "New")),
                                ("in_progress", self.t("In uitvoering", "In progress")),
                                ("ready", self.t("Klaar", "Ready")),
                                ("delivered", self.t("Geleverd", "Delivered")),
                                ("cancelled", self.t("Geannuleerd", "Cancelled")),
                            ] {
                                if theme::chip(ui, &pal, label, order.status == status).clicked() {
                                    order_status = Some((id, status));
                                }
                            }
                        });
                        ui.add_space(8.0);
                        let item_rows: Vec<Vec<String>> = order
                            .items
                            .iter()
                            .map(|item| {
                                vec![
                                    item.description.clone(),
                                    format::quantity_with_unit(item.quantity, &item.unit, self.lang),
                                    format::money(item.unit_price_cents),
                                    format::money(item.cost_cents),
                                    format::money(item.line_total_cents()),
                                ]
                            })
                            .collect();
                        widgets::table(
                            ui,
                            &pal,
                            &[
                                self.t("Omschrijving", "Description").to_string(),
                                self.t("Aantal", "Qty").to_string(),
                                self.t("Prijs", "Price").to_string(),
                                self.t("Kost", "Cost").to_string(),
                                self.t("Totaal", "Total").to_string(),
                            ],
                            &[2.6, 0.7, 1.0, 1.0, 1.1],
                            &item_rows,
                            "-",
                        );
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(format!("{}: {}", self.t("Omzet excl. btw", "Revenue excl. VAT"), format::money(excl))).size(11.5).color(pal.muted));
                            ui.label(RichText::new(format!("{}: {}", self.t("Kosten", "Costs"), format::money(order.cost_cents))).size(11.5).color(pal.muted));
                            ui.label(RichText::new(format!("{}: {}", self.t("Winst", "Profit"), format::money(order.profit_cents()))).size(12.0).family(theme::bold()).color(if order.profit_cents() >= 0 { pal.success } else { pal.danger }));
                            if order.vat_rate_bp > 0 {
                                ui.label(RichText::new(format!("{} {:.2}%: {} - {}: {}", self.t("Btw", "VAT"), order.vat_rate_bp as f64 / 100.0, format::money(vat), self.t("Incl.", "Incl."), format::money(incl))).size(11.5).color(pal.muted));
                            }
                            if !order.deadline.trim().is_empty() {
                                ui.label(RichText::new(format!("{}: {}", self.t("Deadline", "Deadline"), format::date(&order.deadline))).size(11.5).color(pal.muted));
                            }
                        });
                        if !order.notes.trim().is_empty() {
                            ui.add_space(4.0);
                            ui.label(RichText::new(&order.notes).size(11.5).color(pal.muted));
                        }
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            if let Some(invoice_id) = order.invoice_id {
                                if theme::primary(ui, &pal, self.t("Afrekening openen", "Open statement")).clicked() {
                                    open_invoice = Some(invoice_id);
                                }
                            } else if theme::primary(ui, &pal, self.t("Omzetten naar afrekening", "Convert to statement")).clicked() {
                                convert_order = Some(id);
                            }
                            if theme::danger(ui, &pal, self.t("Verwijderen", "Delete")).clicked() {
                                delete_order = Some(id);
                            }
                        });
                    });
                }
            }
            _ => {
                let (add, delete) = self.print_farm_tab(ui, &pal);
                if add {
                    add_printer = true;
                }
                if let Some(id) = delete {
                    delete_printer = Some(id);
                }
            }
        }

        if reload_clients {
            // already refreshed above
        }
        if new_client {
            self.open_client_editor(None);
        }
        if let Some(id) = edit_client {
            self.open_client_editor(Some(id));
        }
        if let Some(id) = delete_client {
            self.confirm = Some(ConfirmAction::DeleteClient(id));
        }
        if add_printer {
            self.open_printer_editor(None);
        }
        if let Some(id) = delete_printer {
            self.confirm = Some(ConfirmAction::DeletePrinter(id));
        }
        if new_quote {
            self.open_quote_editor(None);
        }
        if let Some(id) = edit_quote {
            self.open_quote_editor(Some(id));
        }
        if let Some(id) = quote_pdf {
            match self.db.get_quote(id) {
                Some(mut quote) => {
                    let export = std::path::PathBuf::from(&self.settings.export_folder);
                    let client = quote.client_id.and_then(|cid| self.db.get_client(cid));
                    match crate::reports_pdf::generate_quote_pdf(&quote, client.as_ref(), &export, self.settings.pdf_lang(), &self.settings.pdf_profile(), self.settings.currency()) {
                        Ok(path) => {
                            quote.pdf_path = path.display().to_string();
                            let _ = self.db.save_quote(&quote);
                            self.toast(format!("{} {}", self.t("PDF gemaakt:", "PDF created:"), path.display()), ToastKind::Success);
                            self.reload();
                        }
                        Err(error) => self.toast(error, ToastKind::Error),
                    }
                }
                None => {}
            }
        }
        if let Some((id, status)) = quote_status {
            match self.db.set_quote_status(id, status) {
                Ok(()) => self.reload(),
                Err(error) => self.toast(crate::i18n::error_text(&error, self.lang), ToastKind::Error),
            }
        }
        if let Some(id) = convert_quote {
            self.convert_quote(id);
        }
        if let Some(id) = delete_quote {
            self.confirm = Some(ConfirmAction::DeleteQuote(id));
        }
        if new_order {
            self.open_order_editor(None);
        }
        if let Some(id) = edit_order {
            self.open_order_editor(Some(id));
        }
        if let Some((id, status)) = order_status {
            match self.db.set_order_status(id, status) {
                Ok(()) => self.reload(),
                Err(error) => self.toast(crate::i18n::error_text(&error, self.lang), ToastKind::Error),
            }
        }
        if let Some(id) = convert_order {
            self.convert_order_to_invoice(id);
        }
        if let Some(id) = delete_order {
            self.confirm = Some(ConfirmAction::DeleteOrder(id));
        }
        if let Some(id) = open_invoice {
            self.invoice_open = self.db.get_invoice(id);
            self.page = crate::app::Page::Invoices;
        }
    }

    fn print_farm_tab(&mut self, ui: &mut egui::Ui, pal: &theme::Palette) -> (bool, Option<i64>) {
        let mut add_printer = false;
        let mut delete_printer: Option<i64> = None;
        let usage = self.db.printer_usage();
        let printers = self.printers.clone();
        let active = printers.iter().filter(|p| p.active).count();
        let total_prints: i64 = usage.iter().map(|u| u.print_count).sum();
        let total_time: i64 = usage.iter().map(|u| u.time_seconds).sum();
        let total_kwh: f64 = usage.iter().map(|u| u.energy_kwh).sum();
        let total_energy: i64 = usage.iter().map(|u| u.energy_cents).sum();
        let total_cost: i64 = usage.iter().map(|u| u.total_cents).sum();

        widgets::metrics(
            ui,
            pal,
            &[
                (self.t("Actieve printers", "Active printers"), format!("{} / {}", active, printers.len()), Some(pal.success)),
                (self.t("Totaal prints", "Total prints"), total_prints.to_string(), None),
                (self.t("Totale printtijd", "Total print time"), format::duration_for(total_time, self.lang).to_string(), None),
                (self.t("Gecombineerd verbruik", "Combined usage"), format!("{} kWh", format::number(total_kwh, 2)), Some(pal.warning)),
                (self.t("Elektriciteitskosten", "Electricity costs"), format::money(total_energy), None),
                (self.t("Totale printkosten", "Total print costs"), format::money(total_cost), Some(pal.accent)),
            ],
        );
        ui.add_space(12.0);
        theme::banner(pal, pal.info).show(ui, |ui| {
            let full = ui.available_width();
            theme::constrain_width(ui, (full - 26.0).max(160.0));
            ui.label(
                RichText::new(self.t(
                    "Verbruik en kosten zijn berekend uit de opgeslagen prints en hun eigen tarief- en vermogensgegevens. Het zijn schattingen, geen metingen.",
                    "Usage and costs are calculated from stored prints and their own tariff and power snapshots. They are estimates, not measurements.",
                ))
                .size(11.5)
                .color(pal.info),
            );
        });
        ui.add_space(12.0);
        theme::card(pal).show(ui, |ui| {
            let full = ui.available_width();
            theme::constrain_width(ui, theme::card_content_width(full));
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(self.t("Printers", "Printers")).size(14.0).family(theme::bold()).color(pal.text));
                    ui.label(
                        RichText::new(self.t(
                            "Voeg een printer toe of verwijder een printer. De uitgebreide instellingen staan bij Instellingen > Printer.",
                            "Add or remove a printer. Detailed settings are under Settings > Printer.",
                        ))
                        .size(11.5)
                        .color(pal.muted),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::primary(ui, pal, self.t("Printer toevoegen", "Add printer")).clicked() {
                        add_printer = true;
                    }
                });
            });
            if !printers.is_empty() {
                ui.add_space(8.0);
                for printer in &printers {
                    let Some(id) = printer.id else { continue };
                    let profile_name = printer
                        .electricity_profile_id
                        .and_then(|pid| self.energy_profiles.iter().find(|p| p.id == Some(pid)).map(|p| p.name.clone()))
                        .unwrap_or_else(|| self.t("Standaardprofiel", "Default profile").to_string());
                    let model = format!("{} {}", printer.brand, printer.model).trim().to_string();
                    let title = if model.is_empty() || printer.name.to_lowercase().contains(&model.to_lowercase()) {
                        printer.name.clone()
                    } else {
                        format!("{}  \u{00b7}  {}", printer.name, model)
                    };
                    egui::Frame::none()
                        .fill(pal.surface_alt)
                        .rounding(8.0)
                        .stroke(egui::Stroke::new(1.0, theme::alpha(pal.border, 160)))
                        .inner_margin(egui::Margin::symmetric(10.0, 8.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(title).size(12.0).family(theme::bold()).color(pal.text));
                                    ui.label(
                                        RichText::new(format!(
                                            "{}  \u{00b7}  {} W  \u{00b7}  {}: {}",
                                            if printer.active { self.t("Actief", "Active") } else { self.t("Gearchiveerd", "Archived") },
                                            printer.max_power_watts.max(0),
                                            self.t("Energieprofiel", "Electricity profile"),
                                            profile_name
                                        ))
                                        .size(10.5)
                                        .color(pal.muted),
                                    );
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if theme::danger_small(ui, pal, self.t("Verwijderen", "Delete")).clicked() {
                                        delete_printer = Some(id);
                                    }
                                });
                            });
                        });
                    ui.add_space(4.0);
                }
            }
        });
        ui.add_space(12.0);

        if printers.is_empty() {
            theme::card(pal).show(ui, |ui| {
                let full = ui.available_width();
                theme::constrain_width(ui, theme::card_content_width(full));
                ui.label(RichText::new(self.t("Nog geen printers", "No printers yet")).size(14.0).family(theme::bold()).color(pal.text));
                ui.label(RichText::new(self.t("Voeg een printer toe om de printfarm te zien.", "Add a printer to see the print farm.")).size(11.8).color(pal.muted));
                ui.add_space(8.0);
                if theme::primary(ui, pal, self.t("Printer toevoegen", "Add printer")).clicked() {
                    add_printer = true;
                }
            });
            return (add_printer, delete_printer);
        }

        let headers = vec![
            self.t("Printer", "Printer").to_string(),
            self.t("Merk / model", "Brand / model").to_string(),
            self.t("Status", "Status").to_string(),
            self.t("Max. vermogen", "Max. power").to_string(),
            self.t("Prints", "Prints").to_string(),
            self.t("Tijd", "Time").to_string(),
            self.t("kWh", "kWh").to_string(),
            self.t("Elektriciteit", "Electricity").to_string(),
            self.t("Totaal", "Total").to_string(),
        ];
        let rows: Vec<Vec<String>> = printers
            .iter()
            .map(|p| {
                let stat = printer_stat(&usage, p);
                vec![
                    p.name.clone(),
                    format!("{} {}", p.brand, p.model).trim().to_string(),
                    if p.active { self.t("Actief", "Active").to_string() } else { self.t("Gearchiveerd", "Archived").to_string() },
                    format!("{} W", p.max_power_watts.max(0)),
                    stat.map(|s| s.print_count).unwrap_or(0).to_string(),
                    stat.map(|s| format::duration_for(s.time_seconds, self.lang).to_string()).unwrap_or_else(|| "-".to_string()),
                    stat.map(|s| format::number(s.energy_kwh, 2)).unwrap_or_else(|| "0.00".to_string()),
                    stat.map(|s| format::money(s.energy_cents)).unwrap_or_else(|| format::money(0)),
                    stat.map(|s| format::money(s.total_cents)).unwrap_or_else(|| format::money(0)),
                ]
            })
            .collect();
        widgets::table(ui, pal, &headers, &[1.3, 1.3, 0.8, 0.8, 0.6, 0.9, 0.6, 1.0, 1.0], &rows, "-");
        ui.add_space(14.0);

        self.section_heading(ui, pal, self.t("Printergeschiedenis", "Printer history"));
        for printer in &printers {
            let Some(id) = printer.id else { continue };
            let prints = self.db.printer_prints(id, 25);
            let model = format!("{} {}", printer.brand, printer.model).trim().to_string();
            let header = if model.is_empty() || printer.name.to_lowercase().contains(&model.to_lowercase()) {
                format!("{} - {} {}", printer.name, prints.len(), self.t("recente prints", "recent prints"))
            } else {
                format!(
                    "{}  ({}) - {} {}",
                    printer.name,
                    model,
                    prints.len(),
                    self.t("recente prints", "recent prints")
                )
            };
            egui::CollapsingHeader::new(RichText::new(header).size(12.0).color(pal.text))
                .id_salt(("printer_history", id))
                .show(ui, |ui| {
                    let rows: Vec<Vec<String>> = prints
                        .iter()
                        .map(|job| {
                            vec![
                                job.name.clone(),
                                format::date(&job.imported_at.get(0..10).unwrap_or("").to_string()),
                                format!("{} g", format::number(job.total_grams, 1)),
                                format::duration_for(job.print_time_seconds, self.lang).to_string(),
                                format::money(job.total_cost_cents),
                            ]
                        })
                        .collect();
                    widgets::table(
                        ui,
                        pal,
                        &[
                            self.t("Print", "Print").to_string(),
                            self.t("Datum", "Date").to_string(),
                            self.t("Materiaal", "Material").to_string(),
                            self.t("Tijd", "Time").to_string(),
                            self.t("Kosten", "Costs").to_string(),
                        ],
                        &[2.2, 1.0, 0.9, 0.9, 1.0],
                        &rows,
                        self.t("Geen prints voor deze printer.", "No prints for this printer."),
                    );
                });
        }
        (add_printer, delete_printer)
    }

    fn section_heading(&self, ui: &mut egui::Ui, pal: &theme::Palette, text: &str) {
        ui.label(RichText::new(text).size(13.5).family(theme::bold()).color(pal.text));
        ui.add_space(6.0);
    }
}

fn printer_stat<'a>(usage: &'a [PrinterUsage], printer: &Printer) -> Option<&'a PrinterUsage> {
    usage.iter().find(|u| u.printer_name == printer.name)
}

pub fn quote_status_label(status: &str, lang: Lang) -> &'static str {
    match status {
        "sent" => lang.pick("Verzonden", "Sent"),
        "accepted" => lang.pick("Akkoord", "Accepted"),
        "rejected" => lang.pick("Afgewezen", "Rejected"),
        "expired" => lang.pick("Verlopen", "Expired"),
        _ => lang.pick("Concept", "Draft"),
    }
}

pub fn order_status_label(status: &str, lang: Lang) -> &'static str {
    match status {
        "in_progress" => lang.pick("In uitvoering", "In progress"),
        "ready" => lang.pick("Klaar", "Ready"),
        "delivered" => lang.pick("Geleverd", "Delivered"),
        "invoiced" => lang.pick("Gefactureerd", "Invoiced"),
        "cancelled" => lang.pick("Geannuleerd", "Cancelled"),
        _ => lang.pick("Nieuw", "New"),
    }
}
