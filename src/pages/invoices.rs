//! Statements: list on the left, a full document view on the right.

use eframe::egui;
use egui::{RichText, Sense, Vec2};

use crate::app::{page_header, open_file, App, ConfirmAction, ToastKind};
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

        ui.horizontal_wrapped(|ui| {
            let hint = self.t("Zoek op nummer, naam of bedrijf", "Search by number, name or company");
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.invoice_search)
                    .hint_text(hint)
                    .desired_width(320.0)
                    .margin(Vec2::new(10.0, 7.0)),
            );
            if response.changed() {
                self.invoices = self.db.list_invoices(&self.invoice_search);
            }
            let noun = if self.invoices.len() == 1 {
                self.t("document", "document")
            } else {
                self.t("documenten", "documents")
            };
            ui.label(
                RichText::new(format!("{} {}", self.invoices.len(), noun))
                    .size(10.5)
                    .color(pal.muted),
            );
        });
        ui.add_space(12.0);

        let full = ui.available_width();
        let stacked = full < 880.0;
        let left_width = if stacked { full } else { 320.0 };
        let detail_width = if stacked {
            full
        } else {
            (full - left_width - 16.0 - 24.0).max(260.0)
        };
        let mut body = |ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing = Vec2::new(16.0, 12.0);
            ui.allocate_ui_with_layout(
                Vec2::new(left_width, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    theme::constrain_width(ui, left_width);
                    if self.invoices.is_empty() {
                        theme::card(&pal).show(ui, |ui| {
                            theme::constrain_width(ui, left_width - 36.0);
                            ui.label(
                                RichText::new(self.t("Nog geen afrekeningen", "No statements yet"))
                                    .size(13.0)
                                    .family(theme::bold())
                                    .color(pal.text),
                            );
                            ui.label(
                                RichText::new(self.t(
                                    "Selecteer prints en maak je eerste afrekening.",
                                    "Select prints and make your first statement.",
                                ))
                                .size(11.0)
                                .color(pal.muted),
                            );
                        });
                    } else {
                        let invoices = self.invoices.clone();
                        let mut choose: Option<i64> = None;
                        for invoice in invoices.iter() {
                            let is_open = self
                                .invoice_open
                                .as_ref()
                                .and_then(|current| current.id)
                                == invoice.id;
                            let fill = if is_open { pal.accent_soft } else { pal.surface };
                            let stroke = if is_open {
                                egui::Stroke::new(1.0, pal.accent.gamma_multiply(0.5))
                            } else {
                                egui::Stroke::new(1.0, pal.border)
                            };
                            let card = egui::Frame::none()
                                .fill(fill)
                                .rounding(12.0)
                                .stroke(stroke)
                                .inner_margin(egui::Margin::symmetric(13.0, 11.0))
                                .show(ui, |ui| {
                                    theme::constrain_width(ui, left_width - 26.0);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(&invoice.document_number)
                                                .size(12.5)
                                                .family(theme::bold())
                                                .color(pal.text),
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            invoice_status(ui, &pal, invoice.status.as_str(), self.lang);
                                        });
                                    });
                                    let customer = {
                                        let name = invoice.customer_display_name();
                                        if name.trim().is_empty() {
                                            if self.settings.is_professional() {
                                                self.t("Geen naam", "No name").to_string()
                                            } else {
                                                self.t("Persoonlijk", "Personal").to_string()
                                            }
                                        } else {
                                            name
                                        }
                                    };
                                    ui.label(
                                        RichText::new(format!(
                                            "{}  \u{00b7}  {}",
                                            customer,
                                            format::date(&invoice.created_at)
                                        ))
                                        .size(10.5)
                                        .color(pal.muted),
                                    );
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format::money(invoice.total_cents))
                                                .size(13.5)
                                                .family(theme::bold())
                                                .color(if is_open { pal.accent_dark } else { pal.text }),
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "{} {}",
                                                    invoice.print_count,
                                                    self.print_word(invoice.print_count)
                                                ))
                                                .size(10.0)
                                                .color(pal.muted),
                                            );
                                        });
                                    });
                                });
                            // The whole card is clickable, not only a button.
                            let response = ui.interact(
                                card.response.rect,
                                ui.id().with(("invoice_card", invoice.id)),
                                Sense::click(),
                            );
                            if response.clicked() {
                                choose = invoice.id;
                            }
                            if response.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                ui.painter().rect_stroke(
                                    card.response.rect,
                                    12.0,
                                    egui::Stroke::new(1.0, pal.accent.gamma_multiply(0.6)),
                                );
                            }
                            ui.add_space(8.0);
                        }
                        if let Some(id) = choose {
                            self.invoice_open = self.db.get_invoice(id);
                        }
                    }
                },
            );
            ui.allocate_ui_with_layout(
                Vec2::new(detail_width, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    theme::constrain_width(ui, detail_width);
                    if let Some(invoice) = self.invoice_open.clone() {
                        self.invoice_detail(ui, &invoice, &pal, detail_width);
                    } else {
                        theme::card(&pal).show(ui, |ui| {
                            theme::constrain_width(ui, theme::card_content_width(detail_width));
                        ui.vertical_centered(|ui| {
                            ui.add_space(30.0);
                            let (rect, _) = ui.allocate_exact_size(Vec2::splat(54.0), Sense::hover());
                            ui.painter().circle_filled(rect.center(), 27.0, pal.accent_soft);
                            theme::draw_icon(ui.painter(), rect.center(), theme::Icon::Invoices, pal.accent);
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(self.t("Kies een afrekening", "Choose a statement"))
                                    .size(15.0)
                                    .family(theme::bold())
                                    .color(pal.text),
                            );
                            ui.label(
                                RichText::new(self.t(
                                    "De details, regels en PDF verschijnen hier.",
                                    "The details, lines and PDF appear here.",
                                ))
                                .size(11.5)
                                .color(pal.muted),
                            );
                            ui.add_space(30.0);
                        });
                        });
                    }
                },
            );
        };
        if stacked {
            ui.horizontal_wrapped(|ui| body(ui));
        } else {
            ui.horizontal_top(|ui| body(ui));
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

        theme::card(pal).show(ui, |ui| {
            theme::constrain_width(ui, theme::card_content_width(outer_width));
            let content_w = ui.available_width();
            let compact_header = content_w < 480.0;
            let title_w = if compact_header {
                content_w
            } else {
                (content_w - 250.0).max(200.0)
            };
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(10.0, 8.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(title_w, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        theme::constrain_width(ui, title_w);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&invoice.document_number)
                                    .size(20.0)
                                    .family(theme::bold())
                                    .color(pal.text),
                            );
                            invoice_status(ui, pal, &invoice.status, self.lang);
                        });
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
                        let mut line = customer;
                        if self.settings.is_professional() {
                            if let Some(contact) = invoice.customer_contact_name() {
                                line.push_str(&format!("  \u{00b7}  {}", contact));
                            }
                            for address_line in invoice.customer_address_lines() {
                                line.push_str(&format!("  \u{00b7}  {}", address_line));
                            }
                            if !invoice.school.trim().is_empty() {
                                line.push_str(&format!("  \u{00b7}  {}", invoice.school));
                            }
                            if !invoice.class_name.trim().is_empty() {
                                line.push_str(&format!("  \u{00b7}  {}", invoice.class_name));
                            }
                        }
                        ui.add(
                            egui::Label::new(RichText::new(line).size(11.5).color(pal.muted)).wrap(),
                        );
                        ui.label(
                            RichText::new(format::datetime(&invoice.created_at))
                                .size(10.5)
                                .color(pal.muted),
                        );
                    },
                );
                ui.horizontal_wrapped(|ui| {
                    if theme::primary(ui, pal, self.t("Open PDF", "Open PDF")).clicked() {
                        open_pdf = true;
                    }
                    if theme::secondary(ui, pal, self.t("PDF opnieuw", "Regenerate PDF")).clicked() {
                        regenerate = true;
                    }
                });
            });
            ui.add_space(12.0);
            theme::divider(ui, pal);
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(22.0, 8.0);
                info_block(ui, pal, self.t("Prints", "Prints"), &invoice.print_count.to_string());
                info_block(ui, pal, self.t("Gewicht", "Weight"), &format::grams(invoice.total_grams));
                info_block(ui, pal, self.t("Printtijd", "Print time"), &self.duration_text(invoice.total_time_seconds));
                info_block(ui, pal, self.t("Indeling", "Layout"), if invoice.pdf_layout == "single_page" { self.t("Compact", "Compact") } else { self.t("Uitgebreid", "Detailed") });
                info_block(ui, pal, self.t("Totaal", "Total"), &format::money(invoice.total_cents));
            });
            ui.add_space(14.0);

            theme::small_label(ui, self.t("Regels", "Lines"), pal);
            ui.add_space(6.0);
            egui::ScrollArea::horizontal()
                .id_salt("invoice_lines")
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.set_min_width(520.0);
                    for (index, item) in invoice.items.iter().enumerate() {
                ui.horizontal(|ui| {
                    crate::app::thumbnail(ui, &mut self.thumbs, &item.thumbnail_path, 28.0, pal);
                    ui.add_space(2.0);
                    let width = (ui.available_width() - 232.0).max(140.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(width, 34.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            let name = if item.print_name.chars().count() > 52 {
                                format!("{}...", item.print_name.chars().take(49).collect::<String>())
                            } else {
                                item.print_name.clone()
                            };
                            ui.label(
                                RichText::new(format!("{}. {}", index + 1, name))
                                    .size(11.5)
                                    .family(theme::bold())
                                    .color(pal.text),
                            );
                            let summary = if item.filament_summary.chars().count() > 74 {
                                format!("{}...", item.filament_summary.chars().take(71).collect::<String>())
                            } else {
                                item.filament_summary.clone()
                            };
                            if !summary.is_empty() {
                                ui.label(RichText::new(summary).size(9.5).color(pal.muted));
                            }
                        },
                    );
                    right_cell(ui, 52.0, &format!("{}x", item.quantity), pal, 11.0);
                    right_cell(ui, 74.0, &format::grams(item.total_grams), pal, 10.5);
                    right_cell(ui, 74.0, &self.duration_text(item.print_time_seconds), pal, 10.5);
                    right_cell(ui, 84.0, &format::money(item.total_cents), pal, 11.5);
                });
                        if index + 1 < invoice.items.len() {
                            ui.add_space(6.0);
                        }
                    }
                });
            ui.add_space(10.0);
            theme::divider(ui, pal);
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(12.0, 10.0);
                ui.vertical(|ui| {
                    if !invoice.notes.trim().is_empty() {
                        theme::small_label(ui, self.t("Toelichting", "Notes"), pal);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&invoice.notes).size(10.5).color(pal.muted),
                            )
                            .wrap(),
                        );
                    }
                    if !invoice.pdf_path.is_empty() {
                        ui.add_space(6.0);
                        let name = std::path::Path::new(&invoice.pdf_path)
                            .file_name()
                            .map(|name| name.to_string_lossy().to_string())
                            .unwrap_or_else(|| invoice.pdf_path.clone());
                        ui.label(
                            RichText::new(format!("PDF: {name}"))
                                .size(9.5)
                                .color(pal.muted),
                        )
                        .on_hover_text(&invoice.pdf_path);
                    }
                });
                ui.vertical(|ui| {
                        ui.set_width(230.0);
                        total_line(ui, pal, self.t("Materialen", "Materials"), invoice.material_cost_cents, false);
                        if invoice.include_electricity {
                            total_line(ui, pal, self.t("Elektriciteit", "Electricity"), invoice.energy_cost_cents, false);
                        }
                        if invoice.include_machine {
                            total_line(ui, pal, self.t("Machine", "Machine"), invoice.machine_cost_cents, false);
                        }
                        if invoice.include_extra {
                            total_line(ui, pal, self.t("Overig", "Other"), invoice.extra_cost_cents, false);
                        }
                        ui.add_space(4.0);
                        egui::Frame::none()
                            .fill(pal.soft(pal.accent))
                            .rounding(10.0)
                            .inner_margin(egui::Margin::symmetric(12.0, 9.0))
                            .show(ui, |ui| {
                                ui.set_width(206.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(self.t("Totaal", "Total"))
                                            .size(12.0)
                                            .family(theme::bold())
                                            .color(pal.accent_dark),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(format::money(invoice.total_cents))
                                                .size(16.0)
                                                .family(theme::bold())
                                                .color(pal.accent_dark),
                                        );
                                    });
                                });
                            });
                    });
            });
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                if theme::secondary_small(ui, pal, self.t("Bewerken", "Edit")).clicked() {
                    edit = true;
                }
                if theme::secondary_small(ui, pal, self.t("Dupliceren", "Duplicate")).clicked() {
                    duplicate = true;
                }
                if theme::danger(ui, pal, self.t("Verwijderen", "Delete")).clicked() {
                    remove = true;
                }
            });
        });

        if open_pdf {
            let path = std::path::Path::new(&invoice.pdf_path);
            if path.exists() {
                open_file(path);
            } else if !invoice.pdf_path.is_empty() {
                self.toast(
                    self.t("Het PDF-bestand staat niet meer op deze locatie.", "The PDF file is no longer at this location."),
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
        if remove {
            if let Some(id) = invoice.id {
                self.confirm = Some(ConfirmAction::DeleteInvoice(id));
            }
        }
    }
}

fn invoice_status(ui: &mut egui::Ui, pal: &theme::Palette, status: &str, lang: crate::i18n::Lang) {
    let (label, color) = match status {
        "concept" => (lang.pick("Concept", "Draft"), pal.info),
        "aangepast" => (lang.pick("Aangepast", "Changed"), pal.warning),
        _ => (lang.pick("Definitief", "Final"), pal.success),
    };
    egui::Frame::none()
        .fill(pal.soft(color))
        .rounding(999.0)
        .inner_margin(egui::Margin::symmetric(9.0, 3.0))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(10.0).family(theme::bold()).color(color));
        });
}

fn info_block(ui: &mut egui::Ui, pal: &theme::Palette, label: &str, value: &str) {
    ui.vertical(|ui| {
        theme::small_label(ui, label, pal);
        ui.label(RichText::new(value).size(13.0).family(theme::bold()).color(pal.text));
    });
}

fn right_cell(ui: &mut egui::Ui, width: f32, text: &str, pal: &theme::Palette, size: f32) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, 22.0),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            ui.label(RichText::new(text).size(size).color(pal.text));
        },
    );
}

fn total_line(ui: &mut egui::Ui, pal: &theme::Palette, label: &str, cents: i64, bold: bool) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .size(10.5)
                .color(if bold { pal.text } else { pal.muted }),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format::money(cents))
                    .size(11.0)
                    .family(theme::bold())
                    .color(pal.text),
            );
        });
    });
}
