//! Settings in clear groups: identity, rates, folders, backups, appearance.

use eframe::egui;
use egui::{RichText, Sense, Vec2};

use crate::app::{page_header, App, ToastKind};
use crate::format;
use crate::theme;

impl App {
    pub fn page_settings(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal.clone();
        let mut save = false;
        page_header(
            ui,
            &pal,
            self.lang.pick("Instellingen", "Settings"),
            self.lang.pick(
                "Deze waarden gelden voor nieuwe berekeningen en afrekeningen",
                "These values apply to new calculations and statements",
            ),
            |ui| {
                if theme::primary(ui, &pal, self.lang.pick("Opslaan", "Save")).clicked() {
                    save = true;
                }
                if theme::ghost(ui, &pal, self.lang.pick("Herstel", "Reset")).clicked() {
                    self.settings_draft = self.settings.clone();
                    self.settings_message = None;
                }
            },
        );

        if let Some(message) = &self.settings_message {
            theme::banner(&pal, pal.accent).show(ui, |ui| {
                ui.label(RichText::new(message).size(11.5).color(pal.accent_dark));
            });
            ui.add_space(12.0);
        }

        theme::card(&pal).show(ui, |ui| {
            ui.set_width(ui.available_width() - 4.0);
            section_title(
                ui,
                &pal,
                self.lang.pick("Modus", "Mode"),
                self.lang.pick(
                    "Bepaalt welke gegevens op de PDF staan",
                    "Decides which details appear on the PDF",
                ),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if theme::chip(
                    ui,
                    &pal,
                    self.lang.pick("Zakelijk", "Professional"),
                    self.settings_draft.is_professional(),
                )
                .clicked()
                {
                    self.settings_draft.app_mode = "professional".to_string();
                }
                if theme::chip(
                    ui,
                    &pal,
                    self.lang.pick("Persoonlijk", "Personal"),
                    !self.settings_draft.is_professional(),
                )
                .clicked()
                {
                    self.settings_draft.app_mode = "personal".to_string();
                }
                ui.add_space(8.0);
                ui.label(
                    RichText::new(if self.settings_draft.is_professional() {
                        self.lang.pick(
                            "Met bedrijfsgegevens, btw, IBAN en een blok met de klant op de PDF.",
                            "With company details, VAT, IBAN and a customer block on the PDF.",
                        )
                    } else {
                        self.lang.pick(
                            "Zelfde PDF-opmaak, maar zonder bedrijfsgegevens en zonder blok met de klant.",
                            "Same PDF layout, but without company details and without a customer block.",
                        )
                    })
                    .size(10.5)
                    .color(pal.muted),
                );
            });
        });
        ui.add_space(12.0);

        ui.columns(2, |columns| {
            let left = &mut columns[0];
            theme::card(&pal).show(left, |ui| {
                ui.set_width(ui.available_width() - 4.0);
                section_title(
                    ui,
                    &pal,
                    if self.settings_draft.is_professional() {
                        self.lang.pick("Bedrijfsgegevens", "Business details")
                    } else {
                        self.lang.pick("Jouw gegevens", "Your details")
                    },
                    if self.settings_draft.is_professional() {
                        self.lang.pick("Staan bovenaan elke afrekening", "Shown at the top of every statement")
                    } else {
                        self.lang.pick("Blijven buiten de PDF in persoonlijke modus", "Kept off the PDF in personal mode")
                    },
                );
                ui.add_space(8.0);
                if self.settings_draft.is_professional() {
                    theme::text_field(ui, self.lang.pick("Bedrijfsnaam", "Company name"), &mut self.settings_draft.company_name, &pal, "");
                    ui.add_space(6.0);
                    theme::text_field(ui, self.lang.pick("Adres", "Address"), &mut self.settings_draft.company_address, &pal, "");
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            theme::small_label(ui, self.lang.pick("Postcode", "Postal code"), &pal);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.settings_draft.company_postal_code)
                                    .desired_width(90.0)
                                    .margin(Vec2::new(8.0, 7.0)),
                            );
                        });
                        ui.vertical(|ui| {
                            theme::small_label(ui, self.lang.pick("Plaats", "City"), &pal);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.settings_draft.company_city)
                                    .desired_width(190.0)
                                    .margin(Vec2::new(8.0, 7.0)),
                            );
                        });
                    });
                    ui.add_space(6.0);
                    theme::text_field(ui, self.lang.pick("Land", "Country"), &mut self.settings_draft.company_country, &pal, "");
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            theme::small_label(ui, self.lang.pick("Telefoon", "Phone"), &pal);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.settings_draft.company_phone)
                                    .desired_width(140.0)
                                    .margin(Vec2::new(8.0, 7.0)),
                            );
                        });
                        ui.vertical(|ui| {
                            theme::small_label(ui, self.lang.pick("E-mail", "Email"), &pal);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.settings_draft.company_email)
                                    .desired_width(200.0)
                                    .margin(Vec2::new(8.0, 7.0)),
                            );
                        });
                    });
                    ui.add_space(6.0);
                    theme::text_field(ui, self.lang.pick("Website", "Website"), &mut self.settings_draft.company_website, &pal, "");
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            theme::small_label(ui, self.lang.pick("Btw- of KvK-nummer", "VAT or company number"), &pal);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.settings_draft.company_vat)
                                    .desired_width(170.0)
                                    .margin(Vec2::new(8.0, 7.0)),
                            );
                        });
                        ui.vertical(|ui| {
                            theme::small_label(ui, self.lang.pick("IBAN", "IBAN"), &pal);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.settings_draft.company_iban)
                                    .desired_width(190.0)
                                    .margin(Vec2::new(8.0, 7.0)),
                            );
                        });
                    });
                    ui.add_space(6.0);
                    theme::text_field(ui, self.lang.pick("BIC", "BIC"), &mut self.settings_draft.company_bic, &pal, "");
                    ui.add_space(6.0);
                    theme::text_field(ui, self.lang.pick("Voettekst op de PDF", "Footer text on the PDF"), &mut self.settings_draft.company_footer, &pal, self.lang.pick("Bijvoorbeeld: betaling binnen 14 dagen", "For example: payment within 14 days"));
                    ui.add_space(10.0);
                    theme::divider(ui, &pal);
                    ui.add_space(8.0);
                    section_title(ui, &pal, self.lang.pick("Klantgegevens", "Customer details"), self.lang.pick("Standaard klant voor nieuwe afrekeningen", "Default customer for new statements"));
                    ui.add_space(6.0);
                    super::modals::customer_form_fields(
                        ui,
                        &pal,
                        self.lang,
                        &mut self.settings_draft.customer_type,
                        &mut self.settings_draft.customer_company_name,
                        &mut self.settings_draft.customer_first_name,
                        &mut self.settings_draft.customer_last_name,
                        &mut self.settings_draft.customer_address,
                        &mut self.settings_draft.customer_postal_code,
                        &mut self.settings_draft.customer_city,
                        &mut self.settings_draft.customer_country,
                    );
                    ui.add_space(6.0);
                } else {
                    ui.add_space(10.0);
                    theme::divider(ui, &pal);
                    ui.add_space(8.0);
                    section_title(ui, &pal, self.lang.pick("Contactpersoon", "Contact person"), self.lang.pick("Standaard klantgegevens voor nieuwe afrekeningen", "Default customer details for new statements"));
                    ui.add_space(6.0);
                    theme::text_field(ui, self.lang.pick("Naam", "Name"), &mut self.settings_draft.user_name, &pal, self.lang.pick("Voor- en achternaam", "First and last name"));
                    ui.add_space(6.0);
                    theme::text_field(ui, self.lang.pick("School of klant", "School or customer"), &mut self.settings_draft.school, &pal, "");
                    ui.add_space(6.0);
                    theme::text_field(ui, self.lang.pick("Klas of afdeling", "Class or department"), &mut self.settings_draft.class_name, &pal, "");
                    ui.add_space(6.0);
                }
                theme::multiline_field(ui, self.lang.pick("Standaard toelichting", "Default note"), &mut self.settings_draft.invoice_note, &pal, 3);
            });
            left.add_space(12.0);

            theme::card(&pal).show(left, |ui| {
                ui.set_width(ui.available_width() - 4.0);
                section_title(ui, &pal, self.lang.pick("Document en printer", "Document and printer"), self.lang.pick("Nummering en standaardwaarden", "Numbering and defaults"));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        theme::small_label(ui, self.lang.pick("Documentprefix", "Document prefix"), &pal);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.settings_draft.document_prefix)
                                .desired_width(90.0)
                                .char_limit(6)
                                .margin(Vec2::new(8.0, 7.0)),
                        );
                    });
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        theme::small_label(ui, self.lang.pick("Volgend nummer", "Next number"), &pal);
                        ui.label(
                            RichText::new(format!(
                                "{}-{}-001",
                                format::normalize_prefix(&self.settings_draft.document_prefix),
                                chrono::Local::now().format("%Y")
                            ))
                            .size(12.5)
                            .color(pal.muted),
                        );
                    });
                });
                ui.add_space(6.0);
                theme::text_field(ui, self.lang.pick("Standaard printermodel", "Default printer model"), &mut self.settings_draft.default_printer_model, &pal, "Bambu Lab P1S");
            });
            left.add_space(12.0);

            theme::card(&pal).show(left, |ui| {
                ui.set_width(ui.available_width() - 4.0);
                section_title(ui, &pal, self.lang.pick("Kosten en tarieven", "Costs and rates"), self.lang.pick("Alleen aangevinkte posten tellen mee in het totaal", "Only checked items count in the total"));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(self.lang.pick("Stroomprijs", "Electricity price"))
                            .size(11.5)
                            .color(pal.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut euros = self.settings_draft.electricity_price_cents_per_kwh as f64 / 100.0;
                        if ui
                            .add(
                                egui::DragValue::new(&mut euros)
                                    .speed(0.01)
                                    .range(0.0..=100.0)
                                    .suffix(" \u{20ac}/kWh")
                                    .fixed_decimals(2),
                            )
                            .changed()
                        {
                            self.settings_draft.electricity_price_cents_per_kwh = (euros * 100.0).round() as i64;
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(self.lang.pick("Printervermogen", "Printer power"))
                            .size(11.5)
                            .color(pal.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(
                            egui::DragValue::new(&mut self.settings_draft.printer_power_watts)
                                .speed(5.0)
                                .range(0..=5000)
                                .suffix(" W"),
                        );
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(self.lang.pick("Machine-uurprijs", "Machine rate"))
                            .size(11.5)
                            .color(pal.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut euros = self.settings_draft.machine_rate_cents_per_hour as f64 / 100.0;
                        if ui
                            .add(
                                egui::DragValue::new(&mut euros)
                                    .speed(0.05)
                                    .range(0.0..=200.0)
                                    .suffix(" \u{20ac}/u")
                                    .fixed_decimals(2),
                            )
                            .changed()
                        {
                            self.settings_draft.machine_rate_cents_per_hour = (euros * 100.0).round() as i64;
                        }
                    });
                });
                ui.add_space(8.0);
                toggle_row(
                    ui,
                    &pal,
                    self.lang.pick("Elektriciteit meerekenen", "Include electricity"),
                    self.lang.pick("Verbruik op basis van printtijd en vermogen", "Use print time and power"),
                    &mut self.settings_draft.include_electricity,
                );
                toggle_row(
                    ui,
                    &pal,
                    self.lang.pick("Machinekosten meerekenen", "Include machine costs"),
                    self.lang.pick("Printtijd maal het uurloon", "Print time times the hourly rate"),
                    &mut self.settings_draft.include_machine,
                );
                toggle_row(
                    ui,
                    &pal,
                    self.lang.pick("Overige kosten meerekenen", "Include other costs"),
                    self.lang.pick("Vast bedrag per print", "Fixed amount per print"),
                    &mut self.settings_draft.include_extra,
                );
                ui.add_space(8.0);
                let sample = crate::calc::calculate(
                    &[(100.0, 2000)],
                    7200,
                    &self.settings_draft.cost_settings(),
                );
                egui::Frame::none()
                    .fill(pal.surface_alt)
                    .rounding(10.0)
                    .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                    .show(ui, |ui| {
                        theme::small_label(ui, self.lang.pick("Voorbeeld", "Example"), &pal);
                        ui.label(
                            RichText::new(self.lang.pick(
                                "100 g PLA van 20,00 euro per kg, 2 uur printen",
                                "100 g PLA at 20.00 euro per kg, 2 hours of printing",
                            ))
                            .size(10.5)
                            .color(pal.muted),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{} {}  \u{00b7}  {} {}",
                                self.lang.pick("Totaal", "Total"),
                                format::money(sample.total_cents),
                                self.lang.pick("waarvan stroom", "of which power"),
                                format::money(sample.energy_cents)
                            ))
                            .size(11.0)
                            .family(theme::bold())
                            .color(pal.text),
                        );
                    });
            });

            let right = &mut columns[1];
            theme::card(&pal).show(right, |ui| {
                ui.set_width(ui.available_width() - 4.0);
                section_title(ui, &pal, self.lang.pick("Mappen", "Folders"), self.lang.pick("Waar bestanden binnenkomen en worden bewaard", "Where files arrive and are stored"));
                ui.add_space(8.0);
                folder_row(ui, &pal, self.lang.pick("Inkomende map", "Incoming folder"), &mut self.settings_draft.import_folder);
                folder_row(ui, &pal, self.lang.pick("PDF-export", "PDF export"), &mut self.settings_draft.export_folder);
                folder_row(ui, &pal, self.lang.pick("Back-ups", "Backups"), &mut self.settings_draft.backup_folder);
                ui.add_space(4.0);
                toggle_row(
                    ui,
                    &pal,
                    self.lang.pick("Automatisch importeren", "Automatic import"),
                    self.lang.pick("Nieuwe 3MF-bestanden direct verwerken", "Process new 3MF files at once"),
                    &mut self.settings_draft.auto_import,
                );
            });
            right.add_space(12.0);

            theme::card(&pal).show(right, |ui| {
                ui.set_width(ui.available_width() - 4.0);
                section_title(ui, &pal, self.lang.pick("Back-up", "Backup"), self.lang.pick("Houd de database veilig", "Keep the database safe"));
                ui.add_space(8.0);
                toggle_row(
                    ui,
                    &pal,
                    self.lang.pick("Automatische back-up", "Automatic backup"),
                    self.lang.pick("Een kopie op een vast interval", "A copy at a fixed interval"),
                    &mut self.settings_draft.auto_backup,
                );
                ui.horizontal(|ui| {
                    ui.label(RichText::new(self.lang.pick("Interval in uren", "Interval in hours")).size(11.5).color(pal.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(egui::DragValue::new(&mut self.settings_draft.backup_interval_hours).range(1..=720));
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(self.lang.pick("Bewaar laatste", "Keep last")).size(11.5).color(pal.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(egui::DragValue::new(&mut self.settings_draft.backup_retention).range(1..=200).suffix(self.lang.pick(" stuks", " files")));
                    });
                });
                ui.add_space(6.0);
                if theme::secondary_small(ui, &pal, self.lang.pick("Nu een back-up maken", "Create a backup now")).clicked() {
                    self.backup_now();
                }
            });
            right.add_space(12.0);

            theme::card(&pal).show(right, |ui| {
                ui.set_width(ui.available_width() - 4.0);
                section_title(ui, &pal, self.lang.pick("Weergave", "Appearance"), self.lang.pick("Taal en accentkleur van de app", "Language and accent colour of the app"));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(self.lang.pick("Taal", "Language")).size(11.5).color(pal.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("language")
                            .selected_text(self.lang.name())
                            .width(150.0)
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(self.settings_draft.ui_language == "nl", "Nederlands")
                                    .clicked()
                                {
                                    self.settings_draft.ui_language = "nl".to_string();
                                }
                                if ui
                                    .selectable_label(self.settings_draft.ui_language == "en", "English")
                                    .clicked()
                                {
                                    self.settings_draft.ui_language = "en".to_string();
                                }
                            });
                    });
                });
                ui.add_space(4.0);
                let mut dark = self.settings_draft.dark_mode();
                toggle_row(
                    ui,
                    &pal,
                    self.lang.pick("Donker thema", "Dark mode"),
                    self.lang.pick("Een donkere interface voor 's avonds", "A dark interface for the evening"),
                    &mut dark,
                );
                if dark != self.settings_draft.dark_mode() {
                    self.settings_draft.ui_theme = if dark { "dark" } else { "light" }.to_string();
                }
                ui.add_space(4.0);
                ui.label(RichText::new(self.lang.pick("Accentkleur", "Accent colour")).size(11.5).color(pal.text));
                ui.horizontal(|ui| {
                    for (hex, name) in theme::ACCENT_OPTIONS {
                        let color = theme::parse_hex(hex);
                        let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                        ui.painter().circle_filled(rect.center(), 12.0, color);
                        if self.settings_draft.ui_accent.eq_ignore_ascii_case(hex) {
                            ui.painter().circle_stroke(
                                rect.center(),
                                14.5,
                                egui::Stroke::new(2.0, pal.text),
                            );
                        }
                        if response.clicked() {
                            self.settings_draft.ui_accent = hex.to_string();
                        }
                        response.on_hover_text(name);
                    }
                });
            });
            right.add_space(12.0);

            theme::card(&pal).show(right, |ui| {
                ui.set_width(ui.available_width() - 4.0);
                section_title(ui, &pal, self.lang.pick("Onderhoud", "Maintenance"), self.lang.pick("Controleer of herbereken de administratie", "Check or recalculate the administration"));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if theme::secondary_small(ui, &pal, self.lang.pick("Open datamap", "Open data folder")).clicked() {
                        crate::app::open_in_explorer(&self.paths.base);
                    }
                    if theme::secondary_small(ui, &pal, self.lang.pick("Open PDF-map", "Open PDF folder")).clicked() {
                        let folder = std::path::PathBuf::from(&self.settings.export_folder);
                        crate::app::open_in_explorer(&folder);
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if theme::secondary_small(ui, &pal, self.lang.pick("Herbereken open prints", "Recalculate open prints")).clicked() {
                        let count = self.recalculate_open_prints();
                        self.reload();
                        self.toast(
                            format!(
                                "{count} {}",
                                if count == 1 {
                                    self.lang.pick("print herberekend", "print recalculated")
                                } else {
                                    self.lang.pick("prints herberekend", "prints recalculated")
                                }
                            ),
                            ToastKind::Success,
                        );
                    }
                    if theme::secondary_small(ui, &pal, self.lang.pick("Controleer database", "Check database")).clicked() {
                        self.integrity = Some(self.db.integrity_check());
                    }
                });
                if let Some((ok, message)) = &self.integrity {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(message)
                            .size(10.5)
                            .color(if *ok { pal.success } else { pal.danger }),
                    );
                }
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!(
                        "{}  \u{00b7}  {}",
                        self.paths.db_file().display(),
                        format::human_size(self.db.size_bytes())
                    ))
                    .size(9.5)
                    .color(pal.muted),
                );
            });
        });

        ui.add_space(16.0);
        ui.horizontal(|ui| {
            if theme::primary(ui, &pal, self.lang.pick("Instellingen opslaan", "Save settings")).clicked() {
                save = true;
            }
            ui.label(
                RichText::new(self.lang.pick(
                    "Na opslaan worden open prints opnieuw berekend met de nieuwe tarieven.",
                    "After saving, open prints are recalculated with the new rates.",
                ))
                .size(10.5)
                .color(pal.muted),
            );
        });

        if save {
            self.save_settings();
        }
    }
}

fn section_title(ui: &mut egui::Ui, pal: &theme::Palette, title: &str, subtitle: &str) {
    ui.label(
        RichText::new(title)
            .size(14.0)
            .family(theme::bold())
            .color(pal.text),
    );
    ui.label(RichText::new(subtitle).size(10.0).color(pal.muted));
}

fn toggle_row(ui: &mut egui::Ui, pal: &theme::Palette, title: &str, subtitle: &str, value: &mut bool) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(title).size(11.5).color(pal.text));
            ui.label(RichText::new(subtitle).size(9.8).color(pal.muted));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(egui::Checkbox::without_text(value));
        });
    });
}

fn folder_row(ui: &mut egui::Ui, pal: &theme::Palette, label: &str, value: &mut String) {
    theme::small_label(ui, label, pal);
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(value)
                .desired_width(ui.available_width() - 42.0)
                .margin(Vec2::new(8.0, 6.0)),
        );
        if theme::secondary_small(ui, pal, "...").clicked() {
            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                *value = folder.display().to_string();
            }
        }
    });
    ui.add_space(4.0);
}
