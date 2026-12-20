//! Settings in clear groups: identity, rates, folders, backups, appearance.
//! The two columns reflow to one column on a narrow window and every card
//! keeps its content exactly as wide as the card allows.

use eframe::egui;
use egui::{RichText, Sense, Vec2};

use crate::app::{page_header, App, ConfirmAction, ToastKind};
use crate::format;
use crate::i18n::Lang;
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

        let full_width = ui.available_width();
        let mode_inner = theme::card_content_width(full_width);
        theme::card(&pal).show(ui, |ui| {
            theme::constrain_width(ui, mode_inner);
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
            ui.horizontal_wrapped(|ui| {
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
            });
            ui.add_space(6.0);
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
        ui.add_space(12.0);

        let gap = 16.0;
        let two_columns = full_width >= 900.0;
        if two_columns {
            let column_w = ((full_width - gap) / 2.0).floor();
            let inner_w = theme::card_content_width(column_w);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.allocate_ui_with_layout(
                    Vec2::new(column_w, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        theme::constrain_width(ui, column_w);
                        settings_left(self, ui, &pal, self.lang, inner_w);
                    },
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(column_w, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        theme::constrain_width(ui, column_w);
                        settings_right(self, ui, &pal, self.lang, inner_w);
                    },
                );
            });
        } else {
            let inner_w = theme::card_content_width(full_width);
            settings_left(self, ui, &pal, self.lang, inner_w);
            ui.add_space(12.0);
            settings_right(self, ui, &pal, self.lang, inner_w);
        }

        ui.add_space(16.0);
        if theme::primary(ui, &pal, self.lang.pick("Instellingen opslaan", "Save settings")).clicked() {
            save = true;
        }
        ui.add_space(4.0);
        ui.label(
            RichText::new(self.lang.pick(
                "Na opslaan worden open prints opnieuw berekend met de nieuwe tarieven.",
                "After saving, open prints are recalculated with the new rates.",
            ))
            .size(10.5)
            .color(pal.muted),
        );

        if save {
            self.save_settings();
        }
    }
}

fn settings_left(app: &mut App, ui: &mut egui::Ui, pal: &theme::Palette, lang: Lang, inner_w: f32) {
    theme::card(pal).show(ui, |ui| {
        theme::constrain_width(ui, inner_w);
        section_title(
            ui,
            pal,
            if app.settings_draft.is_professional() {
                lang.pick("Bedrijfsgegevens", "Business details")
            } else {
                lang.pick("Jouw gegevens", "Your details")
            },
            if app.settings_draft.is_professional() {
                lang.pick("Staan bovenaan elke afrekening", "Shown at the top of every statement")
            } else {
                lang.pick("Blijven buiten de PDF in persoonlijke modus", "Kept off the PDF in personal mode")
            },
        );
        ui.add_space(8.0);
        if app.settings_draft.is_professional() {
            theme::text_field(ui, lang.pick("Bedrijfsnaam", "Company name"), &mut app.settings_draft.company_name, pal, "");
            ui.add_space(6.0);
            theme::text_field(ui, lang.pick("Adres", "Address"), &mut app.settings_draft.company_address, pal, "");
            ui.add_space(6.0);
            theme::field_row(
                ui,
                pal,
                &mut [
                    (lang.pick("Postcode", "Postal code"), &mut app.settings_draft.company_postal_code, "", 1.0),
                    (lang.pick("Plaats", "City"), &mut app.settings_draft.company_city, "", 2.0),
                ],
            );
            ui.add_space(6.0);
            theme::text_field(ui, lang.pick("Land", "Country"), &mut app.settings_draft.company_country, pal, "");
            ui.add_space(6.0);
            theme::field_row(
                ui,
                pal,
                &mut [
                    (lang.pick("Telefoon", "Phone"), &mut app.settings_draft.company_phone, "", 1.0),
                    (lang.pick("E-mail", "Email"), &mut app.settings_draft.company_email, "", 1.4),
                ],
            );
            ui.add_space(6.0);
            theme::text_field(ui, lang.pick("Website", "Website"), &mut app.settings_draft.company_website, pal, "");
            ui.add_space(6.0);
            theme::field_row(
                ui,
                pal,
                &mut [
                    (lang.pick("Btw- of KvK-nummer", "VAT or company number"), &mut app.settings_draft.company_vat, "", 1.0),
                    (lang.pick("IBAN", "IBAN"), &mut app.settings_draft.company_iban, "", 1.3),
                ],
            );
            ui.add_space(6.0);
            theme::text_field(ui, lang.pick("BIC", "BIC"), &mut app.settings_draft.company_bic, pal, "");
            ui.add_space(6.0);
            theme::text_field(
                ui,
                lang.pick("Voettekst op de PDF", "Footer text on the PDF"),
                &mut app.settings_draft.company_footer,
                pal,
                lang.pick("Bijvoorbeeld: betaling binnen 14 dagen", "For example: payment within 14 days"),
            );
            ui.add_space(10.0);
            theme::divider(ui, pal);
            ui.add_space(8.0);
            section_title(
                ui,
                pal,
                lang.pick("Klantgegevens", "Customer details"),
                lang.pick("Standaard klant voor nieuwe afrekeningen", "Default customer for new statements"),
            );
            ui.add_space(6.0);
            super::modals::customer_form_fields(
                ui,
                pal,
                lang,
                &mut app.settings_draft.customer_type,
                &mut app.settings_draft.customer_company_name,
                &mut app.settings_draft.customer_first_name,
                &mut app.settings_draft.customer_last_name,
                &mut app.settings_draft.customer_address,
                &mut app.settings_draft.customer_postal_code,
                &mut app.settings_draft.customer_city,
                &mut app.settings_draft.customer_country,
            );
            ui.add_space(6.0);
        } else {
            ui.add_space(10.0);
            theme::divider(ui, pal);
            ui.add_space(8.0);
            section_title(
                ui,
                pal,
                lang.pick("Contactpersoon", "Contact person"),
                lang.pick("Standaard klantgegevens voor nieuwe afrekeningen", "Default customer details for new statements"),
            );
            ui.add_space(6.0);
            theme::text_field(
                ui,
                lang.pick("Naam", "Name"),
                &mut app.settings_draft.user_name,
                pal,
                lang.pick("Voor- en achternaam", "First and last name"),
            );
            ui.add_space(6.0);
            theme::text_field(ui, lang.pick("School of klant", "School or customer"), &mut app.settings_draft.school, pal, "");
            ui.add_space(6.0);
            theme::text_field(ui, lang.pick("Klas of afdeling", "Class or department"), &mut app.settings_draft.class_name, pal, "");
            ui.add_space(6.0);
        }
        theme::multiline_field(ui, lang.pick("Standaard toelichting", "Default note"), &mut app.settings_draft.invoice_note, pal, 3);
    });
    ui.add_space(12.0);

    theme::card(pal).show(ui, |ui| {
        theme::constrain_width(ui, inner_w);
        section_title(
            ui,
            pal,
            lang.pick("Document en printer", "Document and printer"),
            lang.pick("Nummering en standaardwaarden", "Numbering and defaults"),
        );
        ui.add_space(8.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                theme::small_label(ui, lang.pick("Documentprefix", "Document prefix"), pal);
                ui.add(
                    egui::TextEdit::singleline(&mut app.settings_draft.document_prefix)
                        .desired_width(90.0)
                        .char_limit(6)
                        .margin(Vec2::new(8.0, 7.0)),
                );
            });
            ui.add_space(14.0);
            ui.vertical(|ui| {
                theme::small_label(ui, lang.pick("Volgend nummer", "Next number"), pal);
                ui.label(
                    RichText::new(format!(
                        "{}-{}-001",
                        format::normalize_prefix(&app.settings_draft.document_prefix),
                        chrono::Local::now().format("%Y")
                    ))
                    .size(12.5)
                    .color(pal.muted),
                );
            });
        });
        ui.add_space(6.0);
        theme::text_field(
            ui,
            lang.pick("Standaard printermodel", "Default printer model"),
            &mut app.settings_draft.default_printer_model,
            pal,
            "Bambu Lab P1S",
        );
    });
    ui.add_space(12.0);

    theme::card(pal).show(ui, |ui| {
        theme::constrain_width(ui, inner_w);
        section_title(
            ui,
            pal,
            lang.pick("Kosten en tarieven", "Costs and rates"),
            lang.pick("Alleen aangevinkte posten tellen mee in het totaal", "Only checked items count in the total"),
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(lang.pick("Stroomprijs", "Electricity price"))
                    .size(11.5)
                    .color(pal.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut euros = app.settings_draft.electricity_price_cents_per_kwh as f64 / 100.0;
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
                    app.settings_draft.electricity_price_cents_per_kwh = (euros * 100.0).round() as i64;
                }
            });
        });
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(lang.pick("Printervermogen", "Printer power"))
                    .size(11.5)
                    .color(pal.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(
                    egui::DragValue::new(&mut app.settings_draft.printer_power_watts)
                        .speed(5.0)
                        .range(0..=5000)
                        .suffix(" W"),
                );
            });
        });
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(lang.pick("Machine-uurprijs", "Machine rate"))
                    .size(11.5)
                    .color(pal.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut euros = app.settings_draft.machine_rate_cents_per_hour as f64 / 100.0;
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
                    app.settings_draft.machine_rate_cents_per_hour = (euros * 100.0).round() as i64;
                }
            });
        });
        ui.add_space(8.0);
        toggle_row(
            ui,
            pal,
            lang.pick("Elektriciteit meerekenen", "Include electricity"),
            lang.pick("Verbruik op basis van printtijd en vermogen", "Use print time and power"),
            &mut app.settings_draft.include_electricity,
        );
        toggle_row(
            ui,
            pal,
            lang.pick("Machinekosten meerekenen", "Include machine costs"),
            lang.pick("Printtijd maal het uurloon", "Print time times the hourly rate"),
            &mut app.settings_draft.include_machine,
        );
        toggle_row(
            ui,
            pal,
            lang.pick("Overige kosten meerekenen", "Include other costs"),
            lang.pick("Vast bedrag per print", "Fixed amount per print"),
            &mut app.settings_draft.include_extra,
        );
        ui.add_space(8.0);
        let sample = crate::calc::calculate(
            &[(100.0, 2000)],
            7200,
            &app.settings_draft.cost_settings(),
        );
        egui::Frame::none()
            .fill(pal.surface_alt)
            .rounding(10.0)
            .inner_margin(egui::Margin::symmetric(12.0, 10.0))
            .show(ui, |ui| {
                theme::constrain_width(ui, (inner_w - 24.0).max(120.0));
                theme::small_label(ui, lang.pick("Voorbeeld", "Example"), pal);
                ui.label(
                    RichText::new(lang.pick(
                        "100 g PLA van 20,00 euro per kg, 2 uur printen",
                        "100 g PLA at 20.00 euro per kg, 2 hours of printing",
                    ))
                    .size(10.5)
                    .color(pal.muted),
                );
                ui.label(
                    RichText::new(format!(
                        "{} {}  \u{00b7}  {} {}",
                        lang.pick("Totaal", "Total"),
                        format::money(sample.total_cents),
                        lang.pick("waarvan stroom", "of which power"),
                        format::money(sample.energy_cents)
                    ))
                    .size(11.0)
                    .family(theme::bold())
                    .color(pal.text),
                );
            });
    });
}

fn settings_right(app: &mut App, ui: &mut egui::Ui, pal: &theme::Palette, lang: Lang, inner_w: f32) {
    theme::card(pal).show(ui, |ui| {
        theme::constrain_width(ui, inner_w);
        section_title(
            ui,
            pal,
            lang.pick("Mappen", "Folders"),
            lang.pick("Waar bestanden binnenkomen en worden bewaard", "Where files arrive and are stored"),
        );
        ui.add_space(8.0);
        folder_row(ui, pal, lang.pick("Inkomende map", "Incoming folder"), &mut app.settings_draft.import_folder);
        folder_row(ui, pal, lang.pick("PDF-export", "PDF export"), &mut app.settings_draft.export_folder);
        folder_row(ui, pal, lang.pick("Back-ups", "Backups"), &mut app.settings_draft.backup_folder);
        ui.add_space(4.0);
        toggle_row(
            ui,
            pal,
            lang.pick("Automatisch importeren", "Automatic import"),
            lang.pick("Nieuwe 3MF-bestanden direct verwerken", "Process new 3MF files at once"),
            &mut app.settings_draft.auto_import,
        );
    });
    ui.add_space(12.0);

    theme::card(pal).show(ui, |ui| {
        theme::constrain_width(ui, inner_w);
        section_title(
            ui,
            pal,
            lang.pick("Back-up", "Backup"),
            lang.pick("Houd de database veilig", "Keep the database safe"),
        );
        ui.add_space(8.0);
        toggle_row(
            ui,
            pal,
            lang.pick("Automatische back-up", "Automatic backup"),
            lang.pick("Een kopie op een vast interval", "A copy at a fixed interval"),
            &mut app.settings_draft.auto_backup,
        );
        ui.horizontal(|ui| {
            ui.label(RichText::new(lang.pick("Interval in uren", "Interval in hours")).size(11.5).color(pal.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(egui::DragValue::new(&mut app.settings_draft.backup_interval_hours).range(1..=720));
            });
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new(lang.pick("Bewaar laatste", "Keep last")).size(11.5).color(pal.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(egui::DragValue::new(&mut app.settings_draft.backup_retention).range(1..=200).suffix(lang.pick(" stuks", " files")));
            });
        });
        ui.add_space(6.0);
        if theme::secondary_small(ui, pal, lang.pick("Nu een back-up maken", "Create a backup now")).clicked() {
            app.backup_now();
        }
    });
    ui.add_space(12.0);

    theme::card(pal).show(ui, |ui| {
        theme::constrain_width(ui, inner_w);
        section_title(
            ui,
            pal,
            lang.pick("Weergave", "Appearance"),
            lang.pick("Taal en accentkleur van de app", "Language and accent colour of the app"),
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(lang.pick("Taal", "Language")).size(11.5).color(pal.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                egui::ComboBox::from_id_salt("language")
                    .selected_text(Lang::from_code(&app.settings_draft.ui_language).name())
                    .width(150.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(app.settings_draft.ui_language == "nl", "Nederlands")
                            .clicked()
                        {
                            app.settings_draft.ui_language = "nl".to_string();
                        }
                        if ui
                            .selectable_label(app.settings_draft.ui_language == "en", "English")
                            .clicked()
                        {
                            app.settings_draft.ui_language = "en".to_string();
                        }
                    });
            });
        });
        ui.add_space(4.0);
        let mut dark = app.settings_draft.dark_mode();
        toggle_row(
            ui,
            pal,
            lang.pick("Donker thema", "Dark mode"),
            lang.pick("Een donkere interface voor 's avonds", "A dark interface for the evening"),
            &mut dark,
        );
        if dark != app.settings_draft.dark_mode() {
            app.settings_draft.ui_theme = if dark { "dark" } else { "light" }.to_string();
        }
        ui.add_space(4.0);
        ui.label(RichText::new(lang.pick("Accentkleur", "Accent colour")).size(11.5).color(pal.text));
        ui.horizontal_wrapped(|ui| {
            for (hex, name) in theme::ACCENT_OPTIONS {
                let color = theme::parse_hex(hex);
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                ui.painter().circle_filled(rect.center(), 12.0, color);
                if app.settings_draft.ui_accent.eq_ignore_ascii_case(hex) {
                    ui.painter().circle_stroke(
                        rect.center(),
                        14.5,
                        egui::Stroke::new(2.0, pal.text),
                    );
                }
                if response.clicked() {
                    app.settings_draft.ui_accent = hex.to_string();
                }
                response.on_hover_text(name);
            }
        });
    });
    ui.add_space(12.0);

    theme::card(pal).show(ui, |ui| {
        theme::constrain_width(ui, inner_w);
        section_title(
            ui,
            pal,
            lang.pick("Onderhoud", "Maintenance"),
            lang.pick("Controleer of herbereken de administratie", "Check or recalculate the administration"),
        );
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if theme::secondary_small(ui, pal, lang.pick("Open datamap", "Open data folder")).clicked() {
                crate::app::open_in_explorer(&app.paths.base);
            }
            if theme::secondary_small(ui, pal, lang.pick("Open PDF-map", "Open PDF folder")).clicked() {
                let folder = std::path::PathBuf::from(&app.settings.export_folder);
                crate::app::open_in_explorer(&folder);
            }
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if theme::secondary_small(ui, pal, lang.pick("Herbereken open prints", "Recalculate open prints")).clicked() {
                let count = app.recalculate_open_prints();
                app.reload();
                app.toast(
                    format!(
                        "{count} {}",
                        if count == 1 {
                            lang.pick("print herberekend", "print recalculated")
                        } else {
                            lang.pick("prints herberekend", "prints recalculated")
                        }
                    ),
                    ToastKind::Success,
                );
            }
            if theme::secondary_small(ui, pal, lang.pick("Controleer database", "Check database")).clicked() {
                app.integrity = Some(app.db.integrity_check());
            }
        });
        if let Some((ok, message)) = &app.integrity {
            ui.add_space(6.0);
            ui.add(
                egui::Label::new(
                    RichText::new(message)
                        .size(10.5)
                        .color(if *ok { pal.success } else { pal.danger }),
                )
                .wrap(),
            );
        }
        ui.add_space(6.0);
        ui.add(
            egui::Label::new(
                RichText::new(format!(
                    "{}  \u{00b7}  {}",
                    app.paths.db_file().display(),
                    format::human_size(app.db.size_bytes())
                ))
                .size(9.5)
                .color(pal.muted),
            )
            .wrap(),
        );
        ui.add_space(10.0);
        theme::divider(ui, pal);
        ui.add_space(8.0);
        section_title(
            ui,
            pal,
            lang.pick("Reset database", "Reset database"),
            lang.pick(
                "Verwijder alle gegevens en zet de instellingen terug",
                "Delete all data and reset the settings",
            ),
        );
        ui.add_space(6.0);
        ui.add(
            egui::Label::new(
                RichText::new(lang.pick(
                    "Prints, projecten, filamenten, afrekeningen en instellingen worden gewist. PDF-bestanden en back-ups op schijf blijven staan.",
                    "Prints, projects, filaments, statements and settings are deleted. PDF files and backups on disk stay in place.",
                ))
                .size(10.0)
                .color(pal.muted),
            )
            .wrap(),
        );
        ui.add_space(6.0);
        if theme::danger(ui, pal, lang.pick("Reset database", "Reset database")).clicked() {
            app.settings_message = None;
            app.confirm = Some(ConfirmAction::ResetDatabase);
        }
    });
    ui.add_space(12.0);

    theme::card(pal).show(ui, |ui| {
        theme::constrain_width(ui, inner_w);
        section_title(
            ui,
            pal,
            lang.pick("Over PrintBill", "About PrintBill"),
            lang.pick("Versie en updates", "Version and updates"),
        );
        ui.add_space(8.0);
        ui.label(
            RichText::new(format!(
                "{} {}",
                lang.pick("Huidige versie:", "Current version:"),
                crate::paths::APP_VERSION
            ))
            .size(11.5)
            .color(pal.text),
        );
        ui.add_space(6.0);
        ui.label(
            RichText::new(lang.pick(
                "PrintBill controleert bij het opstarten via GitHub Releases of er een nieuwe versie is. Een update wordt alleen gedownload als je daar zelf toestemming voor geeft.",
                "PrintBill checks GitHub Releases at startup for a new version. An update is only downloaded when you approve it.",
            ))
            .size(10.0)
            .color(pal.muted),
        );
        ui.add_space(8.0);
        let busy = app.updater.checking || app.updater.downloading;
        let can_update = app.updater.info.is_some() && !busy;
        let mut check_now = false;
        let mut download_now = false;
        ui.horizontal_wrapped(|ui| {
            let check_label = if app.updater.checking {
                lang.pick("Controleren...", "Checking...")
            } else {
                lang.pick("Controleren op updates", "Check for updates")
            };
            let response = ui.add_enabled(
                !busy,
                egui::Button::new(RichText::new(check_label).size(12.0).color(pal.text))
                    .fill(pal.surface)
                    .rounding(8.0)
                    .stroke(egui::Stroke::new(1.0, pal.border))
                    .min_size(Vec2::new(0.0, 27.0)),
            );
            if response.clicked() {
                check_now = true;
            }
            if can_update
                && theme::secondary_small(ui, pal, lang.pick("Nu updaten", "Update now")).clicked()
            {
                download_now = true;
            }
        });
        if check_now {
            app.start_update_check(true);
        }
        if download_now {
            app.start_update_download();
        }
        ui.add_space(6.0);
        let (status, kind) = app.updater.status_line(lang);
        ui.add(
            egui::Label::new(
                RichText::new(status)
                    .size(10.5)
                    .color(kind.color(pal)),
            )
            .wrap(),
        );
        if let Some(outcome) = &app.updater.outcome {
            if let crate::updater::CheckOutcome::Failed(error) = outcome {
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "{} {}",
                            lang.pick("Details:", "Details:"),
                            error.detail
                        ))
                        .size(9.5)
                        .color(pal.muted),
                    )
                    .wrap(),
                );
            }
        }
    });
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
    let width = ui.available_width().max(80.0);
    ui.allocate_ui_with_layout(
        Vec2::new(width, 0.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            theme::constrain_width(ui, width);
            ui.vertical(|ui| {
                ui.label(RichText::new(title).size(11.5).color(pal.text));
                ui.label(RichText::new(subtitle).size(9.8).color(pal.muted));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(egui::Checkbox::without_text(value));
            });
        },
    );
}

fn folder_row(ui: &mut egui::Ui, pal: &theme::Palette, label: &str, value: &mut String) {
    theme::small_label(ui, label, pal);
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if theme::secondary_small(ui, pal, "...").clicked() {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    *value = folder.display().to_string();
                }
            }
            ui.add(
                egui::TextEdit::singleline(value)
                    .desired_width(ui.available_width().max(60.0))
                    .margin(Vec2::new(8.0, 6.0)),
            );
        });
    });
    ui.add_space(4.0);
}
