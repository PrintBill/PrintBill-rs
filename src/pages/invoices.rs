//! Statements: a compact document list and a full statement view designed like
//! a printed record, with clear totals and all existing PDF actions.

use eframe::egui;
use egui::{Color32, RichText, Sense, Vec2};

use crate::app::{open_file, page_header, App, ConfirmAction, ToastKind};
use crate::format;
use crate::models::Invoice;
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

        let full = ui.available_width();
        theme::plain_card(&pal).show(ui, |ui| {
            theme::constrain_width(ui, (full - 34.0).max(160.0));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                let hint = self.t("Zoek op nummer, naam of bedrijf", "Search by number, name or company");
                if theme::search_field(ui, &pal, &mut self.invoice_search, hint, 365.0) {
                    self.invoices = self.db.list_invoices(&self.invoice_search);
                }
                let noun = if self.invoices.len() == 1 {
                    self.t("document", "document")
                } else {
                    self.t("documenten", "documents")
                };
                ui.label(
                    RichText::new(format!("{} {}", self.invoices.len(), noun))
                        .size(11.5)
                        .color(pal.muted),
                );
            });
        });
        ui.add_space(14.0);

        let full = ui.available_width();
        let stacked = full < 920.0;
        let gap = if stacked { 14.0 } else { 18.0 };
        let left_width = if stacked {
            (full - 2.0).max(200.0)
        } else {
            326.0
        };
        let detail_width = if stacked {
            left_width
        } else {
            (full - left_width - gap - 2.0).max(240.0)
        };

        let build = |app: &mut App, ui: &mut egui::Ui, panel_w: f32| {
            let left = egui::Frame::none()
                .fill(pal.surface)
                .rounding(12.0)
                .stroke(egui::Stroke::new(1.0, pal.border))
                .inner_margin(egui::Margin::same(8.0))
                .show(ui, |ui| {
                    let inner = (panel_w - 20.0).max(120.0);
                    theme::constrain_width(ui, inner);
                    if app.invoices.is_empty() {
                        ui.vertical_centered(|ui| {
                            ui.add_space(16.0);
                            let (rect, _) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::hover());
                            ui.painter().rect_filled(rect, 10.0, pal.accent_soft);
                            theme::draw_icon(ui.painter(), rect.center(), theme::Icon::Invoices, pal.accent_dark);
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(app.t("Nog geen afrekeningen", "No statements yet"))
                                    .size(13.5)
                                    .family(theme::bold())
                                    .color(pal.text),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(app.t(
                                        "Selecteer prints en maak je eerste afrekening.",
                                        "Select prints and make your first statement.",
                                    ))
                                    .size(11.5)
                                    .color(pal.muted),
                                )
                                .wrap(),
                            );
                            ui.add_space(16.0);
                        });
                    } else {
                        let invoices = app.invoices.clone();
                        let mut choose: Option<i64> = None;
                        for (index, invoice) in invoices.iter().enumerate() {
                            if index > 0 {
                                ui.add_space(3.0);
                            }
                            let is_open = app
                                .invoice_open
                                .as_ref()
                                .and_then(|current| current.id)
                                == invoice.id;
                            let row = egui::Frame::none()
                                .fill(if is_open { pal.accent_soft } else { Color32::TRANSPARENT })
                                .rounding(8.0)
                                .inner_margin(egui::Margin::symmetric(10.0, 10.0))
                                .show(ui, |ui| {
                                    let row_w = (inner - 20.0).max(100.0);
                                    theme::constrain_width(ui, row_w);
                                    let amount_w = 96.0_f32.min((row_w * 0.40).max(64.0));
                                    let text_w = (row_w - amount_w - 8.0).max(60.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(text_w, 0.0),
                                            egui::Layout::top_down(egui::Align::Min),
                                            |ui| {
                                                ui.set_width(text_w);
                                                ui.set_max_width(text_w);
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(&invoice.document_number)
                                                            .size(13.2)
                                                            .family(theme::bold())
                                                            .color(if is_open { pal.accent_dark } else { pal.text }),
                                                    )
                                                    .truncate(),
                                                );
                                                let customer = {
                                                    let name = invoice.customer_display_name();
                                                    if name.trim().is_empty() {
                                                        if app.settings.is_professional() {
                                                            app.t("Geen naam", "No name").to_string()
                                                        } else {
                                                            app.t("Persoonlijk", "Personal").to_string()
                                                        }
                                                    } else {
                                                        name
                                                    }
                                                };
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(format!(
                                                            "{}  \u{00b7}  {}",
                                                            customer,
                                                            format::date(&invoice.created_at)
                                                        ))
                                                        .size(11.0)
                                                        .color(pal.muted),
                                                    )
                                                    .truncate(),
                                                );
                                            },
                                        );
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(amount_w, 0.0),
                                            egui::Layout::top_down(egui::Align::Max),
                                            |ui| {
                                                ui.set_width(amount_w);
                                                ui.set_max_width(amount_w);
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(format::money(invoice.grand_total_cents()))
                                                            .size(14.0)
                                                            .family(theme::bold())
                                                            .color(if is_open { pal.accent_dark } else { pal.text }),
                                                    )
                                                    .truncate(),
                                                );
                                            },
                                        );
                                    });
                                    ui.add_space(6.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                                        invoice_status(ui, &pal, &invoice.status, app.lang);
                                        payment_badge(ui, &pal, invoice, app.lang);
                                        ui.label(
                                            RichText::new(format!(
                                                "{} {}",
                                                invoice.print_count,
                                                app.print_word(invoice.print_count)
                                            ))
                                            .size(10.5)
                                            .color(pal.muted),
                                        );
                                    });
                                })
                                .response
                                .interact(Sense::click());
                            if row.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                ui.painter().rect_stroke(
                                    row.rect,
                                    8.0,
                                    egui::Stroke::new(
                                        1.0,
                                        if is_open { pal.accent } else { theme::alpha(pal.accent, 100) },
                                    ),
                                );
                            }
                            if row.clicked() {
                                choose = invoice.id;
                            }
                            if is_open {
                                let bar = egui::Rect::from_min_size(
                                    egui::pos2(row.rect.left(), row.rect.top() + 10.0),
                                    Vec2::new(3.0, row.rect.height() - 20.0),
                                );
                                ui.painter().rect_filled(bar, 1.5, pal.accent);
                            }
                        }
                        if let Some(id) = choose {
                            app.invoice_open = app.db.get_invoice(id);
                        }
                    }
                });
            let _ = left;
        };

        let detail_ui = |app: &mut App, ui: &mut egui::Ui, panel_w: f32| {
            if let Some(invoice) = app.invoice_open.clone() {
                app.invoice_detail(ui, &invoice, &pal, panel_w);
            } else {
                egui::Frame::none()
                    .fill(pal.surface)
                    .rounding(12.0)
                    .stroke(egui::Stroke::new(1.0, pal.border))
                    .inner_margin(egui::Margin::same(20.0))
                    .show(ui, |ui| {
                        theme::constrain_width(ui, (panel_w - 44.0).max(140.0));
                        ui.vertical_centered(|ui| {
                            ui.add_space(26.0);
                            let (rect, _) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
                            ui.painter().rect_filled(rect, 12.0, pal.accent_soft);
                            theme::draw_icon(ui.painter(), rect.center(), theme::Icon::Invoices, pal.accent_dark);
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(app.t("Kies een afrekening", "Choose a statement"))
                                    .size(16.0)
                                    .family(theme::bold())
                                    .color(pal.text),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(app.t(
                                        "De regels, totalen en PDF-knoppen verschijnen hier.",
                                        "The lines, totals and PDF buttons appear here.",
                                    ))
                                    .size(12.0)
                                    .color(pal.muted),
                                )
                                .wrap(),
                            );
                            ui.add_space(26.0);
                        });
                    });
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

    fn invoice_detail(&mut self, ui: &mut egui::Ui, invoice: &Invoice, pal: &theme::Palette, outer_width: f32) {
        let mut open_pdf = false;
        let mut regenerate = false;
        let mut edit = false;
        let mut duplicate = false;
        let mut remove = false;
        let mut edit_payment = false;

        let card_w = outer_width.max(240.0);
        let content_w = (card_w - 4.0).max(200.0);
        let compact_header = content_w < 540.0;

        egui::Frame::none()
            .fill(pal.surface)
            .rounding(12.0)
            .stroke(egui::Stroke::new(1.0, pal.border))
            .show(ui, |ui| {
                theme::constrain_width(ui, content_w);

                // Document header band
                egui::Frame::none()
                    .fill(pal.ink)
                    .rounding(egui::Rounding {
                        nw: 11.0,
                        ne: 11.0,
                        sw: 0.0,
                        se: 0.0,
                    })
                    .inner_margin(egui::Margin::symmetric(22.0, 18.0))
                    .show(ui, |ui| {
                        let header_w = (content_w - 46.0).max(120.0);
                        theme::constrain_width(ui, header_w);
                        let status_color = invoice_status_color(pal, &invoice.status);
                        let status_text = invoice_status_text(&invoice.status, self.lang).to_string();
                        let right_w = 190.0_f32.min((header_w * 0.45).max(120.0));
                        let left_w = if compact_header {
                            header_w
                        } else {
                            (header_w - right_w - 12.0).max(120.0)
                        };
                        let mut draw_left = |ui: &mut egui::Ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(self.t("AFREKENING", "STATEMENT"))
                                        .size(9.8)
                                        .family(theme::bold())
                                        .color(pal.brand_cyan),
                                );
                                ui.add_space(2.0);
                                on_dark_badge(ui, pal, status_color, &status_text);
                            });
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(&invoice.document_number)
                                    .size(24.0)
                                    .family(theme::bold())
                                    .color(pal.sidebar_text),
                            );
                            let customer = {
                                let name = invoice.customer_display_name();
                                if name.trim().is_empty() {
                                    if self.settings.is_professional() {
                                        self.t("Geen naam opgegeven", "No name given").to_string()
                                    } else {
                                        self.t("Persoonlijke administratie", "Personal record").to_string()
                                    }
                                } else {
                                    name
                                }
                            };
                            let mut lines: Vec<String> = vec![customer];
                            if self.settings.is_professional() {
                                if let Some(contact) = invoice.customer_contact_name() {
                                    lines.push(contact);
                                }
                                let address = invoice.customer_address_lines().join(", ");
                                if !address.trim().is_empty() {
                                    lines.push(address);
                                }
                                if !invoice.school.trim().is_empty() {
                                    lines.push(invoice.school.clone());
                                }
                                if !invoice.class_name.trim().is_empty() {
                                    lines.push(invoice.class_name.clone());
                                }
                            }
                            for line in lines {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(line)
                                            .size(11.8)
                                            .color(Color32::from_rgb(203, 216, 229)),
                                    )
                                    .wrap(),
                                );
                            }
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(format::datetime(&invoice.created_at))
                                    .size(11.0)
                                    .color(pal.sidebar_muted),
                            );
                        };
                        if compact_header {
                            draw_left(ui);
                        } else {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::ZERO;
                                ui.allocate_ui_with_layout(
                                    Vec2::new(left_w, 0.0),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        ui.set_width(left_w);
                                        ui.set_max_width(left_w);
                                        theme::constrain_width(ui, left_w);
                                        draw_left(ui);
                                    },
                                );
                                ui.add_space(12.0);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(right_w, 0.0),
                                    egui::Layout::top_down(egui::Align::Max),
                                    |ui| {
                                        ui.set_width(right_w);
                                        ui.set_max_width(right_w);
                                        ui.label(
                                            RichText::new(self.t("TOTAAL", "TOTAL"))
                                                .size(9.8)
                                                .family(theme::bold())
                                                .color(pal.sidebar_muted),
                                        );
                                        ui.label(
                                            RichText::new(format::money(invoice.grand_total_cents()))
                                                .size(26.0)
                                                .family(theme::bold())
                                                .color(pal.sidebar_text),
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "{} {}",
                                                invoice.print_count,
                                                self.print_word(invoice.print_count)
                                            ))
                                            .size(11.0)
                                            .color(pal.sidebar_muted),
                                        );
                                    },
                                );
                            });
                        }
                    });

                // Body
                egui::Frame::none()
                    .inner_margin(egui::Margin::symmetric(22.0, 18.0))
                    .show(ui, |ui| {
                        let body_w = (content_w - 46.0).max(120.0);
                        theme::constrain_width(ui, body_w);

                        // Fact strip
                        egui::Frame::none()
                            .fill(pal.surface_alt)
                            .rounding(8.0)
                            .stroke(egui::Stroke::new(1.0, theme::alpha(pal.border, 160)))
                            .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                            .show(ui, |ui| {
                                theme::constrain_width(ui, (body_w - 26.0).max(100.0));
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(22.0, 8.0);
                                    info_block(ui, pal, self.t("Prints", "Prints"), &invoice.print_count.to_string());
                                    info_block(ui, pal, self.t("Gewicht", "Weight"), &format::grams(invoice.total_grams));
                                    info_block(ui, pal, self.t("Printtijd", "Print time"), &self.duration_text(invoice.total_time_seconds));
                                    info_block(
                                        ui,
                                        pal,
                                        self.t("Indeling", "Layout"),
                                        if invoice.pdf_layout == "single_page" {
                                            self.t("Compact", "Compact")
                                        } else {
                                            self.t("Uitgebreid", "Detailed")
                                        },
                                    );
                                    if compact_header {
                                        info_block(ui, pal, self.t("Totaal", "Total"), &format::money(invoice.grand_total_cents()));
                                    }
                                });
                            });
                        ui.add_space(16.0);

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
                                    .size(11.0)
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

                        ui.add_space(14.0);
                        theme::divider(ui, pal);
                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                            if theme::primary(ui, pal, self.lang.tr("Open PDF")).clicked() {
                                open_pdf = true;
                            }
                            if theme::secondary(ui, pal, self.t("PDF opnieuw", "Regenerate PDF")).clicked() {
                                regenerate = true;
                            }
                            if theme::secondary(ui, pal, self.t("Bewerken", "Edit")).clicked() {
                                edit = true;
                            }
                            if theme::secondary(ui, pal, self.t("Dupliceren", "Duplicate")).clicked() {
                                duplicate = true;
                            }
                            if theme::secondary(ui, pal, self.t("Betaling", "Payment")).clicked() {
                                edit_payment = true;
                            }
                            if theme::danger(ui, pal, self.t("Verwijderen", "Delete")).clicked() {
                                remove = true;
                            }
                        });
                    });
            });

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

fn lift_on_dark(color: Color32) -> Color32 {
    Color32::from_rgb(
        (color.r() as f32 * 0.45 + 148.0) as u8,
        (color.g() as f32 * 0.45 + 148.0) as u8,
        (color.b() as f32 * 0.45 + 148.0) as u8,
    )
}

fn on_dark_badge(ui: &mut egui::Ui, pal: &theme::Palette, color: Color32, label: &str) {
    let text_color = if pal.dark { color } else { lift_on_dark(color) };
    egui::Frame::none()
        .fill(theme::alpha(color, if pal.dark { 46 } else { 86 }))
        .rounding(6.0)
        .inner_margin(egui::Margin::symmetric(8.0, 3.0))
        .show(ui, |ui| {
            ui.label(
                RichText::new(label)
                    .size(10.2)
                    .family(theme::bold())
                    .color(text_color),
            );
        });
}

fn info_block(ui: &mut egui::Ui, pal: &theme::Palette, label: &str, value: &str) {
    ui.vertical(|ui| {
        ui.label(
            RichText::new(label.to_uppercase())
                .size(9.3)
                .family(theme::bold())
                .color(pal.muted),
        );
        ui.label(
            RichText::new(value)
                .size(13.0)
                .family(theme::bold())
                .color(pal.text),
        );
    });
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
                                RichText::new(summary.clone()).size(11.0).color(pal.muted),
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
                                        .size(11.0)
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
                            egui::Label::new(RichText::new(summary.clone()).size(10.8).color(pal.muted))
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
            egui::Label::new(RichText::new(file_name).size(11.2).color(pal.muted)).wrap(),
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
    let inner_w = (width - 32.0).max(80.0);
    theme::constrain_width(ui, inner_w);
    egui::Frame::none()
        .fill(pal.surface_alt)
        .rounding(8.0)
        .stroke(egui::Stroke::new(1.0, theme::alpha(pal.border, 160)))
        .inner_margin(egui::Margin::symmetric(14.0, 12.0))
        .show(ui, |ui| {
            let content_w = (inner_w - 26.0).max(60.0);
            theme::constrain_width(ui, content_w);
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
            egui::Frame::none()
                .fill(pal.ink)
                .rounding(7.0)
                .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                .show(ui, |ui| {
                    theme::constrain_width(ui, (content_w - 26.0).max(50.0));
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(app.t("Totaal", "Total"))
                                .size(12.5)
                                .family(theme::bold())
                                .color(pal.sidebar_muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format::money(incl))
                                    .size(18.0)
                                    .family(theme::bold())
                                    .color(pal.sidebar_text),
                            );
                        });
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
                    ui.label(RichText::new(format!("{}: {}", app.t("Vervaldatum", "Due date"), "-")).size(10.8).color(pal.muted));
                } else {
                    let due = format::date(&invoice.due_date);
                    let label = if invoice.is_overdue() {
                        format!("{}: {} ({})", app.t("Vervaldatum", "Due date"), due, app.t("vervallen", "overdue"))
                    } else {
                        format!("{}: {}", app.t("Vervaldatum", "Due date"), due)
                    };
                    ui.add(egui::Label::new(RichText::new(label).size(10.8).color(payment_color)).wrap());
                }
                if invoice.outstanding_cents() > 0 && invoice.amount_paid_cents > 0 {
                    total_line(ui, pal, app.t("Betaald", "Paid"), invoice.amount_paid_cents);
                    total_line(ui, pal, app.t("Openstaand", "Outstanding"), invoice.outstanding_cents());
                }
            }
            if !invoice.paid_date.trim().is_empty() {
                ui.label(RichText::new(format!("{}: {}", app.t("Betaald op", "Paid on"), format::date(&invoice.paid_date))).size(10.8).color(pal.muted));
            }
        });
}

fn total_line(ui: &mut egui::Ui, pal: &theme::Palette, label: &str, cents: i64) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(11.5).color(pal.muted));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format::money(cents))
                    .size(11.8)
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
