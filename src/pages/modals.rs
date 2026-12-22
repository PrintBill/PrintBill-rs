//! Dialogs: print details, filament, project, invoice edit, the invoice wizard
//! and the delete confirmation.

use eframe::egui;
use egui::{Color32, RichText, Sense, Vec2};

use crate::app::{App, ConfirmAction};
use crate::calc;
use crate::format;
use crate::i18n::Lang;
use crate::models::FilamentProfile;
use crate::theme;

fn modal(
    ctx: &egui::Context,
    pal: &theme::Palette,
    title: &str,
    subtitle: &str,
    width: f32,
    add: impl FnOnce(&mut egui::Ui),
) {
    // Keep the dialog inside the window, even when the user makes the window
    // smaller. A scroll area keeps all buttons reachable.
    let screen = ctx.screen_rect();
    let width = width.min((screen.width() - 32.0).max(300.0));
    let max_body = (screen.height() - 150.0).max(180.0);
    egui::Window::new(title)
        .id(egui::Id::new(title))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(theme::modal_frame(pal))
        .min_width(width)
        .max_width(width)
        .show(ctx, |ui| {
            ui.set_width(width - 44.0);
            ui.set_max_width(width - 44.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 11.0;
                    let (bar, _) = ui.allocate_exact_size(Vec2::new(3.0, 38.0), Sense::hover());
                    ui.painter().rect_filled(bar, 1.5, pal.accent);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(title)
                                .size(20.0)
                                .family(theme::bold())
                                .color(pal.text),
                        );
                        ui.add(
                            egui::Label::new(RichText::new(subtitle).size(11.5).color(pal.muted))
                                .wrap(),
                        );
                    });
                });
                ui.add_space(12.0);
                theme::divider(ui, pal);
                ui.add_space(14.0);
                egui::ScrollArea::vertical()
                    .id_salt(("modal_body", title))
                    .max_height(max_body)
                    .min_scrolled_height(max_body)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        theme::constrain_width(ui, ui.available_width());
                        add(ui);
                    });
            });
        });
}

fn footer_buttons(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    cancel: &mut bool,
    save: &mut bool,
    cancel_label: &str,
    save_label: &str,
) {
    ui.add_space(14.0);
    theme::divider(ui, pal);
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if theme::secondary(ui, pal, cancel_label).clicked() {
            *cancel = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if theme::primary(ui, pal, save_label).clicked() {
                *save = true;
            }
        });
    });
}

/// Customer form shared by the settings page, the statement wizard and the
/// statement edit dialog: private / company choice, name, address.
pub(crate) fn customer_form_fields(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    lang: Lang,
    customer_type: &mut String,
    company_name: &mut String,
    first_name: &mut String,
    last_name: &mut String,
    address: &mut String,
    postal_code: &mut String,
    city: &mut String,
    country: &mut String,
) {
    let is_company = customer_type.trim().eq_ignore_ascii_case("company");
    ui.horizontal_wrapped(|ui| {
        if theme::chip(ui, pal, lang.pick("Particulier", "Private individual"), !is_company).clicked() {
            *customer_type = "private".to_string();
        }
        if theme::chip(ui, pal, lang.pick("Bedrijf", "Company"), is_company).clicked() {
            *customer_type = "company".to_string();
        }
    });
    ui.add_space(6.0);
    if is_company {
        theme::text_field(
            ui,
            lang.pick("Bedrijfsnaam", "Company name"),
            company_name,
            pal,
            "",
        );
        ui.add_space(6.0);
        theme::small_label(
            ui,
            lang.pick("Contactpersoon (optioneel)", "Contact person (optional)"),
            pal,
        );
        ui.add_space(2.0);
    }
    theme::field_row(
        ui,
        pal,
        &mut [
            (lang.pick("Voornaam", "First name"), first_name, "", 1.0),
            (lang.pick("Achternaam", "Last name"), last_name, "", 1.0),
        ],
    );
    ui.add_space(6.0);
    theme::text_field(ui, lang.pick("Adres", "Address"), address, pal, "");
    ui.add_space(6.0);
    theme::field_row(
        ui,
        pal,
        &mut [
            (lang.pick("Postcode", "Postal code"), postal_code, "", 1.0),
            (lang.pick("Plaats", "City"), city, "", 2.0),
        ],
    );
    ui.add_space(6.0);
    theme::text_field(ui, lang.pick("Land", "Country"), country, pal, "");
    ui.add_space(2.0);
}

impl App {
    /// First start after installation: choose the interface language. English
    /// is selected by default. The choice is saved before the app continues.
    pub fn first_run_modal(&mut self, ctx: &egui::Context) {
        if !self.first_run {
            return;
        }
        theme::dim_background(ctx);
        let pal = self.pal.clone();
        let selected = Lang::from_code(&self.settings_draft.ui_language);
        let mut done = false;
        egui::Window::new("PrintBill language")
            .id(egui::Id::new("printbill_first_run"))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(theme::modal_frame(&pal))
            .min_width(480.0)
            .max_width(480.0)
            .show(ctx, |ui| {
                theme::constrain_width(ui, 436.0);
                ui.label(
                    RichText::new("PrintBill")
                        .size(24.0)
                        .family(theme::bold())
                        .color(pal.accent),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(selected.pick("Welkom bij PrintBill", "Welcome to PrintBill"))
                        .size(18.0)
                        .family(theme::bold())
                        .color(pal.text),
                );
                ui.label(
                    RichText::new(selected.pick(
                        "Kies de taal van de app en de PDF. Je kunt dit later wijzigen in Instellingen.",
                        "Choose the language of the app and the PDF. You can change it later in Settings.",
                    ))
                    .size(11.5)
                    .color(pal.muted),
                );
                ui.add_space(14.0);
                for (code, title, description) in [
                    ("en", "English", "English interface and PDF"),
                    ("nl", "Nederlands", "Nederlandse interface en PDF"),
                ] {
                    let active = self.settings_draft.ui_language == code;
                    let frame = egui::Frame::none()
                        .fill(if active { pal.accent_soft } else { pal.surface_alt })
                        .stroke(egui::Stroke::new(
                            1.0,
                            if active { pal.accent } else { pal.border },
                        ))
                        .rounding(10.0)
                        .inner_margin(egui::Margin::symmetric(12.0, 10.0));
                    let response = frame
                        .show(ui, |ui| {
                            theme::constrain_width(ui, 412.0);
                            ui.horizontal(|ui| {
                                let _ = ui.radio(active, "");
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(title)
                                            .size(13.0)
                                            .family(theme::bold())
                                            .color(pal.text),
                                    );
                                    ui.label(RichText::new(description).size(10.0).color(pal.muted));
                                });
                            });
                        })
                        .response
                        .interact(egui::Sense::click());
                    if response.clicked() {
                        self.settings_draft.ui_language = code.to_string();
                    }
                    ui.add_space(6.0);
                }
                ui.add_space(10.0);
                if theme::primary(ui, &pal, selected.pick("Doorgaan", "Continue")).clicked() {
                    done = true;
                }
            });
        if done {
            let code = self.settings_draft.ui_language.clone();
            let payload = vec![
                ("setting.ui_language".to_string(), code.clone()),
                ("setting.first_run_done".to_string(), "1".to_string()),
            ];
            match self.db.set_settings(&payload) {
                Ok(()) => {
                    self.settings.ui_language = code.clone();
                    self.settings_draft.ui_language = code.clone();
                    self.lang = Lang::from_code(&code);
                    self.first_run = false;
                }
                Err(error) => self.toast(error, crate::app::ToastKind::Error),
            }
        }
    }

    pub fn modals(&mut self, ctx: &egui::Context) {
        if self.editor.is_some()
            || self.filament_editor.is_some()
            || self.filament_prompt.is_some()
            || self.project_editor.is_some()
            || self.invoice_edit.is_some()
            || self.wizard.is_some()
            || self.confirm.is_some()
        {
            theme::dim_background(ctx);
        }
        self.print_editor_modal(ctx);
        self.filament_editor_modal(ctx);
        self.filament_prompt_modal(ctx);
        self.project_editor_modal(ctx);
        self.invoice_edit_modal(ctx);
        self.wizard_modal(ctx);
        self.confirm_modal(ctx);
    }

    fn print_editor_modal(&mut self, ctx: &egui::Context) {
        let Some(mut editor) = self.editor.take() else { return };
        let pal = self.pal.clone();
        let projects = self.projects.clone();
        let settings = self.settings.clone();
        let mut close = false;
        let mut save = false;
        let mut add_plate = false;
        let print_id = editor.job.id.unwrap_or(0);
        let invoiced = editor.job.invoice_id.is_some();

        let title = self.t("Print bewerken", "Edit print").to_string();
        let subtitle = if invoiced {
            self.t(
                "Deze print hoort bij een afgeronde afrekening. Notities blijven aanpasbaar.",
                "This print belongs to a settled statement. Notes stay editable.",
            )
            .to_string()
        } else {
            self.t(
                "Pas aantallen, filamentprijzen en kosten aan. De berekening blijft kloppen.",
                "Change copies, filament prices and costs. The calculation stays correct.",
            )
            .to_string()
        };
        let mut local_delete = false;
        let editor_scroll_h = (ctx.screen_rect().height() - 360.0).clamp(220.0, 540.0);
        modal(ctx, &pal, &title, &subtitle, 920.0, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("print_editor_scroll")
                .max_height(editor_scroll_h)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.vertical(|ui| {
                            theme::small_label(ui, self.t("Naam", "Name"), &pal);
                            ui.add(
                                egui::TextEdit::singleline(&mut editor.job.name)
                                    .desired_width(320.0)
                                    .margin(Vec2::new(9.0, 7.0)),
                            );
                        });
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            theme::small_label(ui, self.t("Project", "Project"), &pal);
                            let mut project = editor.job.project_id;
                            egui::ComboBox::from_id_salt("print_project")
                                .selected_text(match project {
                                    Some(id) => projects
                                        .iter()
                                        .find(|p| p.id == Some(id))
                                        .map(|p| p.name.clone())
                                        .unwrap_or_else(|| self.t("Project", "Project").to_string()),
                                    None => self.t("Geen project", "No project").to_string(),
                                })
                                .width(190.0)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut project, None, self.t("Geen project", "No project"));
                                    for item in projects.iter() {
                                        if let Some(id) = item.id {
                                            ui.selectable_value(&mut project, Some(id), &item.name);
                                        }
                                    }
                                });
                            editor.job.project_id = project;
                        });
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            theme::small_label(ui, self.t("Aantal", "Copies"), &pal);
                            ui.add_enabled(
                                !invoiced,
                                egui::DragValue::new(&mut editor.job.quantity).range(1..=999),
                            );
                        });
                    });
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.vertical(|ui| {
                            theme::small_label(ui, self.t("Printermodel", "Printer model"), &pal);
                            ui.add(
                                egui::TextEdit::singleline(&mut editor.job.printer_model)
                                    .desired_width(260.0)
                                    .margin(Vec2::new(9.0, 7.0)),
                            );
                        });
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            theme::small_label(ui, self.t("Geïmporteerd", "Imported"), &pal);
                            ui.label(
                                RichText::new(format::datetime(&editor.job.imported_at))
                                    .size(11.5)
                                    .color(pal.text),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{}  \u{00b7}  {}",
                                    format::grams(editor.job.total_grams),
                                    format::duration(editor.job.print_time_seconds)
                                ))
                                .size(10.0)
                                .color(pal.muted),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            theme::status_pill(ui, &pal, &editor.job.status, self.status_label(&editor.job.status));
                        });
                    });
                    ui.add_space(14.0);
                    theme::small_label(ui, self.t("Filamenten", "Filaments"), &pal);
                    ui.add_space(4.0);
                    if editor.job.filaments.is_empty() {
                        ui.label(
                            RichText::new(self.t("Geen filamentregels.", "No filament rows."))
                                .size(11.0)
                                .color(pal.muted),
                        );
                    }
                    let mut total_preview = 0i64;
                    for (index, filament) in editor.job.filaments.iter_mut().enumerate() {
                        let color = theme::parse_hex(&filament.color_hex);
                        egui::Frame::none()
                            .fill(pal.surface_alt)
                            .rounding(10.0)
                            .inner_margin(egui::Margin::symmetric(12.0, 9.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                                    ui.painter().rect_filled(rect, 7.0, color);
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(filament.label())
                                                .size(11.8)
                                                .family(theme::bold())
                                                .color(pal.text),
                                        );
                                        let mut sub = filament.profile_name.clone();
                                        if !filament.ams_info.is_empty() {
                                            sub = format!("{}  \u{00b7}  {}", sub, filament.ams_info);
                                        }
                                        ui.label(RichText::new(sub).size(9.5).color(pal.muted));
                                    });
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        let mut euro = filament.price_per_kg_cents as f64 / 100.0;
                                        let enabled = filament.price_set;
                                        if enabled {
                                            if ui
                                                .add(
                                                    egui::DragValue::new(&mut euro)
                                                        .speed(0.1)
                                                        .fixed_decimals(2)
                                                        .range(0.0..=2000.0)
                                                        .suffix(" \u{20ac}/kg"),
                                                )
                                                .changed()
                                            {
                                                filament.price_per_kg_cents = (euro * 100.0).round() as i64;
                                                filament.material_cost_cents = calc::material_cost_cents(
                                                    filament.grams,
                                                    filament.price_per_kg_cents,
                                                );
                                            }
                                        } else {
                                            let mut price = 0.0f64;
                                            if ui
                                                .add(
                                                    egui::DragValue::new(&mut price)
                                                        .speed(0.1)
                                                        .fixed_decimals(2)
                                                        .range(0.0..=2000.0)
                                                        .suffix(" \u{20ac}/kg"),
                                                )
                                                .changed()
                                                && price > 0.0
                                            {
                                                filament.price_per_kg_cents = (price * 100.0).round() as i64;
                                                filament.price_set = true;
                                                filament.material_cost_cents = calc::material_cost_cents(
                                                    filament.grams,
                                                    filament.price_per_kg_cents,
                                                );
                                            }
                                        }
                                        ui.add(
                                            egui::DragValue::new(&mut filament.grams)
                                                .speed(0.1)
                                                .fixed_decimals(1)
                                                .range(0.0..=100000.0)
                                                .suffix(" g"),
                                        );
                                        ui.label(
                                            RichText::new(format!("{}", index + 1))
                                                .size(9.5)
                                                .color(pal.muted),
                                        );
                                    });
                                });
                                ui.add_space(3.0);
                                ui.horizontal(|ui| {
                                    if !filament.price_set {
                                        ui.label(
                                            RichText::new(self.t(
                                                "Prijs ontbreekt: deze kosten tellen niet mee.",
                                                "Price missing: these costs do not count.",
                                            ))
                                            .size(9.5)
                                            .color(pal.warning),
                                        );
                                    } else {
                                        ui.label(
                                            RichText::new(format!(
                                                "{} {}",
                                                self.t("Materiaalkosten", "Material cost"),
                                                format::money(filament.material_cost_cents)
                                            ))
                                            .size(9.5)
                                            .color(pal.muted),
                                        );
                                    }
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new(self.t("Prijs wissen", "Clear price"))
                                                        .size(9.5)
                                                        .color(pal.muted),
                                                )
                                                .frame(false),
                                            )
                                            .clicked()
                                        {
                                            filament.price_set = false;
                                            filament.price_per_kg_cents = 0;
                                            filament.material_cost_cents = 0;
                                        }
                                    });
                                });
                            });
                        ui.add_space(5.0);
                        if filament.price_set {
                            total_preview += filament.material_cost_cents;
                        }
                    }
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.vertical(|ui| {
                            theme::small_label(ui, self.t("Overige kosten", "Other costs"), &pal);
                            let mut euro = editor.job.extra_cost_cents as f64 / 100.0;
                            if ui
                                .add(
                                    egui::DragValue::new(&mut euro)
                                        .speed(0.05)
                                        .fixed_decimals(2)
                                        .range(0.0..=10000.0)
                                        .suffix(" \u{20ac}"),
                                )
                                .changed()
                            {
                                editor.job.extra_cost_cents = (euro * 100.0).round() as i64;
                            }
                        });
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            theme::small_label(ui, self.t("Omschrijving", "Description"), &pal);
                            ui.add(
                                egui::TextEdit::singleline(&mut editor.job.extra_cost_description)
                                    .desired_width(300.0)
                                    .margin(Vec2::new(9.0, 7.0)),
                            );
                        });
                    });
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        theme::small_label(ui, self.t("Notities", "Notes"), &pal);
                        ui.add(
                            egui::TextEdit::multiline(&mut editor.job.notes)
                                .desired_rows(2)
                                .desired_width(f32::INFINITY)
                                .margin(Vec2::new(9.0, 7.0)),
                        );
                    });
                    if !editor.job.warnings.is_empty() {
                        ui.add_space(8.0);
                        egui::Frame::none()
                            .fill(pal.soft(pal.warning))
                            .rounding(10.0)
                            .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                            .show(ui, |ui| {
                                for warning in editor.job.warnings.iter().take(4) {
                                    ui.label(
                                        RichText::new(warning)
                                            .size(9.8)
                                            .color(pal.warning),
                                    );
                                }
                            });
                    }
                    if let Some(error) = &editor.error {
                        ui.add_space(6.0);
                        ui.label(RichText::new(error).size(10.5).color(pal.danger));
                    }

                    // Live totals
                    let mut cost_settings = settings.cost_settings();
                    cost_settings.extra_cost_cents = editor.job.extra_cost_cents;
                    let pairs: Vec<(f64, i64)> = editor
                        .job
                        .filaments
                        .iter()
                        .map(|f| (f.grams, if f.price_set { f.price_per_kg_cents } else { 0 }))
                        .collect();
                    let breakdown = calc::calculate(&pairs, editor.job.print_time_seconds, &cost_settings);
                    ui.add_space(12.0);
                    egui::Frame::none()
                        .fill(pal.soft(pal.accent))
                        .rounding(10.0)
                        .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let per_copy = breakdown.total_cents;
                                let copies = editor.job.quantity.max(1);
                                ui.vertical(|ui| {
                                    theme::small_label(ui, self.t("Kosten per stuk", "Cost per copy"), &pal);
                                    ui.label(
                                        RichText::new(format::money(per_copy))
                                            .size(17.0)
                                            .family(theme::bold())
                                            .color(pal.accent_dark),
                                    );
                                });
                                ui.add_space(22.0);
                                ui.vertical(|ui| {
                                    theme::small_label(ui, self.t("Totaal", "Total"), &pal);
                                    ui.label(
                                        RichText::new(format::money(per_copy * copies))
                                            .size(17.0)
                                            .family(theme::bold())
                                            .color(pal.accent_dark),
                                    );
                                });
                                ui.add_space(22.0);
                                ui.vertical(|ui| {
                                    theme::small_label(ui, self.t("Materiaal", "Material"), &pal);
                                    ui.label(
                                        RichText::new(format::money(total_preview))
                                            .size(12.0)
                                            .color(pal.text),
                                    );
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let mut total = String::new();
                                    if cost_settings.include_electricity {
                                        total.push_str(&format!("{} {}", self.t("Stroom", "Power"), format::money(breakdown.energy_cents)));
                                    }
                                    if cost_settings.include_machine {
                                        if !total.is_empty() {
                                            total.push_str("  \u{00b7}  ");
                                        }
                                        total.push_str(&format!("{} {}", self.t("Machine", "Machine"), format::money(breakdown.machine_cents)));
                                    }
                                    if cost_settings.include_extra {
                                        if !total.is_empty() {
                                            total.push_str("  \u{00b7}  ");
                                        }
                                        total.push_str(&format!("{} {}", self.t("Overig", "Other"), format::money(breakdown.extra_cents)));
                                    }
                                    if total.is_empty() {
                                        total = self.t("Alleen materiaal", "Material only").to_string();
                                    }
                                    ui.label(RichText::new(total).size(9.8).color(pal.muted));
                                });
                            });
                        });
                });
            ui.add_space(12.0);
            theme::divider(ui, &pal);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if !invoiced && theme::danger(ui, &pal, self.t("Verwijderen", "Delete")).clicked() {
                    local_delete = true;
                }
                if !invoiced && theme::secondary(ui, &pal, self.t("Plaat toevoegen", "Add plate")).clicked() {
                    add_plate = true;
                }
                if theme::secondary(ui, &pal, self.t("Annuleren", "Cancel")).clicked() {
                    close = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::primary(ui, &pal, self.t("Opslaan", "Save")).clicked() {
                        save = true;
                    }
                });
            });
        });

        if save {
            self.editor = Some(editor);
            self.save_print_editor();
        } else if add_plate {
            self.editor = Some(editor);
            self.add_plate_to_print(print_id);
        } else if local_delete {
            self.editor = Some(editor);
            self.confirm = Some(ConfirmAction::DeletePrint(print_id));
        } else if close {
            self.editor = None;
        } else {
            self.editor = Some(editor);
        }
    }

    fn filament_editor_modal(&mut self, ctx: &egui::Context) {
        let Some(mut editor) = self.filament_editor.take() else { return };
        let pal = self.pal.clone();
        let mut close = false;
        let mut save = false;
        let mut remove = false;
        let title = if editor.is_new {
            self.t("Nieuw filament", "New filament").to_string()
        } else {
            self.t("Filament bewerken", "Edit filament").to_string()
        };
        let subtitle = self
            .t(
                "De prijs per kilogram wordt automatisch uit de rolprijs berekend.",
                "The price per kilogram is calculated from the roll price.",
            )
            .to_string();
        let mut local_remove = false;
        modal(ctx, &pal, &title, &subtitle, 620.0, |ui| {
            ui.horizontal_top(|ui| {
                let mut rgb = [
                    theme::parse_hex(&editor.profile.color_hex).r(),
                    theme::parse_hex(&editor.profile.color_hex).g(),
                    theme::parse_hex(&editor.profile.color_hex).b(),
                ];
                if ui.color_edit_button_srgb(&mut rgb).changed() {
                    editor.profile.color_hex = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
                }
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(if editor.profile.display_name() == "Filament" {
                            self.t("Nieuw profiel", "New profile").to_string()
                        } else {
                            editor.profile.display_name()
                        })
                        .size(15.0)
                        .family(theme::bold())
                        .color(pal.text),
                    );
                    ui.label(
                        RichText::new(&editor.profile.color_hex)
                            .size(10.0)
                            .color(pal.muted),
                    );
                });
            });
            ui.add_space(10.0);
            theme::field_row(
                ui,
                &pal,
                &mut [
                    (self.t("Naam", "Name"), &mut editor.profile.name, "", 1.0),
                    (self.t("Merk", "Brand"), &mut editor.profile.brand, "", 1.0),
                ],
            );
            ui.add_space(6.0);
            theme::field_row(
                ui,
                &pal,
                &mut [
                    (self.t("Materiaal", "Material"), &mut editor.profile.material, "", 1.0),
                    (self.t("Tray-code", "Tray code"), &mut editor.profile.tray_info_idx, "", 1.0),
                ],
            );
            ui.add_space(6.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    theme::small_label(ui, self.t("Prijs per kg", "Price per kg"), &pal);
                    ui.label(
                        RichText::new(format::money(editor.profile.price_per_kg_cents()))
                            .size(14.0)
                            .family(theme::bold())
                            .color(pal.accent_dark),
                    );
                });
            });
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    theme::small_label(ui, self.t("Rolprijs", "Roll price"), &pal);
                    ui.add(
                        egui::DragValue::new(&mut editor.price_euro)
                            .speed(0.1)
                            .fixed_decimals(2)
                            .range(0.0..=5000.0)
                            .suffix(" \u{20ac}"),
                    );
                });
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    theme::small_label(ui, self.t("Rolgewicht", "Roll weight"), &pal);
                    ui.add(
                        egui::DragValue::new(&mut editor.profile.roll_weight_g)
                            .speed(10.0)
                            .fixed_decimals(0)
                            .range(50.0..=20000.0)
                            .suffix(" g"),
                    );
                });
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    theme::small_label(ui, self.t("Nog over", "Remaining"), &pal);
                    ui.horizontal(|ui| {
                        let mut has_remaining = editor.profile.remaining_g.is_some();
                        if ui.checkbox(&mut has_remaining, "").changed() {
                            editor.profile.remaining_g = if has_remaining { Some(editor.profile.roll_weight_g) } else { None };
                        }
                        if let Some(remaining) = editor.profile.remaining_g.as_mut() {
                            ui.add(
                                egui::DragValue::new(remaining)
                                    .speed(5.0)
                                    .fixed_decimals(0)
                                    .range(0.0..=20000.0)
                                    .suffix(" g"),
                            );
                        }
                    });
                });
            });
            ui.add_space(10.0);
            ui.vertical(|ui| {
                theme::small_label(ui, self.t("Notities", "Notes"), &pal);
                ui.add(
                    egui::TextEdit::multiline(&mut editor.profile.notes)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY)
                        .margin(Vec2::new(9.0, 7.0)),
                );
            });
            if let Some(error) = &editor.error {
                ui.add_space(6.0);
                ui.label(RichText::new(error).size(10.5).color(pal.danger));
            }
            ui.add_space(10.0);
            theme::divider(ui, &pal);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if !editor.is_new && theme::danger(ui, &pal, self.t("Verwijderen", "Delete")).clicked() {
                    local_remove = true;
                }
                if theme::secondary(ui, &pal, self.t("Annuleren", "Cancel")).clicked() {
                    close = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::primary(ui, &pal, self.t("Opslaan", "Save")).clicked() {
                        save = true;
                    }
                });
            });
        });

        if save {
            self.filament_editor = Some(editor);
            self.save_filament_editor();
        } else if local_remove {
            self.filament_editor = Some(editor);
            if let Some(id) = self.filament_editor.as_ref().and_then(|e| e.profile.id) {
                self.confirm = Some(ConfirmAction::DeleteFilament(id));
            }
        } else if close {
            self.filament_editor = None;
        } else {
            self.filament_editor = Some(editor);
            let _ = remove;
        }
    }

    fn filament_prompt_modal(&mut self, ctx: &egui::Context) {
        let Some(mut prompt) = self.filament_prompt.take() else { return };
        let pal = self.pal.clone();
        let title = self.t("Filamentprijs instellen", "Set filament price").to_string();
        let subtitle = self
            .t(
                "Deze filamenten zijn nieuw of hebben nog geen prijs. Stel de prijs per kilogram in om de kosten te berekenen.",
                "These filaments are new or have no price yet. Set the price per kilogram to calculate the costs.",
            )
            .to_string();
        let mut save = false;
        let mut close = false;
        let mut remove_row: Option<usize> = None;
        modal(ctx, &pal, &title, &subtitle, 600.0, |ui| {
            egui::ScrollArea::vertical()
                .max_height(360.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for (index, row) in prompt.rows.iter_mut().enumerate() {
                        let color = theme::parse_hex(&row.profile.color_hex);
                        egui::Frame::none()
                            .fill(pal.surface_alt)
                            .rounding(10.0)
                            .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                                    ui.painter().rect_filled(rect, 8.0, color);
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(row.profile.display_name())
                                                .size(12.5)
                                                .family(theme::bold())
                                                .color(pal.text),
                                        );
                                        let mut sub = row.profile.material.clone();
                                        if !row.profile.brand.is_empty() {
                                            sub = format!("{}  \u{00b7}  {}", row.profile.brand, sub);
                                        }
                                        if !row.profile.color_hex.is_empty() {
                                            sub = format!("{}  \u{00b7}  {}", sub, row.profile.color_hex);
                                        }
                                        ui.label(RichText::new(sub).size(9.5).color(pal.muted));
                                    });
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if theme::ghost(ui, &pal, self.t("Overslaan", "Skip")).clicked() {
                                            remove_row = Some(index);
                                        }
                                        ui.add(
                                            egui::DragValue::new(&mut row.price_per_kg_euro)
                                                .speed(0.1)
                                                .fixed_decimals(2)
                                                .range(0.0..=2000.0)
                                                .suffix(" \u{20ac}/kg"),
                                        );
                                        theme::small_label(ui, self.t("Prijs per kg", "Price per kg"), &pal);
                                    });
                                });
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(self.t("Rolgewicht", "Roll weight"))
                                            .size(10.0)
                                            .color(pal.muted),
                                    );
                                    ui.add(
                                        egui::DragValue::new(&mut row.roll_weight_g)
                                            .speed(10.0)
                                            .fixed_decimals(0)
                                            .range(50.0..=20000.0)
                                            .suffix(" g"),
                                    );
                                    let per_kg = if row.price_per_kg_euro > 0.0 {
                                        format!(
                                            "{} {}",
                                            self.t("Rolprijs", "Roll price"),
                                            format::money(
                                                (row.price_per_kg_euro * row.roll_weight_g / 10.0).round() as i64
                                            )
                                        )
                                    } else {
                                        self.t("Nog geen prijs", "No price yet").to_string()
                                    };
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(RichText::new(per_kg).size(9.5).color(pal.muted));
                                    });
                                });
                            });
                        ui.add_space(6.0);
                    }
                });
            if let Some(index) = remove_row {
                if index < prompt.rows.len() {
                    prompt.rows.remove(index);
                }
            }
            if let Some(error) = &prompt.error {
                ui.add_space(6.0);
                ui.label(RichText::new(error).size(10.5).color(pal.danger));
            }
            ui.add_space(10.0);
            theme::divider(ui, &pal);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if theme::secondary(ui, &pal, self.t("Later", "Later")).clicked() {
                    close = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::primary(ui, &pal, self.t("Prijzen opslaan", "Save prices")).clicked() {
                        save = true;
                    }
                });
            });
        });
        if save {
            self.filament_prompt = Some(prompt);
            self.save_filament_prompt();
        } else if close {
            self.filament_prompt = None;
        } else if prompt.rows.is_empty() {
            self.filament_prompt = None;
        } else {
            self.filament_prompt = Some(prompt);
        }
    }

    fn project_editor_modal(&mut self, ctx: &egui::Context) {
        let Some(mut editor) = self.project_editor.take() else { return };
        let pal = self.pal.clone();
        let mut close = false;
        let mut save = false;
        let title = if editor.is_new {
            self.t("Nieuw project", "New project").to_string()
        } else {
            self.t("Project bewerken", "Edit project").to_string()
        };
        let subtitle = self
            .t(
                "Koppel prints aan dit project via de printdetails.",
                "Link prints to this project from the print details.",
            )
            .to_string();
        modal(ctx, &pal, &title, &subtitle, 620.0, |ui| {
            theme::text_field(ui, self.t("Naam", "Name"), &mut editor.project.name, &pal, "");
            ui.add_space(6.0);
            theme::field_row(
                ui,
                &pal,
                &mut [
                    (self.t("Projectnummer", "Project number"), &mut editor.project.project_number, "", 1.0),
                    (self.t("Datum", "Date"), &mut editor.project.project_date, "2026-01-31", 1.0),
                    (self.t("Klas", "Class"), &mut editor.project.class_name, "", 1.0),
                ],
            );
            ui.add_space(6.0);
            theme::text_field(ui, self.t("School of bedrijf", "School or company"), &mut editor.project.school, &pal, "");
            ui.add_space(6.0);
            theme::multiline_field(ui, self.t("Omschrijving", "Description"), &mut editor.project.description, &pal, 3);
            ui.add_space(6.0);
            theme::multiline_field(ui, self.t("Notities", "Notes"), &mut editor.project.notes, &pal, 2);
            if let Some(error) = &editor.error {
                ui.add_space(6.0);
                ui.label(RichText::new(error).size(10.5).color(pal.danger));
            }
            footer_buttons(ui, &pal, &mut close, &mut save, self.t("Annuleren", "Cancel"), self.t("Opslaan", "Save"));
        });
        if save {
            self.project_editor = Some(editor);
            self.save_project_editor();
        } else if close {
            self.project_editor = None;
        } else {
            self.project_editor = Some(editor);
        }
    }

    fn invoice_edit_modal(&mut self, ctx: &egui::Context) {
        let Some(mut invoice) = self.invoice_edit.take() else { return };
        let pal = self.pal.clone();
        let mut close = false;
        let mut save = false;
        let title = self.t("Afrekening bewerken", "Edit statement").to_string();
        let subtitle = format!(
            "{} {}",
            self.t("Document", "Document"),
            invoice.document_number
        );
        let professional = self.settings.is_professional();
        if professional {
            // Statements from before schema 8 only hold one name field.
            invoice.normalize_customer();
        }
        modal(ctx, &pal, &title, &subtitle, 660.0, |ui| {
            egui::ScrollArea::vertical()
                .max_height(480.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            theme::small_label(ui, self.t("Status", "Status"), &pal);
                            egui::ComboBox::from_id_salt("invoice_status")
                                .selected_text(match invoice.status.as_str() {
                                    "concept" => self.t("Concept", "Draft"),
                                    "aangepast" => self.t("Aangepast", "Changed"),
                                    _ => self.t("Definitief", "Final"),
                                })
                                .width(150.0)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut invoice.status, "definitief".to_string(), self.t("Definitief", "Final"));
                                    ui.selectable_value(&mut invoice.status, "concept".to_string(), self.t("Concept", "Draft"));
                                    ui.selectable_value(&mut invoice.status, "aangepast".to_string(), self.t("Aangepast", "Changed"));
                                });
                        });
                    });
                    if professional {
                        ui.add_space(8.0);
                        theme::small_label(ui, self.t("Klantgegevens", "Customer details"), &pal);
                        ui.add_space(2.0);
                        customer_form_fields(
                            ui,
                            &pal,
                            self.lang,
                            &mut invoice.customer_type,
                            &mut invoice.customer_company_name,
                            &mut invoice.customer_first_name,
                            &mut invoice.customer_last_name,
                            &mut invoice.customer_address,
                            &mut invoice.customer_postal_code,
                            &mut invoice.customer_city,
                            &mut invoice.customer_country,
                        );
                    }
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        theme::small_label(ui, self.t("Indeling van de PDF", "PDF layout"), &pal);
                        ui.horizontal(|ui| {
                            if theme::chip(ui, &pal, self.t("Uitgebreid", "Detailed"), invoice.pdf_layout != "single_page").clicked() {
                                invoice.pdf_layout = "multi_page".to_string();
                            }
                            if theme::chip(ui, &pal, self.t("Compact", "Compact"), invoice.pdf_layout == "single_page").clicked() {
                                invoice.pdf_layout = "single_page".to_string();
                            }
                        });
                    });
                    ui.add_space(6.0);
                    theme::multiline_field(ui, self.t("Toelichting", "Notes"), &mut invoice.notes, &pal, 3);
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(self.t(
                            "Bij opslaan wordt de PDF opnieuw gemaakt. De vorige versie blijft bewaard.",
                            "Saving regenerates the PDF. The previous version is kept.",
                        ))
                        .size(10.0)
                        .color(pal.muted),
                    );
                });
            footer_buttons(ui, &pal, &mut close, &mut save, self.t("Annuleren", "Cancel"), self.t("Opslaan en PDF maken", "Save and make PDF"));
        });
        if save {
            self.invoice_edit = Some(invoice);
            self.save_invoice_edit();
        } else if close {
            self.invoice_edit = None;
        } else {
            self.invoice_edit = Some(invoice);
        }
    }

    fn wizard_modal(&mut self, ctx: &egui::Context) {
        let Some(mut wizard) = self.wizard.take() else { return };
        let pal = self.pal.clone();
        let projects = self.projects.clone();
        let mut close = false;
        let mut generate = false;
        let mut commit = false;
        let mut back = false;
        let title = self.t("Nieuwe afrekening", "New statement").to_string();
        let subtitle = if wizard.step == 0 {
            self.t(
                "Kies prints, controleer de bedragen en maak de PDF.",
                "Choose prints, check the amounts and make the PDF.",
            )
            .to_string()
        } else {
            self.t("De PDF is gemaakt. Bevestig om de prints af te ronden.", "The PDF is ready. Confirm to settle the prints.").to_string()
        };
        modal(ctx, &pal, &title, &subtitle, 960.0, |ui| {
            // Step indicator
            ui.horizontal(|ui| {
                step_dot(ui, &pal, 1, self.t("Samenstellen", "Compose"), wizard.step == 0);
                let (rect, _) = ui.allocate_exact_size(Vec2::new(40.0, 1.0), Sense::hover());
                ui.painter().rect_filled(rect, 0.0, pal.border);
                step_dot(ui, &pal, 2, self.t("Bevestigen", "Confirm"), wizard.step == 1);
            });
            ui.add_space(12.0);

            if wizard.step == 0 {
                let avail = ui.available_width();
                let gap = 20.0;
                let left_w = ((avail - gap) * 0.54)
                    .max(240.0)
                    .min((avail - gap - 240.0).max(240.0));
                let right_w = (avail - gap - left_w).max(220.0);
                let wizard_scroll_h = (ctx.screen_rect().height() - 330.0).clamp(220.0, 500.0);
                egui::ScrollArea::vertical()
                    .id_salt("wizard_compose_scroll")
                    .max_height(wizard_scroll_h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                ui.set_width(avail);
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(left_w, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.horizontal(|ui| {
                                theme::small_label(ui, self.t("Kies prints", "Choose prints"), &pal);
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if theme::ghost(ui, &pal, self.t("Alles", "All")).clicked() {
                                        for job in wizard.candidates.iter() {
                                            if let Some(id) = job.id {
                                                if job.status != "paid" && job.invoice_id.is_none() {
                                                    wizard.checked.insert(id);
                                                }
                                            }
                                        }
                                    }
                                    if theme::ghost(ui, &pal, self.t("Geen", "None")).clicked() {
                                        wizard.checked.clear();
                                    }
                                });
                            });
                            ui.add_space(4.0);
                            egui::ScrollArea::vertical()
                                .id_salt("wizard_prints")
                                .max_height(340.0)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    let candidates = wizard.candidates.clone();
                                    for job in candidates.iter() {
                                        let Some(id) = job.id else { continue };
                                        let mut checked = wizard.checked.contains(&id);
                                        ui.horizontal(|ui| {
                                            if ui.checkbox(&mut checked, "").changed() {
                                                if checked {
                                                    wizard.checked.insert(id);
                                                } else {
                                                    wizard.checked.remove(&id);
                                                }
                                            }
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    RichText::new(&job.name)
                                                        .size(11.5)
                                                        .family(theme::bold())
                                                        .color(pal.text),
                                                );
                                                let mut sub = format::date(&job.imported_at);
                                                if job.quantity > 1 {
                                                    sub.push_str(&format!("  \u{00b7}  {}x", job.quantity));
                                                }
                                                if !job.missing_price_filaments().is_empty() {
                                                    sub.push_str(&format!("  \u{00b7}  {}", self.t("prijs ontbreekt", "price missing")));
                                                }
                                                ui.label(RichText::new(sub).size(9.5).color(pal.muted));
                                            });
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                ui.label(
                                                    RichText::new(format::money(job.effective_total_cost_cents()))
                                                        .size(11.0)
                                                        .family(theme::bold())
                                                        .color(pal.text),
                                                );
                                                theme::status_pill(ui, &pal, &job.status, self.status_label(&job.status));
                                            });
                                        });
                                        ui.add_space(2.0);
                                    }
                                });
                        },
                    );
                    ui.add_space(gap);
                    ui.vertical(|ui| {
                        theme::constrain_width(ui, right_w);
                        {
                                if self.settings.is_professional() {
                                    theme::small_label(ui, self.t("Klantgegevens", "Customer details"), &pal);
                                    ui.add_space(4.0);
                                    customer_form_fields(
                                        ui,
                                        &pal,
                                        self.lang,
                                        &mut wizard.customer_type,
                                        &mut wizard.customer_company_name,
                                        &mut wizard.customer_first_name,
                                        &mut wizard.customer_last_name,
                                        &mut wizard.customer_address,
                                        &mut wizard.customer_postal_code,
                                        &mut wizard.customer_city,
                                        &mut wizard.customer_country,
                                    );
                                    ui.add_space(6.0);
                                }
                                ui.add_space(8.0);
                                theme::small_label(ui, self.t("Project", "Project"), &pal);
                                ui.add_space(2.0);
                                egui::ComboBox::from_id_salt("wizard_project")
                            .selected_text(match wizard.project_id {
                                Some(id) => projects
                                    .iter()
                                    .find(|p| p.id == Some(id))
                                    .map(|p| p.name.clone())
                                    .unwrap_or_else(|| self.t("Project", "Project").to_string()),
                                None => self.t("Geen project", "No project").to_string(),
                            })
                            .width(ui.available_width().max(140.0))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut wizard.project_id, None, self.t("Geen project", "No project"));
                                for project in projects.iter() {
                                    if let Some(id) = project.id {
                                        ui.selectable_value(&mut wizard.project_id, Some(id), &project.name);
                                    }
                                }
                            });
                        ui.add_space(8.0);
                        theme::small_label(ui, self.t("Kostenposten", "Cost items"), &pal);
                        ui.checkbox(&mut wizard.include_electricity, self.t("Elektriciteit", "Electricity"));
                        ui.checkbox(&mut wizard.include_machine, self.t("Machine", "Machine"));
                        ui.checkbox(&mut wizard.include_extra, self.t("Overige kosten", "Other costs"));
                        ui.add_space(6.0);
                        theme::small_label(ui, self.t("PDF-indeling", "PDF layout"), &pal);
                        ui.horizontal(|ui| {
                            if theme::chip(ui, &pal, self.t("Uitgebreid", "Detailed"), wizard.layout != "single_page").clicked() {
                                wizard.layout = "multi_page".to_string();
                            }
                            if theme::chip(ui, &pal, self.t("Compact", "Compact"), wizard.layout == "single_page").clicked() {
                                wizard.layout = "single_page".to_string();
                            }
                        });
                                ui.add_space(6.0);
                                theme::multiline_field(ui, self.t("Toelichting", "Notes"), &mut wizard.notes, &pal, 2);
                        }
                    });
                });
                    });

                let chosen: Vec<crate::models::PrintJob> = wizard
                    .candidates
                    .iter()
                    .filter(|job| job.id.map(|id| wizard.checked.contains(&id)).unwrap_or(false))
                    .cloned()
                    .collect();
                let totals = calc::combine(&chosen, wizard.include_electricity, wizard.include_machine, wizard.include_extra);
                ui.add_space(10.0);
                if let Some(error) = &wizard.error {
                    ui.label(RichText::new(error).size(10.5).color(pal.danger));
                    ui.add_space(6.0);
                }
                egui::Frame::none()
                    .fill(pal.soft(pal.accent))
                    .rounding(12.0)
                    .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                theme::small_label(ui, self.t("Gekozen prints", "Chosen prints"), &pal);
                                ui.label(
                                    RichText::new(format!("{}/{}", chosen.len(), wizard.candidates.len()))
                                        .size(13.0)
                                        .family(theme::bold())
                                        .color(pal.text),
                                );
                            });
                            ui.add_space(20.0);
                            ui.vertical(|ui| {
                                theme::small_label(ui, self.t("Gewicht", "Weight"), &pal);
                                ui.label(
                                    RichText::new(format::grams(totals.grams))
                                        .size(13.0)
                                        .family(theme::bold())
                                        .color(pal.text),
                                );
                            });
                            ui.add_space(20.0);
                            ui.vertical(|ui| {
                                theme::small_label(ui, self.t("Totaal", "Total"), &pal);
                                ui.label(
                                    RichText::new(format::money(totals.total_cents))
                                        .size(18.0)
                                        .family(theme::bold())
                                        .color(pal.accent_dark),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if theme::primary(ui, &pal, self.t("PDF maken", "Make PDF")).clicked() {
                                    generate = true;
                                }
                                if theme::secondary(ui, &pal, self.t("Annuleren", "Cancel")).clicked() {
                                    close = true;
                                }
                            });
                        });
                    });
            } else if let Some(pending) = wizard.pending.as_ref() {
                ui.vertical_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(58.0), Sense::hover());
                    ui.painter().circle_filled(rect.center(), 29.0, pal.soft(pal.success));
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "\u{2713}",
                        egui::FontId::new(26.0, theme::bold()),
                        pal.success,
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(self.t("PDF is gemaakt", "PDF is ready"))
                            .size(18.0)
                            .family(theme::bold())
                            .color(pal.text),
                    );
                    ui.label(
                        RichText::new(format!(
                            "{}  \u{00b7}  {}",
                            pending.invoice.document_number,
                            format::money(pending.invoice.total_cents)
                        ))
                        .size(12.0)
                        .color(pal.muted),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(pending.pdf_path.display().to_string())
                            .size(10.0)
                            .color(pal.muted),
                    );
                    ui.add_space(12.0);
                    egui::Frame::none()
                        .fill(pal.surface_alt)
                        .rounding(10.0)
                        .inner_margin(egui::Margin::symmetric(16.0, 10.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(self.t(
                                    "De prints worden pas afgerond als je hieronder bevestigt. De PDF staat al klaar in de exportmap.",
                                    "The prints are settled only after you confirm below. The PDF is already in the export folder.",
                                ))
                                .size(10.5)
                                .color(pal.muted),
                            );
                        });
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if theme::secondary(ui, &pal, self.t("Terug", "Back")).clicked() {
                            back = true;
                        }
                        if theme::secondary(ui, &pal, self.t("Annuleren", "Cancel")).clicked() {
                            close = true;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::primary(ui, &pal, self.t("Rond af en markeer als betaald", "Settle and mark as paid")).clicked() {
                                commit = true;
                            }
                        });
                    });
                });
            }
        });

        if generate {
            self.wizard = Some(wizard);
            self.wizard_generate();
        } else if commit {
            self.wizard = Some(wizard);
            self.wizard_commit();
        } else if back {
            wizard.step = 0;
            wizard.pending = None;
            wizard.error = None;
            self.wizard = Some(wizard);
        } else if close {
            self.wizard = None;
        } else {
            self.wizard = Some(wizard);
        }
    }

    fn confirm_modal(&mut self, ctx: &egui::Context) {
        let Some(action) = self.confirm else { return };
        let pal = self.pal.clone();
        let (title, body) = match action {
            ConfirmAction::DeletePrint(_) => (
                self.t("Print verwijderen?", "Delete print?").to_string(),
                self.t(
                    "De print en de bijbehorende gegevens worden verwijderd. Dit kan niet ongedaan worden gemaakt.",
                    "The print and its data are deleted. This cannot be undone.",
                )
                .to_string(),
            ),
            ConfirmAction::DeleteFilament(_) => (
                self.t("Filament verwijderen?", "Delete filament?").to_string(),
                self.t(
                    "Het profiel verdwijnt. Bestaande prints bewaren hun eigen prijzen.",
                    "The profile disappears. Existing prints keep their own prices.",
                )
                .to_string(),
            ),
            ConfirmAction::DeleteProject(_) => (
                self.t("Project verwijderen?", "Delete project?").to_string(),
                self.t(
                    "De prints blijven bestaan, maar verliezen de koppeling met dit project.",
                    "The prints stay, but lose the link to this project.",
                )
                .to_string(),
            ),
            ConfirmAction::DeleteInvoice(_) => (
                self.t("Afrekening verwijderen?", "Delete statement?").to_string(),
                self.t(
                    "De gekoppelde prints staan daarna weer open. De PDF blijft op schijf staan.",
                    "The linked prints become open again. The PDF stays on disk.",
                )
                .to_string(),
            ),
            ConfirmAction::ResetDatabase => (
                self.t("Database wissen?", "Wipe database?").to_string(),
                self.t(
                    "Alle gegevens van PrintBill worden verwijderd: prints, projecten, filamenten, afrekeningen, documentnummers en instellingen. PDF-bestanden en back-ups op schijf blijven staan. Dit kan niet ongedaan worden gemaakt.",
                    "All PrintBill data is deleted: prints, projects, filaments, statements, document numbers and settings. PDF files and backups on disk stay in place. This cannot be undone.",
                )
                .to_string(),
            ),
        };
        let reset = matches!(action, ConfirmAction::ResetDatabase);
        let mut cancel = false;
        let mut confirm = false;
        modal(ctx, &pal, &title, &body, 460.0, |ui| {
            ui.horizontal_wrapped(|ui| {
                if theme::secondary(ui, &pal, self.t("Annuleren", "Cancel")).clicked() {
                    cancel = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = if reset {
                        self.t("Ja, alles wissen", "Yes, wipe everything")
                    } else {
                        self.t("Ja, verwijderen", "Yes, delete")
                    };
                    if theme::danger(ui, &pal, label).clicked() {
                        confirm = true;
                    }
                });
            });
        });
        if confirm {
            self.confirm_action();
        } else if cancel {
            self.confirm = None;
        }
    }
}

fn step_dot(ui: &mut egui::Ui, pal: &theme::Palette, number: i32, label: &str, active: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), Sense::hover());
    let color = if active { pal.accent } else { pal.muted };
    if active {
        ui.painter().circle_filled(rect.center(), 11.0, pal.accent);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            number.to_string(),
            egui::FontId::new(10.5, theme::bold()),
            Color32::WHITE,
        );
    } else {
        ui.painter().circle_stroke(rect.center(), 10.0, egui::Stroke::new(1.2, pal.border));
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            number.to_string(),
            egui::FontId::new(10.0, theme::bold()),
            pal.muted,
        );
    }
    ui.label(
        RichText::new(label)
            .size(11.0)
            .family(if active { theme::bold() } else { egui::FontFamily::Proportional })
            .color(color),
    );
}

pub fn _unused(_: Lang, _: &FilamentProfile) {}
