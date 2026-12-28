//! Statements: a compact document list and a full statement view designed like
//! a printed record, with clear totals and all existing PDF actions.

use eframe::egui;
use egui::{Color32, RichText, Vec2};

use crate::app::{open_file, page_header, App, ConfirmAction, ToastKind};
use crate::format;
use crate::models::Invoice;
use crate::pages::widgets;
use crate::theme;

impl App {
    pub fn page_invoices(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal.clone();
        let mut start_wizard = false;
        page_header(
            ui,
            &pal,
            self.t("Afrekeningen", "Statements"),
            self.t(
                "Elke afrekening bewaart de kosten van het moment van afrekenen",
                "Every statement keeps the costs of the moment of settlement",
            ),
            |ui| {
                if theme::primary(ui, &pal, self.t("Nieuwe afrekening", "New statement")).clicked() {
                    start_wizard = true;
                }
            },
        );

        ui.horizontal_wrapped(|ui| {
            let hint = self.t("Zoek op nummer, naam of bedrijf", "Search by number, name or company");
            if theme::search_field(ui, &pal, &mut self.invoice_search, hint, 300.0) {
                self.invoices = self.db.list_invoices(&self.invoice_search);
            }
            let noun = if self.invoices.len() == 1 {
                self.t("document", "document")
            } else {
                self.t("documenten", "documents")
            };
            ui.label(RichText::new(format!("{} {}", self.invoices.len(), noun)).size(12.5).color(pal.muted));
        });
        ui.add_space(8.0);

        if self.invoices.is_empty() {
            let (title, body) = if self.invoice_search.trim().is_empty() {
                (
                    self.t("Nog geen afrekeningen", "No statements yet"),
                    self.t("Selecteer prints en maak je eerste afrekening.", "Select prints and make your first statement."),
                )
            } else {
                (self.t("Niets gevonden", "Nothing found"), self.t("Geen afrekening past bij deze zoekterm.", "No statement matches this search."))
            };
            crate::pages::dashboard::empty_state(ui, &pal, title, body, self.t("Nieuwe afrekening", "New statement"), &mut start_wizard);
            if start_wizard {
                self.start_wizard();
            }
            return;
        }

        // Without an open statement the list uses the full width.
        if self.invoice_open.is_none() {
            let (mut paid, mut open, mut overdue) = (0, 0, 0);
            for invoice in self.invoices.iter().filter(|i| i.payment_status != "cancelled") {
                let outstanding = invoice.outstanding_cents();
                paid += invoice.grand_total_cents() - outstanding;
                *(if invoice.is_overdue() { &mut overdue } else { &mut open }) += outstanding;
            }
            ui.add_space(6.0);
            crate::pages::charts::split_bar(
                ui,
                &pal,
                &[
                    (self.t("Ontvangen", "Received"), pal.success, paid),
                    (self.t("Openstaand", "Outstanding"), pal.warning, open),
                    (self.t("Te laat", "Overdue"), pal.danger, overdue),
                ],
            );
            ui.add_space(12.0);
            self.invoice_list(ui, &pal, true);
            if start_wizard {
                self.start_wizard();
            }
            return;
        }

        let full = ui.available_width();
        let stacked = full < 860.0;
        let gap = if stacked { 14.0 } else { 40.0 };
        let left_width = if stacked { full } else { 300.0 };
        let detail_width = if stacked { full } else { full - left_width - gap };
        let build = |app: &mut App, ui: &mut egui::Ui, panel_w: f32| {
            if stacked {
                if theme::ghost(ui, &pal, app.t("Alle afrekeningen", "All statements")).clicked() {
                    app.invoice_open = None;
                }
            } else {
                theme::constrain_width(ui, panel_w);
                app.invoice_list(ui, &pal, false);
            }
        };
        let detail_ui = |app: &mut App, ui: &mut egui::Ui, panel_w: f32| {
            if let Some(invoice) = app.invoice_open.clone() {
                app.invoice_detail(ui, &invoice, &pal, panel_w);
            }
        };

        if stacked {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.set_width(full);
                build(self, ui, left_width);
                ui.add_space(gap);
                detail_ui(self, ui, detail_width);
            });
        } else {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                ui.allocate_ui_with_layout(
                    Vec2::new(left_width, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(left_width);
                        ui.set_max_width(left_width);
                        build(self, ui, left_width);
                    },
                );
                ui.add_space(gap);
                ui.allocate_ui_with_layout(
                    Vec2::new(detail_width, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(detail_width);
                        ui.set_max_width(detail_width);
                        detail_ui(self, ui, detail_width);
                    },
                );
            });
        }

        if start_wizard {
            self.start_wizard();
        }
    }

    fn invoice_list(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, full: bool) {
        let wide = full && ui.available_width() >= 760.0;
        let widths: &[f32] = if wide { &[170.0, 1.0, 100.0, 70.0, 120.0, 130.0, 100.0] } else { &[1.0, 86.0] };
        if wide {
            let titles = [
                (self.t("Nummer", "Number"), false),
                (self.t("Naam", "Name"), false),
                (self.t("Datum", "Date"), false),
                (self.t("Prints", "Prints"), true),
                (self.t("Document", "Document"), false),
                (self.t("Betaling", "Payment"), false),
                (self.t("Totaal", "Total"), true),
            ];
            widgets::list_header(ui, pal, &titles, widths);
        }
        let mut choose = None;
        let opened = self.invoice_open.as_ref().and_then(|invoice| invoice.id);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for invoice in &self.invoices {
                let customer = self.invoice_customer(invoice);
                let active = opened.is_some() && opened == invoice.id;
                let (rect, response) = widgets::list_row(ui, pal, if wide { 48.0 } else { 62.0 }, active);
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, active, &invoice.document_number)
                });
                let mut cells = widgets::columns(rect, widths).into_iter();
                let mut next = || cells.next().unwrap_or(rect);
                let total = format::money(invoice.grand_total_cents());
                if wide {
                    widgets::text_cell(ui, next(), false, &invoice.document_number, 13.5, true, pal.text);
                    widgets::text_cell(ui, next(), false, &customer, 13.0, false, pal.text);
                    widgets::text_cell(ui, next(), false, &format::date(&invoice.created_at), 12.5, false, pal.muted);
                    widgets::text_cell(ui, next(), true, &invoice.print_count.to_string(), 13.0, false, pal.text);
                    widgets::cell(ui, next(), false, |ui| invoice_status(ui, pal, &invoice.status, self.lang));
                    widgets::cell(ui, next(), false, |ui| payment_badge(ui, pal, invoice, self.lang));
                    widgets::text_cell(ui, next(), true, &total, 13.5, true, pal.text);
                } else {
                    let area = next();
                    let middle = area.center().y;
                    let (top, bottom) = (area.with_max_y(middle + 1.0).with_min_y(middle - 21.0), area.with_min_y(middle + 1.0).with_max_y(middle + 19.0));
                    widgets::text_cell(ui, top, false, &invoice.document_number, 13.5, true, pal.text);
                    let line = format!("{customer}  \u{00b7}  {}", format::date(&invoice.created_at));
                    widgets::text_cell(ui, bottom, false, &line, 12.0, false, pal.muted);
                    let right = next();
                    widgets::text_cell(ui, right.with_min_y(top.top()).with_max_y(top.bottom()), true, &total, 13.0, true, pal.text);
                    widgets::text_cell(ui, right.with_min_y(bottom.top()).with_max_y(bottom.bottom()), true, invoice.payment_label_for(self.lang), 11.5, false, payment_color(pal, invoice));
                }
                if response.clicked() {
                    choose = invoice.id;
                }
            }
        });
        if let Some(id) = choose {
            // A second click closes the statement again.
            self.invoice_open = if opened == Some(id) { None } else { self.db.get_invoice(id) };
        }
    }

    fn invoice_customer(&self, invoice: &Invoice) -> String {
        let name = invoice.customer_display_name();
        if !name.trim().is_empty() {
            name
        } else if self.settings.is_professional() {
            self.t("Geen naam", "No name").to_string()
        } else {
            self.t("Persoonlijk", "Personal").to_string()
        }
    }

    fn invoice_detail(&mut self, ui: &mut egui::Ui, invoice: &Invoice, pal: &theme::Palette, body_w: f32) {
        let mut open_pdf = false;
        let mut regenerate = false;
        let mut edit = false;
        let mut duplicate = false;
        let mut remove = false;
        let mut edit_payment = false;
        theme::constrain_width(ui, body_w);
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);

        ui.horizontal(|ui| {
            theme::heading(ui, &invoice.document_number, 22.0, pal.text);
            invoice_status(ui, pal, &invoice.status, self.lang);
            payment_badge(ui, pal, invoice, self.lang);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                theme::heading(ui, &format::money(invoice.grand_total_cents()), 22.0, pal.text);
            });
        });
        let mut lines: Vec<String> = vec![self.invoice_customer(invoice)];
        if self.settings.is_professional() {
            lines.extend(invoice.customer_contact_name());
            lines.push(invoice.customer_address_lines().join(", "));
            lines.push(invoice.school.clone());
            lines.push(invoice.class_name.clone());
        }
        lines.push(format::datetime(&invoice.created_at));
        lines.retain(|line| !line.trim().is_empty());
        ui.add(egui::Label::new(RichText::new(lines.join("  \u{00b7}  ")).size(12.5).color(pal.muted)).wrap());
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
            open_pdf = theme::primary(ui, pal, self.lang.tr("Open PDF")).clicked();
            edit = theme::secondary(ui, pal, self.t("Bewerken", "Edit")).clicked();
            edit_payment = theme::secondary(ui, pal, self.t("Betaling", "Payment")).clicked();
            widgets::more_menu(ui, pal, |ui| {
                if ui.button(self.t("PDF opnieuw", "Regenerate PDF")).clicked() {
                    regenerate = true;
                    ui.close_menu();
                }
                if ui.button(self.t("Dupliceren", "Duplicate")).clicked() {
                    duplicate = true;
                    ui.close_menu();
                }
                ui.separator();
                if ui.button(RichText::new(self.t("Verwijderen", "Delete")).color(pal.danger)).clicked() {
                    remove = true;
                    ui.close_menu();
                }
            });
        });
        ui.add_space(10.0);
        widgets::metrics(
            ui,
            pal,
            &[
                (self.t("Prints", "Prints"), invoice.print_count.to_string(), None),
                (self.t("Gewicht", "Weight"), format::grams(invoice.total_grams), None),
                (self.t("Printtijd", "Print time"), self.duration_text(invoice.total_time_seconds), None),
                (
                    self.t("Indeling", "Layout"),
                    if invoice.pdf_layout == "single_page" {
                        self.t("Compact", "Compact").to_string()
                    } else {
                        self.t("Uitgebreid", "Detailed").to_string()
                    },
                    None,
                ),
            ],
        );
        ui.add_space(8.0);

                        ui.horizontal(|ui| {
                            theme::small_label(ui, self.t("Regels", "Lines"), pal);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "{} {}",
                                        invoice.items.len(),
                                        if invoice.items.len() == 1 {
                                            self.t("regel", "line")
                                        } else {
                                            self.t("regels", "lines")
                                        }
                                    ))
                                    .size(12.0)
                                    .color(pal.muted),
                                );
                            });
                        });
                        ui.add_space(4.0);
                        for (index, item) in invoice.items.iter().enumerate() {
                            if index > 0 {
                                theme::divider(ui, pal);
                            }
                            invoice_line(ui, pal, self, item, index, body_w);
                        }
                        ui.add_space(14.0);

                        // Notes and totals
                        let notes = invoice.notes.trim().to_string();
                        let file_name = std::path::Path::new(&invoice.pdf_path)
                            .file_name()
                            .map(|name| name.to_string_lossy().to_string())
                            .unwrap_or_else(|| invoice.pdf_path.clone());
                        let total_w = 270.0_f32.min(body_w).max(200.0);
                        if body_w < 560.0 {
                            if !notes.is_empty() || !invoice.pdf_path.is_empty() {
                                note_block(ui, pal, self, &notes, &file_name, &invoice.pdf_path);
                                ui.add_space(10.0);
                            }
                            totals_block(ui, pal, self, invoice, &invoice, body_w);
                        } else {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::ZERO;
                                let notes_w = (body_w - total_w - 18.0).max(140.0);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(notes_w, 0.0),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        ui.set_width(notes_w);
                                        ui.set_max_width(notes_w);
                                        theme::constrain_width(ui, notes_w);
                                        note_block(ui, pal, self, &notes, &file_name, &invoice.pdf_path);
                                    },
                                );
                                ui.add_space(18.0);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(total_w, 0.0),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        ui.set_width(total_w);
                                        ui.set_max_width(total_w);
                                        theme::constrain_width(ui, total_w);
                                        totals_block(ui, pal, self, invoice, &invoice, total_w);
                                    },
                                );
                            });
                        }

        if open_pdf {
            let path = std::path::Path::new(&invoice.pdf_path);
            if path.exists() {
                open_file(path);
            } else if !invoice.pdf_path.is_empty() {
                self.toast(
                    self.t(
                        "Het PDF-bestand staat niet meer op deze locatie.",
                        "The PDF file is no longer at this location.",
                    ),
                    ToastKind::Warning,
                );
            }
        }
        if regenerate {
            if let Some(id) = invoice.id {
                self.regenerate_invoice(id);
            }
        }
        if edit {
            self.invoice_edit = Some(invoice.clone());
        }
        if duplicate {
            let number = match self.db.allocate_document_number(&self.settings.document_prefix) {
                Ok(number) => number,
                Err(error) => {
                    self.toast(error, ToastKind::Error);
                    return;
                }
            };
            if let Some(id) = invoice.id {
                match self.db.duplicate_invoice(id, &number) {
                    Ok(new_id) => {
                        self.invoice_open = self.db.get_invoice(new_id);
                        self.toast(
                            format!("{} {number}", self.t("Concept gemaakt:", "Draft created:")),
                            ToastKind::Success,
                        );
                        self.reload();
                    }
                    Err(error) => self.toast(error, ToastKind::Error),
                }
            }
        }
        if edit_payment {
            self.editor_error = None;
            self.payment_editor = Some(invoice.clone());
        }
        if remove {
            if let Some(id) = invoice.id {
                self.confirm = Some(ConfirmAction::DeleteInvoice(id));
            }
        }
    }
}

fn invoice_status_color(pal: &theme::Palette, status: &str) -> Color32 {
    match status {
        "concept" => pal.info,
        "aangepast" => pal.warning,
        _ => pal.success,
    }
}

fn invoice_status_text(status: &str, lang: crate::i18n::Lang) -> &'static str {
    match status {
        "concept" => lang.pick("Concept", "Draft"),
        "aangepast" => lang.pick("Aangepast", "Changed"),
        _ => lang.pick("Definitief", "Final"),
    }
}

fn invoice_status(ui: &mut egui::Ui, pal: &theme::Palette, status: &str, lang: crate::i18n::Lang) {
    theme::status_badge(ui, pal, invoice_status_color(pal, status), invoice_status_text(status, lang));
}

fn payment_color(pal: &theme::Palette, invoice: &Invoice) -> Color32 {
    match invoice.payment_label() {
        "cancelled" => pal.muted,
        "paid" => pal.success,
        "partial" => pal.info,
        _ => {
            if invoice.is_overdue() {
                pal.danger
            } else {
                pal.warning
            }
        }
    }
}

fn payment_badge(ui: &mut egui::Ui, pal: &theme::Palette, invoice: &Invoice, lang: crate::i18n::Lang) {
    theme::status_badge(ui, pal, payment_color(pal, invoice), invoice.payment_label_for(lang));
}

fn invoice_line(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    app: &mut App,
    item: &crate::models::InvoiceItem,
    index: usize,
    body_w: f32,
) {
    let compact = body_w < 620.0;
    let name = if item.print_name.chars().count() > 58 {
        format!("{}...", item.print_name.chars().take(55).collect::<String>())
    } else {
        item.print_name.clone()
    };
    let summary = if item.filament_summary.chars().count() > 84 {
        format!("{}...", item.filament_summary.chars().take(81).collect::<String>())
    } else {
        item.filament_summary.clone()
    };
    ui.add_space(8.0);
    if compact {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            crate::app::thumbnail(ui, &mut app.thumbs, &item.thumbnail_path, 36.0, pal);
            ui.add_space(10.0);
            let text_w = (body_w - 46.0).max(80.0);
            ui.allocate_ui_with_layout(
                Vec2::new(text_w, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(text_w);
                    ui.set_max_width(text_w);
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("{}. {}", index + 1, name))
                                .size(12.5)
                                .family(theme::bold())
                                .color(pal.text),
                        )
                        .truncate(),
                    );
                    if !summary.is_empty() {
                        ui.add(
                            egui::Label::new(
                                RichText::new(summary.clone()).size(12.0).color(pal.muted),
                            )
                            .truncate(),
                        );
                    }
                    ui.add_space(3.0);
                    let price_w = 88.0_f32.min((text_w * 0.35).max(64.0));
                    let meta_w = (text_w - price_w - 8.0).max(60.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        ui.allocate_ui_with_layout(
                            Vec2::new(meta_w, 0.0),
                            egui::Layout::left_to_right(egui::Align::Min),
                            |ui| {
                                ui.set_max_width(meta_w);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!(
                                            "{}x  \u{00b7}  {}  \u{00b7}  {}",
                                            item.quantity,
                                            format::grams(item.total_grams),
                                            app.duration_text(item.print_time_seconds)
                                        ))
                                        .size(12.0)
                                        .color(pal.muted),
                                    )
                                    .truncate(),
                                );
                            },
                        );
                        ui.add_space(8.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(price_w, 0.0),
                            egui::Layout::top_down(egui::Align::Max),
                            |ui| {
                                ui.set_width(price_w);
                                ui.set_max_width(price_w);
                                ui.label(
                                    RichText::new(format::money(item.total_cents))
                                        .size(12.5)
                                        .family(theme::bold())
                                        .color(pal.text),
                                );
                            },
                        );
                    });
                },
            );
        });
    } else {
        const THUMB_W: f32 = 36.0;
        const QTY_W: f32 = 44.0;
        const GRAMS_W: f32 = 68.0;
        const TIME_W: f32 = 88.0;
        const MONEY_W: f32 = 86.0;
        const GAP: f32 = 8.0;
        let fixed_w = THUMB_W + QTY_W + GRAMS_W + TIME_W + MONEY_W + GAP * 5.0;
        let name_w = (body_w - fixed_w).max(100.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            crate::app::thumbnail(ui, &mut app.thumbs, &item.thumbnail_path, THUMB_W, pal);
            ui.add_space(GAP);
            ui.allocate_ui_with_layout(
                Vec2::new(name_w, 36.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(name_w);
                    ui.set_max_width(name_w);
                    theme::constrain_width(ui, name_w);
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("{}. {}", index + 1, name))
                                .size(12.5)
                                .family(theme::bold())
                                .color(pal.text),
                        )
                        .truncate(),
                    );
                    if !summary.is_empty() {
                        ui.add(
                            egui::Label::new(RichText::new(summary.clone()).size(11.5).color(pal.muted))
                                .truncate(),
                        );
                    }
                },
            );
            ui.add_space(GAP);
            right_cell(ui, QTY_W, &format!("{}x", item.quantity), pal.muted, 11.5);
            ui.add_space(GAP);
            right_cell(ui, GRAMS_W, &format::grams(item.total_grams), pal.muted, 11.5);
            ui.add_space(GAP);
            right_cell(ui, TIME_W, &app.duration_text(item.print_time_seconds), pal.muted, 11.5);
            ui.add_space(GAP);
            right_cell(ui, MONEY_W, &format::money(item.total_cents), pal.text, 12.3);
        });
    }
    ui.add_space(8.0);
}

fn note_block(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    app: &App,
    notes: &str,
    file_name: &str,
    pdf_path: &str,
) {
    if !notes.is_empty() {
        theme::small_label(ui, app.t("Toelichting", "Notes"), pal);
        ui.add_space(2.0);
        ui.add(
            egui::Label::new(RichText::new(notes).size(11.5).color(pal.muted)).wrap(),
        );
    }
    if !pdf_path.is_empty() {
        ui.add_space(8.0);
        theme::small_label(ui, app.t("PDF-bestand", "PDF file"), pal);
        ui.add_space(2.0);
        ui.add(
            egui::Label::new(RichText::new(file_name).size(12.0).color(pal.muted)).wrap(),
        )
        .on_hover_text(pdf_path);
    }
}

fn totals_block(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    app: &App,
    invoice: &Invoice,
    _source: &Invoice,
    width: f32,
) {
    theme::inset(pal)
        .show(ui, |ui| {
            theme::constrain_width(ui, width - 28.0);
            total_line(ui, pal, app.t("Materialen", "Materials"), invoice.material_cost_cents);
            if invoice.include_electricity {
                total_line(ui, pal, app.t("Elektriciteit", "Electricity"), invoice.energy_cost_cents);
            }
            if invoice.include_machine {
                total_line(ui, pal, app.t("Machine", "Machine"), invoice.machine_cost_cents);
            }
            if invoice.include_extra || invoice.extra_cost_cents > 0 {
                total_line(ui, pal, app.t("Overig", "Other"), invoice.extra_cost_cents);
            }
            let (excl, vat, incl) = invoice.vat_breakdown();
            if invoice.vat_rate_bp > 0 {
                total_line(ui, pal, &format!("{} ({:.2}%)", app.t("Exclusief btw", "Excluding VAT"), invoice.vat_rate_bp as f64 / 100.0), excl);
                total_line(ui, pal, &format!("{} ({:.2}%)", app.t("Btw", "VAT"), invoice.vat_rate_bp as f64 / 100.0), vat);
                ui.add_space(4.0);
            }
            ui.add_space(6.0);
            theme::divider(ui, pal);
            ui.horizontal(|ui| {
                theme::heading(ui, app.t("Totaal", "Total"), 14.0, pal.text);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    theme::heading(ui, &format::money(incl), 18.0, pal.text);
                });
            });
            ui.add_space(10.0);
            let payment_color = payment_color(pal, invoice);
            ui.horizontal(|ui| {
                theme::status_badge(ui, pal, payment_color, invoice.payment_label_for(app.lang));
            });
            if invoice.payment_status != "cancelled" {
                ui.add_space(3.0);
                if invoice.due_date.trim().is_empty() {
                    ui.label(RichText::new(format!("{}: {}", app.t("Vervaldatum", "Due date"), "-")).size(11.5).color(pal.muted));
                } else {
                    let due = format::date(&invoice.due_date);
                    let label = if invoice.is_overdue() {
                        format!("{}: {} ({})", app.t("Vervaldatum", "Due date"), due, app.t("vervallen", "overdue"))
                    } else {
                        format!("{}: {}", app.t("Vervaldatum", "Due date"), due)
                    };
                    ui.add(egui::Label::new(RichText::new(label).size(11.5).color(payment_color)).wrap());
                }
                if invoice.outstanding_cents() > 0 && invoice.amount_paid_cents > 0 {
                    total_line(ui, pal, app.t("Betaald", "Paid"), invoice.amount_paid_cents);
                    total_line(ui, pal, app.t("Openstaand", "Outstanding"), invoice.outstanding_cents());
                }
            }
            if !invoice.paid_date.trim().is_empty() {
                ui.label(RichText::new(format!("{}: {}", app.t("Betaald op", "Paid on"), format::date(&invoice.paid_date))).size(11.5).color(pal.muted));
            }
        });
}

fn total_line(ui: &mut egui::Ui, pal: &theme::Palette, label: &str, cents: i64) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(11.5).color(pal.muted));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format::money(cents))
                    .size(12.0)
                    .family(theme::bold())
                    .color(pal.text),
            );
        });
    });
}

fn right_cell(ui: &mut egui::Ui, width: f32, text: &str, color: Color32, size: f32) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, 36.0),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            ui.set_width(width);
            ui.set_max_width(width);
            ui.add(
                egui::Label::new(RichText::new(text).size(size).color(color)).truncate(),
            );
        },
    );
}
