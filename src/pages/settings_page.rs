//! Categorised settings: General, Printer, Filament, PDF/statements and
//! About PrintBill with the existing Update Center.

use eframe::egui;
use egui::{Color32, RichText, Sense, Vec2};

use crate::app::{page_header, App, ConfirmAction, Page, ToastKind};
use crate::format;
use crate::i18n::Lang;
use crate::theme;
use crate::updater::CheckOutcome;

const CATEGORIES: usize = 5;

impl App {
    pub fn page_settings(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal.clone();
        let mut save = false;
        page_header(
            ui,
            &pal,
            self.lang.pick("Instellingen", "Settings"),
            self.lang.pick(
                "Kies een categorie en pas alleen de instellingen aan die je nodig hebt",
                "Choose a category and change only the settings you need",
            ),
            |ui| {
                if self.settings_category != 4 {
                    if theme::ghost(ui, &pal, self.lang.pick("Herstel wijzigingen", "Reset changes")).clicked() {
                        self.settings_draft = self.settings.clone();
                        self.settings_message = None;
                    }
                    if theme::primary(ui, &pal, self.lang.pick("Opslaan", "Save")).clicked() {
                        save = true;
                    }
                }
            },
        );

        if let Some(message) = &self.settings_message {
            theme::banner(&pal, pal.accent).show(ui, |ui| {
                ui.label(RichText::new(message).size(12.0).color(pal.accent_dark));
            });
            ui.add_space(12.0);
        }

        if self.settings_category >= CATEGORIES {
            self.settings_category = 0;
        }
        let mut chosen = self.settings_category;
        let lang = self.lang;
        let full = ui.available_width();
        let content_w = full.min(1120.0);
        let stacked = content_w < 800.0;

        if stacked {
            category_tabs(ui, &pal, content_w, lang, &mut chosen);
            if chosen != self.settings_category {
                self.settings_category = chosen;
            }
            ui.add_space(12.0);
            settings_panel(self, ui, &pal, lang, content_w, &mut save);
        } else {
            let nav_w = 232.0;
            let gap = 20.0;
            let right_w = (content_w - nav_w - gap).max(280.0);
            ui.allocate_ui_with_layout(
                Vec2::new(content_w, 0.0),
                egui::Layout::left_to_right(egui::Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    ui.allocate_ui_with_layout(
                        Vec2::new(nav_w, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            theme::constrain_width(ui, nav_w);
                            category_rail(ui, &pal, nav_w, lang, &mut chosen);
                        },
                    );
                    ui.allocate_ui_with_layout(
                        Vec2::new(right_w, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            theme::constrain_width(ui, right_w);
                            if chosen != self.settings_category {
                                self.settings_category = chosen;
                            }
                            settings_panel(self, ui, &pal, lang, right_w, &mut save);
                        },
                    );
                },
            );
        }

        if save {
            self.save_settings();
        }
    }
}

fn category_labels() -> [(&'static str, &'static str, &'static str, &'static str); CATEGORIES] {
    [
        (
            "Algemeen",
            "General",
            "Mappen, back-up en weergave",
            "Folders, backup and appearance",
        ),
        (
            "Printer",
            "Printer",
            "Model, tarieven en kostenposten",
            "Model, rates and cost items",
        ),
        (
            "Filament",
            "Filament",
            "Prijzen, kleur en voorraad",
            "Prices, colour and stock",
        ),
        (
            "PDF / Facturen",
            "PDF / Statements",
            "Modus, gegevens en nummering",
            "Mode, details and numbering",
        ),
        (
            "Over PrintBill",
            "About PrintBill",
            "Versie en updatecentrum",
            "Version and Update Center",
        ),
    ]
}

fn category_rail(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    nav_w: f32,
    lang: Lang,
    chosen: &mut usize,
) {
    egui::Frame::none()
        .fill(pal.surface)
        .rounding(12.0)
        .stroke(egui::Stroke::new(1.0, pal.border))
        .inner_margin(egui::Margin::same(8.0))
        .show(ui, |ui| {
            let inner = (nav_w - 18.0).max(120.0);
            theme::constrain_width(ui, inner);
            for (index, (nl, en, nl_sub, en_sub)) in category_labels().into_iter().enumerate() {
                let active = *chosen == index;
                let row = egui::Frame::none()
                    .fill(if active { pal.ink } else { Color32::TRANSPARENT })
                    .rounding(8.0)
                    .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                    .show(ui, |ui| {
                        theme::constrain_width(ui, (inner - 24.0).max(100.0));
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(lang.pick(nl, en))
                                        .size(13.2)
                                        .family(theme::bold())
                                        .color(if active { pal.sidebar_text } else { pal.text }),
                                );
                                ui.label(
                                    RichText::new(lang.pick(nl_sub, en_sub))
                                        .size(10.5)
                                        .color(if active { pal.sidebar_muted } else { pal.muted }),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                                theme::draw_icon(
                                    ui.painter(),
                                    rect.center(),
                                    theme::Icon::ChevronRight,
                                    if active { pal.brand_cyan } else { pal.muted },
                                );
                            });
                        });
                    })
                    .response
                    .interact(Sense::click());
                if row.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    if !active {
                        ui.painter().rect_stroke(
                            row.rect,
                            8.0,
                            egui::Stroke::new(1.0, theme::alpha(pal.accent, 100)),
                        );
                    }
                }
                if row.clicked() {
                    *chosen = index;
                }
                if index + 1 < CATEGORIES {
                    ui.add_space(2.0);
                }
            }
        });
}

fn category_tabs(ui: &mut egui::Ui, pal: &theme::Palette, width: f32, lang: Lang, chosen: &mut usize) {
    egui::Frame::none()
        .fill(pal.surface)
        .rounding(10.0)
        .stroke(egui::Stroke::new(1.0, pal.border))
        .inner_margin(egui::Margin::same(6.0))
        .show(ui, |ui| {
            theme::constrain_width(ui, (width - 14.0).max(120.0));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                for (index, (nl, en, _, _)) in category_labels().into_iter().enumerate() {
                    let active = *chosen == index;
                    let button = egui::Button::new(
                        RichText::new(lang.pick(nl, en))
                        .size(12.2)
                        .family(if active { theme::bold() } else { egui::FontFamily::Proportional })
                        .color(if active { pal.sidebar_text } else { pal.muted }),
                    )
                    .fill(if active { pal.ink } else { Color32::TRANSPARENT })
                    .stroke(egui::Stroke::NONE)
                    .rounding(7.0)
                    .min_size(Vec2::new(0.0, 32.0));
                    if ui.add(button).clicked() {
                        *chosen = index;
                    }
                }
            });
        });
}

fn settings_panel(
    app: &mut App,
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    lang: Lang,
    width: f32,
    save: &mut bool,
) {
    let inner_w = theme::card_content_width(width);
    theme::constrain_width(ui, width);
    match app.settings_category {
        0 => settings_general(app, ui, pal, lang, inner_w),
        1 => settings_printer(app, ui, pal, lang, inner_w),
        2 => settings_filament(app, ui, pal, lang, inner_w),
        3 => settings_pdf(app, ui, pal, lang, inner_w),
        _ => settings_about(app, ui, pal, lang, inner_w, save),
    }

    if app.settings_category != 4 {
        ui.add_space(12.0);
        if theme::secondary(
            ui,
            pal,
            lang.pick("Instellingen opslaan", "Save settings"),
        )
        .clicked()
        {
            *save = true;
        }
        ui.add_space(4.0);
        ui.add(
            egui::Label::new(
                RichText::new(lang.pick(
                    "Bestaande prints behouden hun berekende kosten. Nieuwe prints gebruiken de nieuwe tarieven; alleen via Onderhoud kun je open prints handmatig herberekenen.",
                    "Existing prints keep their calculated costs. New prints use the new rates; only under Maintenance can you manually recalculate open prints.",
                ))
                .size(11.0)
                .color(pal.muted),
            )
            .wrap(),
        );
    }
}

fn settings_general(app: &mut App, ui: &mut egui::Ui, pal: &theme::Palette, lang: Lang, inner_w: f32) {
    // Folders and import
    theme::card(pal).show(ui, |ui| {
        theme::constrain_width(ui, inner_w);
        section_title(
            ui,
            pal,
            lang.pick("Mappen en import", "Folders and import"),
            lang.pick("Waar bestanden binnenkomen en worden bewaard", "Where files arrive and are stored"),
        );
        ui.add_space(8.0);
        folder_row(ui, pal, lang.pick("Inkomende map", "Incoming folder"), &mut app.settings_draft.import_folder, lang.pick("Kies map", "Choose folder"));
        folder_row(ui, pal, lang.pick("PDF-export", "PDF export"), &mut app.settings_draft.export_folder, lang.pick("Kies map", "Choose folder"));
        folder_row(ui, pal, lang.pick("Back-ups", "Backups"), &mut app.settings_draft.backup_folder, lang.pick("Kies map", "Choose folder"));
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

    // Backup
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
                ui.add(
                    egui::DragValue::new(&mut app.settings_draft.backup_retention)
                        .range(1..=200)
                        .suffix(lang.pick(" stuks", " files")),
                );
            });
        });
        ui.add_space(6.0);
        if theme::secondary_small(ui, pal, lang.pick("Nu een back-up maken", "Create a backup now")).clicked() {
            app.backup_now();
        }
    });
    ui.add_space(12.0);

    // Appearance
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
                        for language in Lang::ALL {
                            if ui
                                .selectable_label(app.settings_draft.ui_language == language.code(), language.name())
                                .clicked()
                            {
                                app.settings_draft.ui_language = language.code().to_string();
                            }
                        }
                    });
            });
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(lang.pick("Valuta", "Currency")).size(11.5).color(pal.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut selected = app.settings_draft.currency_code.clone();
                let options: Vec<(String, String)> = format::Currency::ALL
                    .iter()
                    .map(|c| (c.code().to_string(), c.name(lang).to_string()))
                    .collect();
                crate::pages::widgets::dropdown(ui, pal, "settings_currency", &mut selected, &options);
                app.settings_draft.currency_code = selected;
            });
        });
        ui.label(
            RichText::new(lang.pick(
                "Bedragen blijven in dezelfde eenheid opgeslagen. Er worden geen automatische wisselkoersen toegepast.",
                "Amounts stay stored in the same unit. No automatic exchange rates are applied.",
            ))
            .size(10.5)
            .color(pal.muted),
        );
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
                    ui.painter().circle_stroke(rect.center(), 14.5, egui::Stroke::new(2.0, pal.text));
                }
                if response.clicked() {
                    app.settings_draft.ui_accent = hex.to_string();
                }
                response.on_hover_text(name);
            }
        });
    });
    ui.add_space(12.0);

    // Maintenance and reset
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
            lang.tr("Reset database"),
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
        if theme::danger(ui, pal, lang.tr("Reset database")).clicked() {
            app.paths.log_line("reset database: confirm dialog opened");
            app.settings_message = None;
            app.confirm = Some(ConfirmAction::ResetDatabase);
            ui.ctx().request_repaint();
        }
    });
}

fn settings_printer(app: &mut App, ui: &mut egui::Ui, pal: &theme::Palette, lang: Lang, inner_w: f32) {
    let mut new_printer = false;
    let mut edit_printer: Option<i64> = None;
    let mut new_energy = false;
    let mut edit_energy: Option<i64> = None;
    let mut delete_energy: Option<i64> = None;
    let mut delete_printer: Option<i64> = None;
    theme::card(pal).show(ui, |ui| {
        theme::constrain_width(ui, inner_w);
        section_title(
            ui,
            pal,
            lang.pick("Printer", "Printer"),
            lang.pick("Standaardwaarde voor nieuwe prints", "Default value for new prints"),
        );
        ui.add_space(8.0);
        theme::text_field(
            ui,
            lang.pick("Standaard printermodel", "Default printer model"),
            &mut app.settings_draft.default_printer_model,
            pal,
            "Bambu Lab P1S",
        );
        ui.add_space(8.0);
        ui.label(RichText::new(lang.pick("Standaardprinter voor nieuwe prints", "Default printer for new prints")).size(11.5).color(pal.text));
        let printers_options: Vec<(i64, String)> = app
            .db
            .list_printers(true)
            .into_iter()
            .filter_map(|p| p.id.map(|id| (id, format!("{} - {}", p.name, p.model))))
            .collect();
        let mut selected_printer = app.settings_draft.default_printer_id.unwrap_or(0);
        let mut options = vec![(0i64, lang.pick("Geen voorkeur", "No preference").to_string())];
        options.extend(printers_options);
        crate::pages::widgets::dropdown(ui, pal, "default_printer", &mut selected_printer, &options);
        app.settings_draft.default_printer_id = if selected_printer == 0 { None } else { Some(selected_printer) };
    });
    ui.add_space(12.0);

    // Electricity profiles
    let energy_profiles = app.db.list_electricity_profiles();
    theme::card(pal).show(ui, |ui| {
        theme::constrain_width(ui, inner_w);
        section_title(
            ui,
            pal,
            lang.pick("Elektriciteitsprofielen", "Electricity profiles"),
            lang.pick("Tarief per kWh. Bestaande prints behouden hun tarief.", "Rate per kWh. Existing prints keep their rate."),
        );
        ui.add_space(8.0);
        for profile in &energy_profiles {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(&profile.name).size(12.0).family(theme::bold()).color(pal.text));
                    ui.label(
                        RichText::new(format!(
                            "{}/kWh{}{}{}",
                            format::money(profile.price_cents_per_kwh),
                            if profile.is_default { format!(" - {}", lang.pick("standaard", "default")) } else { String::new() },
                            if profile.archived { format!(" - {}", lang.pick("gearchiveerd", "archived")) } else { String::new() },
                            if profile.notes.trim().is_empty() { String::new() } else { format!(" - {}", profile.notes) }
                        ))
                        .size(10.8)
                        .color(pal.muted),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::danger_small(ui, pal, lang.tr("Delete")).clicked() {
                        delete_energy = profile.id;
                    }
                    if theme::secondary_small(ui, pal, lang.pick("Bewerken", "Edit")).clicked() {
                        edit_energy = profile.id;
                    }
                });
            });
            ui.add_space(4.0);
        }
        if energy_profiles.is_empty() {
            ui.label(RichText::new(lang.pick("Nog geen profielen.", "No profiles yet.")).size(11.0).color(pal.muted));
        }
        ui.add_space(6.0);
        if theme::secondary_small(ui, pal, lang.pick("+ Elektriciteitsprofiel", "+ Electricity profile")).clicked() {
            new_energy = true;
        }
    });
    ui.add_space(12.0);

    // Printers
    let printers = app.db.list_printers(true);
    theme::card(pal).show(ui, |ui| {
        theme::constrain_width(ui, inner_w);
        section_title(
            ui,
            pal,
            lang.pick("Printers", "Printers"),
            lang.pick("Meerdere printers met eigen vermogen en profiel", "Multiple printers with their own power and profile"),
        );
        ui.add_space(8.0);
        for printer in &printers {
            let profile_name = printer
                .electricity_profile_id
                .and_then(|id| energy_profiles.iter().find(|p| p.id == Some(id)))
                .map(|p| p.name.clone())
                .unwrap_or_else(|| lang.pick("Geen profiel", "No profile").to_string());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(format!("{} ({})", printer.name, if printer.active { lang.pick("actief", "active") } else { lang.pick("gearchiveerd", "archived") })).size(12.0).family(theme::bold()).color(pal.text));
                    ui.label(
                        RichText::new(format!(
                            "{} {} - {} W - {} - {}/h",
                            printer.brand,
                            printer.model,
                            printer.max_power_watts,
                            profile_name,
                            format::money(printer.machine_rate_cents_per_hour)
                        ))
                        .size(10.8)
                        .color(pal.muted),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::danger_small(ui, pal, lang.tr("Delete")).clicked() {
                        delete_printer = printer.id;
                    }
                    if theme::secondary_small(ui, pal, lang.pick("Bewerken", "Edit")).clicked() {
                        edit_printer = printer.id;
                    }
                });
            });
            ui.add_space(4.0);
        }
        if printers.is_empty() {
            ui.label(RichText::new(lang.pick("Nog geen printers.", "No printers yet.")).size(11.0).color(pal.muted));
        }
        ui.add_space(6.0);
        if theme::secondary_small(ui, pal, lang.pick("+ Printer", "+ Printer")).clicked() {
            new_printer = true;
        }
    });
    if new_printer {
        app.open_printer_editor(None);
    }
    if let Some(id) = edit_printer {
        app.open_printer_editor(Some(id));
    }
    if new_energy {
        app.open_energy_editor(None);
    }
    if let Some(id) = edit_energy {
        app.open_energy_editor(Some(id));
    }
    if let Some(id) = delete_energy {
        app.confirm = Some(ConfirmAction::DeleteElectricityProfile(id));
    }
    if let Some(id) = delete_printer {
        app.confirm = Some(ConfirmAction::DeletePrinter(id));
    }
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
            ui.label(RichText::new(lang.pick("Stroomprijs", "Electricity price")).size(11.5).color(pal.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut euros = app.settings_draft.electricity_price_cents_per_kwh as f64 / 100.0;
                if ui
                    .add(
                        egui::DragValue::new(&mut euros)
                            .speed(0.01)
                            .range(0.0..=100.0)
                            .suffix(format!(" {}/kWh", format::current_currency().symbol()).as_str())
                            .fixed_decimals(2),
                    )
                    .changed()
                {
                    app.settings_draft.electricity_price_cents_per_kwh = (euros * 100.0).round() as i64;
                }
            });
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new(lang.pick("Printervermogen", "Printer power")).size(11.5).color(pal.text));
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
            ui.label(RichText::new(lang.pick("Machine-uurprijs", "Machine rate")).size(11.5).color(pal.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut euros = app.settings_draft.machine_rate_cents_per_hour as f64 / 100.0;
                if ui
                    .add(
                        egui::DragValue::new(&mut euros)
                            .speed(0.05)
                            .range(0.0..=200.0)
                            .suffix(format!(" {}/u", format::current_currency().symbol()).as_str())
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
        if app.settings_draft.include_extra {
            ui.add_space(4.0);
            theme::text_field(
                ui,
                lang.pick("Omschrijving overige kosten", "Other costs description"),
                &mut app.settings_draft.extra_cost_description,
                pal,
                lang.pick("Overige kosten", "Other costs"),
            );
        }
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

fn settings_filament(app: &mut App, ui: &mut egui::Ui, pal: &theme::Palette, lang: Lang, inner_w: f32) {
    let mut open_filaments = false;
    theme::card(pal).show(ui, |ui| {
        theme::constrain_width(ui, inner_w);
        section_title(
            ui,
            pal,
            lang.pick("Filamenten", "Filaments"),
            lang.pick("Prijs per kilogram, kleur en voorraad", "Price per kilogram, colour and stock"),
        );
        ui.add_space(8.0);
        ui.label(
            RichText::new(lang.pick(
                "Filamentprofielen hebben geen aparte standaardwaarden op deze pagina. Je beheert prijzen, kleuren, rollen en voorraad op de pagina Filamenten. Nieuwe prints gebruiken het profiel dat bij kleur en filament-ID hoort.",
                "Filament profiles have no separate defaults on this page. Manage prices, colours, rolls and stock on the Filaments page. New prints use the profile that matches the colour and filament ID.",
            ))
            .size(11.0)
            .color(pal.text),
        );
        ui.add_space(10.0);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(lang.pick("Waarschuwing lage voorraad (g)", "Low stock warning (g)")).size(11.5).color(pal.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(
                    egui::DragValue::new(&mut app.settings_draft.low_stock_g)
                        .speed(5.0)
                        .range(0.0..=5000.0)
                        .fixed_decimals(0)
                        .suffix(" g"),
                );
            });
        });
        ui.add_space(8.0);
        if theme::primary(ui, pal, lang.pick("Open filamenten", "Open filaments")).clicked() {
            open_filaments = true;
        }
    });
    if open_filaments {
        app.page = Page::Filaments;
    }
}

fn settings_pdf(app: &mut App, ui: &mut egui::Ui, pal: &theme::Palette, lang: Lang, inner_w: f32) {
    // Mode
    theme::card(pal).show(ui, |ui| {
        theme::constrain_width(ui, inner_w);
        section_title(
            ui,
            pal,
            lang.pick("Modus", "Mode"),
            lang.pick("Bepaalt welke gegevens op de PDF staan", "Decides which details appear on the PDF"),
        );
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if theme::chip(ui, pal, lang.pick("Zakelijk", "Professional"), app.settings_draft.is_professional()).clicked() {
                app.settings_draft.app_mode = "professional".to_string();
            }
            if theme::chip(ui, pal, lang.pick("Persoonlijk", "Personal"), !app.settings_draft.is_professional()).clicked() {
                app.settings_draft.app_mode = "personal".to_string();
            }
        });
        ui.add_space(6.0);
        ui.label(
            RichText::new(if app.settings_draft.is_professional() {
                lang.pick(
                    "Met bedrijfsgegevens, btw, IBAN en een blok met de klant op de PDF.",
                    "With company details, VAT, IBAN and a customer block on the PDF.",
                )
            } else {
                lang.pick(
                    "Zelfde PDF-opmaak, maar zonder bedrijfsgegevens en zonder blok met de klant.",
                    "Same PDF layout, but without company details and without a customer block.",
                )
            })
            .size(10.5)
            .color(pal.muted),
        );
    });
    ui.add_space(12.0);

    // PDF language and VAT
    theme::card(pal).show(ui, |ui| {
        theme::constrain_width(ui, inner_w);
        section_title(
            ui,
            pal,
            lang.pick("PDF-taal en btw", "PDF language and VAT"),
            lang.pick("De PDF-taal staat los van de taal van de app", "The PDF language is independent of the app language"),
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(lang.pick("PDF-taal", "PDF language")).size(11.5).color(pal.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut selected = if app.settings_draft.pdf_language.trim().is_empty() {
                    app.settings_draft.ui_language.clone()
                } else {
                    app.settings_draft.pdf_language.clone()
                };
                let options: Vec<(String, String)> = Lang::ALL.iter().map(|l| (l.code().to_string(), l.name().to_string())).collect();
                crate::pages::widgets::dropdown(ui, pal, "settings_pdf_lang", &mut selected, &options);
                app.settings_draft.pdf_language = selected;
            });
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(lang.pick("Standaard btw-tarief (%)", "Default VAT rate (%)")).size(11.5).color(pal.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut percent = app.settings_draft.vat_rate_bp as f64 / 100.0;
                if ui
                    .add(egui::DragValue::new(&mut percent).speed(0.5).fixed_decimals(2).range(0.0..=100.0).suffix(" %"))
                    .changed()
                {
                    app.settings_draft.vat_rate_bp = (percent * 100.0).round() as i64;
                }
            });
        });
        toggle_row(
            ui,
            pal,
            lang.pick("Btw standaard inbegrepen", "VAT included by default"),
            lang.pick("Prijzen zijn inclusief btw tenzij je het per offerte of factuur aanpast", "Prices include VAT unless changed per quote or invoice"),
            &mut app.settings_draft.vat_inclusive_default,
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(lang.pick(
                "Btw is flexibel en optioneel. PrintBill legt geen fiscale verplichtingen of juridische conformiteit op.",
                "VAT is flexible and optional. PrintBill does not impose tax obligations or legal compliance.",
            ))
            .size(10.5)
            .color(pal.muted),
        );
    });
    ui.add_space(12.0);

    // Business / customer details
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
        } else {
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
        }
    });
    ui.add_space(12.0);

    // Document numbering and note
    theme::card(pal).show(ui, |ui| {
        theme::constrain_width(ui, inner_w);
        section_title(
            ui,
            pal,
            lang.pick("Document en nummering", "Document and numbering"),
            lang.pick("Nummering en standaardtekst voor afrekeningen", "Numbering and default text for statements"),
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
        theme::multiline_field(
            ui,
            lang.pick("Standaard toelichting", "Default note"),
            &mut app.settings_draft.invoice_note,
            pal,
            3,
        );
    });
}

fn settings_about(
    app: &mut App,
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    lang: Lang,
    inner_w: f32,
    _save: &mut bool,
) {
    let current = crate::paths::APP_VERSION.to_string();
    let logo = app.logo_texture.clone();
    let checking = app.updater.checking;
    let downloading = app.updater.downloading;
    let downloaded = app.updater.downloaded.clone();
    let info = app.updater.info.clone();
    let bytes = app
        .updater
        .bytes_downloaded
        .load(std::sync::atomic::Ordering::Relaxed);
    let total = app.updater.total_bytes;
    let outcome = app.updater.outcome.clone();

    // Identity header: the Update Center lives inside the ink brand band.
    egui::Frame::none()
        .fill(pal.ink)
        .rounding(12.0)
        .inner_margin(egui::Margin::symmetric(20.0, 18.0))
        .show(ui, |ui| {
            theme::constrain_width(ui, inner_w);
            let compact = inner_w < 520.0;
            let mut draw_brand = |ui: &mut egui::Ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                    if let Some(texture) = &logo {
                        let image = egui::Image::new(egui::load::SizedTexture::new(
                            texture.id(),
                            rect.size(),
                        ))
                        .rounding(9.0);
                        image.paint_at(ui, rect);
                    } else {
                        ui.painter().rect_filled(rect, 9.0, pal.accent);
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "PB",
                            egui::FontId::new(16.0, theme::bold()),
                            Color32::WHITE,
                        );
                    }
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("PRINTBILL")
                                .size(9.5)
                                .family(theme::bold())
                                .color(pal.brand_cyan),
                        );
                        ui.label(
                            RichText::new(lang.tr("Update Center"))
                                .size(20.0)
                                .family(theme::bold())
                                .color(pal.sidebar_text),
                        );
                        ui.label(
                            RichText::new(lang.pick(
                                "Versie, updates en release-informatie",
                                "Version, updates and release information",
                            ))
                            .size(11.5)
                            .color(pal.sidebar_muted),
                        );
                    });
                });
            };
            let mut draw_version = |ui: &mut egui::Ui| {
                egui::Frame::none()
                    .fill(theme::alpha(Color32::WHITE, 14))
                    .rounding(8.0)
                    .stroke(egui::Stroke::new(1.0, theme::alpha(Color32::WHITE, 28)))
                    .inner_margin(egui::Margin::symmetric(14.0, 7.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(lang.pick("HUIDIGE VERSIE", "CURRENT VERSION"))
                                .size(9.0)
                                .family(theme::bold())
                                .color(pal.sidebar_muted),
                        );
                        ui.label(
                            RichText::new(format!("v{current}"))
                                .size(19.0)
                                .family(theme::bold())
                                .color(pal.sidebar_text),
                        );
                    });
            };
            if compact {
                draw_brand(ui);
                ui.add_space(12.0);
                draw_version(ui);
            } else {
                ui.horizontal(|ui| {
                    draw_brand(ui);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        draw_version(ui);
                    });
                });
            }
        });
    ui.add_space(14.0);

    // Status and actions
    let mut check_now = false;
    let mut download_now = false;
    let mut install_now = false;
    let mut cancel_download = false;
    let mut view_release = false;
    let (status_title, status_text, status_color, status_icon) = if checking {
        (
            lang.pick("Controleren op updates...", "Checking for updates...").to_string(),
            lang.pick(
                "PrintBill maakt contact met GitHub Releases. Een ogenblik.",
                "PrintBill is contacting GitHub Releases. One moment.",
            )
            .to_string(),
            pal.accent,
            theme::Icon::Update,
        )
    } else if downloading {
        let ratio = if total > 0 {
            (bytes as f64 / total as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (
            format!(
                "{} {:.0}%",
                lang.pick("Update downloaden", "Downloading update"),
                ratio * 100.0
            ),
            format!(
                "{} / {}",
                format::human_size(bytes),
                format::human_size(total)
            ),
            pal.accent,
            theme::Icon::Download,
        )
    } else if let Some(downloaded) = &downloaded {
        (
            lang.pick("Update gedownload", "Update downloaded").to_string(),
            format!(
                "{} {} {}",
                lang.pick("PrintBill", "PrintBill"),
                downloaded.info.version,
                lang.pick("is klaar om te installeren.", "is ready to install."),
            ),
            pal.success,
            theme::Icon::Check,
        )
    } else {
        match &outcome {
            Some(CheckOutcome::Available(info)) => (
                lang.pick("Update beschikbaar", "Update available").to_string(),
                format!(
                    "{} {} \u{2192} {}",
                    lang.pick("Nieuwe versie", "New version"),
                    current,
                    info.version
                ),
                pal.warning,
                theme::Icon::Update,
            ),
            Some(CheckOutcome::UpToDate) => (
                lang.pick("PrintBill is up-to-date", "PrintBill is up-to-date").to_string(),
                lang.pick(
                    "Je gebruikt de nieuwste versie van PrintBill.",
                    "You are using the latest version of PrintBill.",
                )
                .to_string(),
                pal.success,
                theme::Icon::Check,
            ),
            Some(CheckOutcome::Failed(error)) => (
                error.title(lang).to_string(),
                error.message(lang),
                pal.danger,
                theme::Icon::Alert,
            ),
            Some(CheckOutcome::Cancelled) => (
                lang.pick("Update geannuleerd", "Update cancelled").to_string(),
                lang.pick("De download is gestopt.", "The download was stopped.").to_string(),
                pal.muted,
                theme::Icon::Close,
            ),
            None => (
                lang.pick("Nog niet gecontroleerd", "Not checked yet").to_string(),
                lang.pick(
                    "PrintBill controleert automatisch bij het opstarten. Je kunt nu handmatig controleren.",
                    "PrintBill checks automatically at startup. You can check manually now.",
                )
                .to_string(),
                pal.muted,
                theme::Icon::Update,
            ),
        }
    };

    theme::card(pal).show(ui, |ui| {
        theme::constrain_width(ui, inner_w);
        egui::Frame::none()
            .fill(pal.soft(status_color))
            .rounding(10.0)
            .stroke(egui::Stroke::new(1.0, theme::alpha(status_color, 70)))
            .inner_margin(egui::Margin::symmetric(14.0, 12.0))
            .show(ui, |ui| {
                theme::constrain_width(ui, (inner_w - 28.0).max(160.0));
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    if checking {
                        ui.add_space(2.0);
                        ui.add(egui::Spinner::new().size(24.0).color(status_color));
                    } else {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                        ui.painter().rect_filled(rect, 8.0, status_color);
                        theme::draw_icon(
                            ui.painter(),
                            rect.center(),
                            status_icon,
                            theme::on_accent(status_color),
                        );
                    }
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(status_title)
                                .size(14.5)
                                .family(theme::bold())
                                .color(if status_color == pal.muted { pal.text } else { status_color }),
                        );
                        ui.add_space(1.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(status_text).size(11.8).color(pal.text),
                            )
                            .wrap(),
                        );
                    });
                });
                if downloading {
                    let ratio = if total > 0 {
                        (bytes as f64 / total as f64).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    ui.add_space(10.0);
                    ui.add(
                        egui::ProgressBar::new(ratio as f32)
                            .desired_width(ui.available_width())
                            .animate(true)
                            .text(format!("{:.0}%", ratio * 100.0)),
                    );
                }
                if let Some(CheckOutcome::Failed(error)) = &outcome {
                    if !checking && !downloading && downloaded.is_none() {
                        ui.add_space(6.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "{} {}",
                                    lang.pick("Details:", "Details:"),
                                    error.detail
                                ))
                                .size(10.5)
                                .color(pal.muted),
                            )
                            .wrap(),
                        );
                    }
                }
            });

        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
            let check_label = if checking {
                lang.pick("Controleren...", "Checking...")
            } else if outcome.is_some_and(|o| matches!(o, CheckOutcome::Failed(_))) {
                lang.pick("Opnieuw controleren", "Check again")
            } else {
                lang.pick("Controleren op updates", "Check for updates")
            };
            let disabled = checking || downloading;
            let response = ui.add_enabled(
                !disabled,
                egui::Button::new(
                    RichText::new(check_label)
                        .size(13.0)
                        .family(theme::bold())
                        .color(if disabled { pal.muted } else { theme::on_accent(pal.accent) }),
                )
                .fill(if disabled { pal.surface_alt } else { pal.accent })
                .rounding(7.0)
                .stroke(egui::Stroke::NONE)
                .min_size(Vec2::new(0.0, 36.0)),
            );
            if response.clicked() {
                check_now = true;
            }
            let can_update = info.is_some() && !checking && !downloading && downloaded.is_none();
            if can_update
                && theme::secondary(ui, pal, lang.pick("Nu updaten", "Update now")).clicked()
            {
                download_now = true;
            }
            if downloaded.is_some()
                && !downloading
                && theme::primary(
                    ui,
                    pal,
                    lang.pick("Installeren en afsluiten", "Install and close"),
                )
                .clicked()
            {
                install_now = true;
            }
            if downloading && theme::secondary(ui, pal, lang.pick("Annuleren", "Cancel")).clicked() {
                cancel_download = true;
            }
        });
        if let Some(info) = &info {
            if !checking && !downloading {
                if info.release_url.starts_with("https://github.com/PrintBill/PrintBill-rs/releases/") {
                    if theme::ghost(
                        ui,
                        pal,
                        &format!(
                            "{}  \u{2192}",
                            lang.pick("Release bekijken op GitHub", "View release on GitHub")
                        ),
                    )
                    .clicked()
                    {
                        view_release = true;
                    }
                }
                let notes = info.notes(lang);
                if !notes.is_empty() {
                    ui.add_space(8.0);
                    theme::inset(pal).show(ui, |ui| {
                        theme::constrain_width(ui, (inner_w - 26.0).max(140.0));
                        ui.label(
                            RichText::new(format!(
                                "{} {}",
                                lang.pick("Nieuw in versie", "New in version"),
                                info.version
                            ))
                            .size(10.0)
                            .family(theme::bold())
                            .color(pal.accent_dark),
                        );
                        ui.add_space(4.0);
                        for note in notes.iter().take(4) {
                            ui.horizontal_top(|ui| {
                                let (rect, _) =
                                    ui.allocate_exact_size(Vec2::new(14.0, 19.0), Sense::hover());
                                ui.painter().circle_filled(
                                    egui::pos2(rect.left() + 4.0, rect.center().y),
                                    2.6,
                                    pal.accent,
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(note).size(12.0).color(pal.text),
                                    )
                                    .wrap(),
                                );
                            });
                            ui.add_space(2.0);
                        }
                    });
                }
            }
        }
    });

    // Release details
    if let Some(info) = &info {
        ui.add_space(14.0);
        theme::card(pal).show(ui, |ui| {
            theme::constrain_width(ui, inner_w);
            section_title(
                ui,
                pal,
                lang.pick("Release-informatie", "Release information"),
                lang.pick(
                    "Beschikbare versie van GitHub Releases",
                    "Available version from GitHub Releases",
                ),
            );
            ui.add_space(10.0);
            theme::kv(ui, pal, lang.pick("Huidige versie", "Current version"), &format!("v{current}"));
            ui.add_space(6.0);
            theme::kv(ui, pal, lang.pick("Beschikbare versie", "Available version"), &format!("v{}", info.version.to_text()));
            ui.add_space(6.0);
            theme::kv(ui, pal, lang.pick("Installer", "Installer"), &info.asset.name);
            ui.add_space(6.0);
            theme::kv(
                ui,
                pal,
                lang.pick("Bestandsgrootte", "File size"),
                &format::human_size(info.asset.size),
            );
        });
    }

    // Privacy note
    ui.add_space(14.0);
    theme::plain_card(pal).show(ui, |ui| {
        theme::constrain_width(ui, theme::card_content_width(inner_w + 32.0).max(120.0));
        section_title(
            ui,
            pal,
            lang.pick("Updates en privacy", "Updates and privacy"),
            lang.pick(
                "Wat GitHub ontvangt en wat lokaal blijft",
                "What GitHub receives and what stays local",
            ),
        );
        ui.add_space(6.0);
        ui.add(
            egui::Label::new(
                RichText::new(lang.pick(
                    "PrintBill controleert via HTTPS de nieuwste release op GitHub. Daarbij wordt alleen de appversie als user agent meegestuurd; je prints, instellingen en bestanden blijven lokaal. Een installer wordt pas gedownload als je zelf op Nu updaten klikt en wordt v\u{00f3}\u{00f3}r installatie gecontroleerd met de SHA-256-digest van de release.",
                    "PrintBill checks the latest release on GitHub over HTTPS. Only the app version is sent as user agent; your prints, settings and files stay local. An installer is downloaded only when you click Update now and is verified before installation with the SHA-256 digest from the release.",
                ))
                .size(11.2)
                .color(pal.muted),
            )
            .wrap(),
        );
    });

    if check_now {
        app.paths.log_line("settings: check for updates clicked");
        app.start_update_check(true);
        ui.ctx().request_repaint();
    }
    if download_now {
        app.start_update_download();
    }
    if cancel_download {
        app.cancel_update_download();
    }
    if install_now {
        let ctx = ui.ctx().clone();
        app.install_downloaded_update(&ctx);
    }
    if view_release {
        if let Some(info) = &info {
            crate::app::open_file(std::path::Path::new(&info.release_url));
        }
    }
}

fn section_title(ui: &mut egui::Ui, pal: &theme::Palette, title: &str, subtitle: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let (bar, _) = ui.allocate_exact_size(Vec2::new(3.0, 32.0), Sense::hover());
        ui.painter().rect_filled(bar, 1.5, pal.accent);
        ui.vertical(|ui| {
            ui.label(
                RichText::new(title)
                    .size(14.5)
                    .family(theme::bold())
                    .color(pal.text),
            );
            ui.label(RichText::new(subtitle).size(11.2).color(pal.muted));
        });
    });
}

fn toggle_row(ui: &mut egui::Ui, pal: &theme::Palette, title: &str, subtitle: &str, value: &mut bool) {
    let width = ui.available_width().max(80.0);
    ui.allocate_ui_with_layout(
        Vec2::new(width, 0.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            theme::constrain_width(ui, width);
            ui.vertical(|ui| {
                ui.label(RichText::new(title).size(12.3).color(pal.text));
                ui.label(RichText::new(subtitle).size(10.8).color(pal.muted));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (rect, response) = ui.allocate_exact_size(Vec2::new(38.0, 22.0), Sense::click());
                let on = *value;
                ui.painter().rect_filled(
                    rect,
                    11.0,
                    if on { pal.accent } else { pal.surface_alt },
                );
                if !on {
                    ui.painter().rect_stroke(rect, 11.0, egui::Stroke::new(1.0, pal.border));
                }
                let knob_x = if on { rect.right() - 11.0 } else { rect.left() + 11.0 };
                ui.painter().circle_filled(
                    egui::pos2(knob_x, rect.center().y),
                    8.0,
                    if on { Color32::WHITE } else { pal.muted },
                );
                if response.clicked() {
                    *value = !*value;
                }
                if response.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            });
        },
    );
}

fn folder_row(ui: &mut egui::Ui, pal: &theme::Palette, label: &str, value: &mut String, choose_label: &str) {
    theme::small_label(ui, label, pal);
    let label_w = ui
        .painter()
        .layout_no_wrap(
            choose_label.to_string(),
            egui::FontId::new(12.0, theme::bold()),
            pal.text,
        )
        .size()
        .x;
    let button_w = label_w + 34.0;
    ui.horizontal(|ui| {
        // The text field margin adds 20 px to its desired width; reserve it so the
        // row never widens the card and clips the controls that follow.
        let field_w = (ui.available_width() - button_w - 20.0 - 8.0 - 2.0).max(100.0);
        ui.add(
            egui::TextEdit::singleline(value)
                .desired_width(field_w)
                .margin(Vec2::new(10.0, 7.0)),
        );
        if theme::secondary_small(ui, pal, choose_label).clicked() {
            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                *value = folder.display().to_string();
            }
        }
    });
    ui.add_space(8.0);
}
