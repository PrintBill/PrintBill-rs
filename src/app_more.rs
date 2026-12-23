//! App state helpers for the new managers: filament purchases, energy profiles,
//! printers, custom costs, clients, quotes, orders and payment updates.

use std::path::PathBuf;

use crate::app::{App, Page, ToastKind};
use crate::calc;
use crate::format;
use crate::i18n::Lang;
use crate::models::*;
use crate::settings::AppSettings;

impl App {
    pub fn reload_extended(&mut self) {
        self.purchases = self.db.list_filament_purchases(None);
        self.energy_profiles = self.db.list_electricity_profiles();
        self.printers = self.db.list_printers(true);
        self.custom_costs = self.db.list_custom_costs();
        self.clients = self.db.list_clients(true, &self.client_search);
        self.quotes = self.db.list_quotes();
        self.orders = self.db.list_orders();
    }

    /// Cost flags come from the settings. Rates, power and machine rate come
    /// from the print's own snapshot, so a print keeps its calculated costs
    /// when a tariff changes later.
    pub fn cost_settings_for_job(&self, job: &PrintJob) -> calc::CostSettings {
        let mut settings = self.settings.cost_settings();
        if job.electricity_price_cents_per_kwh > 0 {
            settings.electricity_price_cents_per_kwh = job.electricity_price_cents_per_kwh;
        }
        if job.printer_power_watts > 0 {
            settings.printer_power_watts = job.printer_power_watts;
        }
        if job.machine_rate_cents_per_hour > 0 {
            settings.machine_rate_cents_per_hour = job.machine_rate_cents_per_hour;
        }
        settings
    }

    /// Apply the selected printer and its electricity profile to a print draft.
    pub fn apply_printer_to_job(&self, job: &mut PrintJob, printer_id: Option<i64>) {
        job.printer_id = printer_id;
        let Some(printer) = printer_id.and_then(|id| self.db.get_printer(id)) else {
            return;
        };
        job.printer_model = if printer.model.trim().is_empty() {
            printer.name.clone()
        } else {
            printer.model.clone()
        };
        job.electricity_profile_id = printer.electricity_profile_id;
        if printer.max_power_watts > 0 {
            job.printer_power_watts = printer.max_power_watts;
        }
        if printer.machine_rate_cents_per_hour > 0 {
            job.machine_rate_cents_per_hour = printer.machine_rate_cents_per_hour;
        }
        if let Some(profile) = printer
            .electricity_profile_id
            .and_then(|id| self.db.get_electricity_profile(id))
        {
            job.electricity_price_cents_per_kwh = profile.price_cents_per_kwh;
        }
    }

    // -- editors ------------------------------------------------------
    pub fn open_purchase_editor(&mut self, profile_id: Option<i64>) {
        let profile = profile_id.and_then(|id| self.db.get_filament(id));
        let purchase = FilamentPurchase {
            profile_id,
            purchase_date: format::today_iso(),
            brand: profile.as_ref().map(|p| p.brand.clone()).unwrap_or_default(),
            name: profile.as_ref().map(|p| p.name.clone()).unwrap_or_default(),
            material: profile.as_ref().map(|p| p.material.clone()).unwrap_or_default(),
            color_hex: profile.as_ref().map(|p| p.color_hex.clone()).unwrap_or_else(|| "#3B82F6".to_string()),
            price_cents: profile.as_ref().map(|p| p.purchase_price_cents).unwrap_or(0),
            quantity_g: profile.as_ref().map(|p| p.roll_weight_g).unwrap_or(1000.0),
            rolls: 1,
            ..Default::default()
        };
        self.purchase_editor = Some(purchase);
        self.editor_error = None;
    }

    pub fn save_purchase_editor(&mut self) {
        let Some(purchase) = self.purchase_editor.clone() else { return };
        if purchase.profile_id.is_none() {
            self.editor_error = Some(self.t("Kies een filamentrol.", "Choose a filament roll.").to_string());
            return;
        }
        match self.db.add_filament_purchase(&purchase) {
            Ok(_) => {
                self.purchase_editor = None;
                self.editor_error = None;
                self.toast(self.lang.tr("Purchase saved"), ToastKind::Success);
                self.reload();
            }
            Err(error) => self.editor_error = Some(crate::i18n::error_text(&error, self.lang)),
        }
    }

    pub fn open_energy_editor(&mut self, id: Option<i64>) {
        let profile = id
            .and_then(|id| self.db.get_electricity_profile(id))
            .unwrap_or_else(|| ElectricityProfile {
                price_cents_per_kwh: self.settings.electricity_price_cents_per_kwh,
                ..Default::default()
            });
        self.energy_editor = Some(profile);
        self.editor_error = None;
    }

    pub fn save_energy_editor(&mut self) {
        let Some(profile) = self.energy_editor.clone() else { return };
        if profile.name.trim().is_empty() {
            self.editor_error = Some(self.t("Geef het profiel een naam.", "Give the profile a name.").to_string());
            return;
        }
        match self.db.save_electricity_profile(&profile) {
            Ok(_) => {
                self.energy_editor = None;
                self.editor_error = None;
                self.toast(self.lang.tr("Electricity profile saved"), ToastKind::Success);
                self.reload();
            }
            Err(error) => self.editor_error = Some(crate::i18n::error_text(&error, self.lang)),
        }
    }

    pub fn open_printer_editor(&mut self, id: Option<i64>) {
        let default_profile = self.db.default_electricity_profile().and_then(|p| p.id);
        let printer = id
            .and_then(|id| self.db.get_printer(id))
            .unwrap_or_else(|| Printer {
                max_power_watts: self.settings.printer_power_watts,
                electricity_profile_id: default_profile,
                machine_rate_cents_per_hour: self.settings.machine_rate_cents_per_hour,
                active: true,
                ..Default::default()
            });
        self.printer_editor = Some(printer);
        self.editor_error = None;
    }

    pub fn save_printer_editor(&mut self) {
        let Some(printer) = self.printer_editor.clone() else { return };
        if printer.name.trim().is_empty() {
            self.editor_error = Some(self.t("Geef de printer een naam.", "Give the printer a name.").to_string());
            return;
        }
        match self.db.save_printer(&printer) {
            Ok(_) => {
                self.printer_editor = None;
                self.editor_error = None;
                self.toast(self.lang.tr("Printer saved"), ToastKind::Success);
                self.reload();
            }
            Err(error) => self.editor_error = Some(crate::i18n::error_text(&error, self.lang)),
        }
    }

    pub fn open_cost_editor(&mut self, id: Option<i64>) {
        let cost = id
            .and_then(|id| self.db.get_custom_cost(id))
            .unwrap_or_else(|| CustomCost {
                cost_date: format::today_iso(),
                ..Default::default()
            });
        self.cost_editor = Some(cost);
        self.editor_error = None;
    }

    pub fn save_cost_editor(&mut self) {
        let Some(cost) = self.cost_editor.clone() else { return };
        if cost.name.trim().is_empty() {
            self.editor_error = Some(self.t("Geef de kostenpost een naam.", "Give the cost item a name.").to_string());
            return;
        }
        let old_print = cost.id.and_then(|id| self.db.get_custom_cost(id)).and_then(|c| c.print_id);
        match self.db.save_custom_cost(&cost) {
            Ok(_) => {
                if old_print != cost.print_id {
                    let _ = self.db.refresh_print_custom_cost(old_print);
                }
                self.cost_editor = None;
                self.editor_error = None;
                self.toast(self.lang.tr("Cost item saved"), ToastKind::Success);
                self.reload();
            }
            Err(error) => self.editor_error = Some(crate::i18n::error_text(&error, self.lang)),
        }
    }

    pub fn open_client_editor(&mut self, id: Option<i64>) {
        let client = id.and_then(|id| self.db.get_client(id)).unwrap_or_default();
        self.client_editor = Some(client);
        self.client_return = None;
        self.editor_error = None;
    }

    pub fn save_client_editor(&mut self) {
        let Some(client) = self.client_editor.clone() else { return };
        if client.name.trim().is_empty() {
            self.editor_error = Some(self.t("Geef de klant een naam.", "Give the client a name.").to_string());
            return;
        }
        let archived = client.archived;
        match self.db.save_client(&client) {
            Ok(id) => {
                self.client_editor = None;
                self.editor_error = None;
                self.selected_client = Some(id);
                // Adding a client from a quote or order selects it immediately.
                if !archived {
                    match self.client_return.take() {
                        Some(crate::app::ClientReturn::Quote) => {
                            if let Some(quote) = self.quote_editor.as_mut() {
                                quote.client_id = Some(id);
                            }
                        }
                        Some(crate::app::ClientReturn::Order) => {
                            if let Some(order) = self.order_editor.as_mut() {
                                order.client_id = Some(id);
                            }
                        }
                        None => {}
                    }
                } else {
                    self.client_return = None;
                }
                self.toast(self.lang.tr("Client saved"), ToastKind::Success);
                self.reload();
            }
            Err(error) => self.editor_error = Some(crate::i18n::error_text(&error, self.lang)),
        }
    }

    pub fn open_quote_editor(&mut self, id: Option<i64>) {
        let quote = id.and_then(|id| self.db.get_quote(id)).unwrap_or_else(|| Quote {
            status: "draft".to_string(),
            quote_date: format::today_iso(),
            valid_until: chrono::Local::now().date_naive().checked_add_days(chrono::Days::new(30)).map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default(),
            vat_rate_bp: self.settings.vat_rate_bp,
            vat_inclusive: self.settings.vat_inclusive_default,
            ..Default::default()
        });
        self.quote_editor = Some(quote);
        self.editor_error = None;
    }

    pub fn save_quote_editor(&mut self) {
        let Some(mut quote) = self.quote_editor.clone() else { return };
        if quote.title.trim().is_empty() {
            self.editor_error = Some(self.t("Geef de offerte een titel.", "Give the quote a title.").to_string());
            return;
        }
        if quote.items.is_empty() {
            self.editor_error = Some(self.t("Voeg minstens een regel toe.", "Add at least one line.").to_string());
            return;
        }
        match self.db.save_quote(&quote) {
            Ok(id) => {
                quote.id = Some(id);
                if let Some(saved) = self.db.get_quote(id) {
                    quote = saved;
                }
                if let Some(path) = self.generate_quote_pdf(&quote) {
                    quote.pdf_path = path.display().to_string();
                    let _ = self.db.save_quote(&quote);
                }
                self.quote_editor = None;
                self.editor_error = None;
                self.selected_quote = Some(id);
                self.toast(self.lang.tr("Quote saved"), ToastKind::Success);
                self.reload();
            }
            Err(error) => self.editor_error = Some(crate::i18n::error_text(&error, self.lang)),
        }
    }

    pub fn generate_quote_pdf(&self, quote: &Quote) -> Option<PathBuf> {
        let client = quote.client_id.and_then(|id| self.db.get_client(id));
        let export = PathBuf::from(&self.settings.export_folder);
        match crate::reports_pdf::generate_quote_pdf(quote, client.as_ref(), &export, self.settings.pdf_lang(), &self.settings.pdf_profile(), self.settings.currency()) {
            Ok(path) => Some(path),
            Err(error) => {
                let _ = error;
                None
            }
        }
    }

    pub fn convert_quote(&mut self, quote_id: i64) {
        match self.db.convert_quote_to_order(quote_id) {
            Ok(order_id) => {
                self.selected_order = Some(order_id);
                self.business_tab = 2;
                self.toast(self.lang.tr("Quote converted to an order"), ToastKind::Success);
                self.reload();
            }
            Err(error) => self.toast(crate::i18n::error_text(&error, self.lang), ToastKind::Error),
        }
    }

    pub fn open_order_editor(&mut self, id: Option<i64>) {
        let order = id.and_then(|id| self.db.get_order(id)).unwrap_or_else(|| Order {
            status: "new".to_string(),
            order_date: format::today_iso(),
            deadline: chrono::Local::now().date_naive().checked_add_days(chrono::Days::new(14)).map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default(),
            vat_rate_bp: self.settings.vat_rate_bp,
            vat_inclusive: self.settings.vat_inclusive_default,
            ..Default::default()
        });
        self.order_editor = Some(order);
        self.editor_error = None;
    }

    pub fn save_order_editor(&mut self) {
        let Some(order) = self.order_editor.clone() else { return };
        if order.title.trim().is_empty() {
            self.editor_error = Some(self.t("Geef de order een titel.", "Give the order a title.").to_string());
            return;
        }
        match self.db.save_order(&order) {
            Ok(id) => {
                self.order_editor = None;
                self.editor_error = None;
                self.selected_order = Some(id);
                self.toast(self.lang.tr("Order saved"), ToastKind::Success);
                self.reload();
            }
            Err(error) => self.editor_error = Some(crate::i18n::error_text(&error, self.lang)),
        }
    }

    pub fn save_invoice_payment(&mut self, invoice: &Invoice) {
        let Some(id) = invoice.id else { return };
        let mut updated = invoice.clone();
        let total = updated.grand_total_cents();
        if updated.payment_status == "cancelled" {
            updated.amount_paid_cents = 0;
            updated.paid_date.clear();
        } else if updated.payment_status == "paid" || (updated.amount_paid_cents >= total && total > 0) {
            updated.payment_status = "paid".to_string();
            if updated.paid_date.trim().is_empty() {
                updated.paid_date = format::today_iso();
            }
            updated.amount_paid_cents = total;
        } else if updated.payment_status == "partial" || updated.amount_paid_cents > 0 {
            updated.payment_status = "partial".to_string();
            updated.amount_paid_cents = updated.amount_paid_cents.clamp(0, total.max(0));
            updated.paid_date.clear();
        } else {
            updated.payment_status = "open".to_string();
            updated.amount_paid_cents = 0;
            updated.paid_date.clear();
        }
        let items = self.db.invoice_items(id);
        let pdf_path = if updated.pdf_path.is_empty() {
            PathBuf::new()
        } else {
            PathBuf::from(&updated.pdf_path)
        };
        // Payment changes do not need a new PDF, but the invoice row must be updated.
        match self.db.update_invoice_payment(&updated, &items, &pdf_path.display().to_string()) {
            Ok(()) => {
                self.invoice_open = self.db.get_invoice(id);
                self.payment_editor = None;
                self.editor_error = None;
                self.toast(self.lang.tr("Payment status saved"), ToastKind::Success);
                self.reload();
            }
            Err(error) => self.toast(crate::i18n::error_text(&error, self.lang), ToastKind::Error),
        }
    }

    /// Turn an order into a statement/invoice. Linked prints are settled through
    /// the existing invoice mechanism; manual order lines become invoice items.
    pub fn convert_order_to_invoice(&mut self, order_id: i64) {
        let Some(order) = self.db.get_order(order_id) else { return };
        if let Some(invoice_id) = order.invoice_id {
            self.invoice_open = self.db.get_invoice(invoice_id);
            self.page = Page::Invoices;
            return;
        }
        let Some(client) = order.client_id.and_then(|id| self.db.get_client(id)) else {
            self.toast(
                self.t("Koppel eerst een klant aan de order.", "Link a client to the order first."),
                ToastKind::Warning,
            );
            return;
        };
        let number = match self.db.allocate_document_number(&self.settings.document_prefix) {
            Ok(number) => number,
            Err(error) => {
                self.toast(crate::i18n::error_text(&error, self.lang), ToastKind::Error);
                return;
            }
        };
        let mut print_ids: Vec<i64> = Vec::new();
        let mut items: Vec<InvoiceItem> = Vec::new();
        for (index, entry) in order.items.iter().enumerate() {
            let qty = entry.quantity.max(1);
            let line_total = entry.unit_price_cents * qty;
            if let Some(print_id) = entry.print_id {
                if let Some(job) = self.db.get_print(print_id) {
                    if job.invoice_id.is_none() {
                        let mut item = calc::invoice_item_from_print(&job, index as i64 + 1, false, false, false);
                        item.quantity = qty;
                        item.print_name = if entry.description.trim().is_empty() { job.name.clone() } else { entry.description.clone() };
                        item.material_cost_cents = job.material_cost_cents * qty;
                        item.energy_cost_cents = job.energy_cost_cents * qty;
                        item.machine_cost_cents = job.machine_cost_cents * qty;
                        item.extra_cost_cents = job.extra_cost_cents * qty;
                        item.total_cents = line_total;
                        items.push(item);
                        print_ids.push(print_id);
                        continue;
                    }
                }
            }
            items.push(InvoiceItem {
                position: index as i64 + 1,
                quantity: qty,
                print_name: entry.description.clone(),
                total_cents: line_total,
                extra_cost_cents: line_total,
                material_cost_cents: entry.cost_cents * qty,
                ..Default::default()
            });
        }
        if items.is_empty() {
            self.toast(self.t("De order heeft geen regels.", "The order has no lines."), ToastKind::Warning);
            return;
        }
        let base_total: i64 = order.total_cents;
        let mut contact_first = String::new();
        let mut contact_last = String::new();
        if !client.contact_person.trim().is_empty() {
            match client.contact_person.trim().split_once(' ') {
                Some((first, rest)) => {
                    contact_first = first.to_string();
                    contact_last = rest.to_string();
                }
                None => contact_first = client.contact_person.trim().to_string(),
            }
        }
        let invoice = Invoice {
            document_number: number,
            invoice_type: if items.len() == 1 { "single".to_string() } else { "combined".to_string() },
            pdf_layout: "multi_page".to_string(),
            created_at: format::now_iso(),
            user_name: client.name.clone(),
            customer_type: "company".to_string(),
            customer_company_name: client.name.clone(),
            customer_first_name: contact_first,
            customer_last_name: contact_last,
            customer_address: client.address.clone(),
            customer_postal_code: client.postal_code.clone(),
            customer_city: client.city.clone(),
            customer_country: client.country.clone(),
            project_name: order.title.clone(),
            print_count: items.iter().map(|i| i.quantity).sum(),
            total_grams: items.iter().map(|i| i.total_grams).sum(),
            total_time_seconds: items.iter().map(|i| i.print_time_seconds).sum(),
            material_cost_cents: base_total,
            energy_cost_cents: 0,
            machine_cost_cents: 0,
            extra_cost_cents: 0,
            total_cents: base_total,
            include_electricity: false,
            include_machine: false,
            include_extra: false,
            notes: order.notes.clone(),
            status: "definitief".to_string(),
            payment_status: "open".to_string(),
            amount_paid_cents: 0,
            due_date: chrono::Local::now().date_naive().checked_add_days(chrono::Days::new(14)).map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default(),
            paid_date: String::new(),
            vat_rate_bp: order.vat_rate_bp,
            vat_inclusive: order.vat_inclusive,
            language: self.settings.pdf_language.clone(),
            currency_code: self.settings.currency_code.clone(),
            client_id: order.client_id,
            order_id: Some(order_id),
            quote_id: order.quote_id,
            ..Default::default()
        };
        let export_dir = PathBuf::from(&self.settings.export_folder);
        let lang = Lang::from_code(&invoice.language);
        match crate::pdf::generate(&invoice, &items, &export_dir, lang, &self.settings.pdf_profile()) {
            Ok(path) => {
                let mut invoice = invoice;
                invoice.pdf_path = path.display().to_string();
                match self.db.create_invoice(&invoice, &items, &print_ids) {
                    Ok(invoice_id) => {
                        let _ = self.db.link_order_invoice(order_id, invoice_id);
                        self.invoice_open = self.db.get_invoice(invoice_id);
                        self.toast(
                            format!("{} {}", self.t("Afrekening gemaakt:", "Invoice created:"), invoice.document_number),
                            ToastKind::Success,
                        );
                        self.page = Page::Invoices;
                        self.reload();
                    }
                    Err(error) => self.toast(crate::i18n::error_text(&error, self.lang), ToastKind::Error),
                }
            }
            Err(error) => self.toast(crate::i18n::error_text(&error, self.lang), ToastKind::Error),
        }
    }

    pub fn report_from_date(&self, year: i32) -> String {
        format!("{year:04}-01-01")
    }

    pub fn report_to_date(&self, year: i32) -> String {
        format!("{year:04}-12-31")
    }
}

pub fn settings_currency(settings: &AppSettings) -> format::Currency {
    settings.currency()
}
