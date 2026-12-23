//! Reports: yearly overview, usage analysis, cost forecast, finance (Business)
//! and personal cost items. All figures come from the existing database.

use std::path::PathBuf;

use eframe::egui;
use egui::RichText;

use crate::app::{page_header, App, ConfirmAction, ToastKind};
use crate::format;
use crate::i18n::Lang;
use crate::models::*;
use crate::pages::widgets;
use crate::reports_pdf::{ReportDocument, ReportSection};
use crate::theme;

impl App {
    pub fn page_reports(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal.clone();
        let professional = self.settings.is_professional();
        let mut export_pdf = false;
        let mut export_csv = false;
        let mut year_changed = 0i32;
        let mut add_cost = false;
        let mut edit_cost: Option<i64> = None;
        let mut delete_cost: Option<i64> = None;

        page_header(
            ui,
            &pal,
            self.t("Rapporten", "Reports"),
            self.t(
                "Jaaroverzicht, verbruik, kostenvoorspelling en financiën",
                "Year overview, usage, cost forecast and finance",
            ),
            |ui| {
                if self.report_tab != 2 {
                    if theme::secondary(ui, &pal, self.t("CSV exporteren", "Export CSV")).clicked() {
                        export_csv = true;
                    }
                    if theme::primary(ui, &pal, self.t("PDF exporteren", "Export PDF")).clicked() {
                        export_pdf = true;
                    }
                }
            },
        );

        let tabs: Vec<&str> = if professional {
            vec![
                self.t("Jaaroverzicht", "Year overview"),
                self.t("Verbruik", "Usage"),
                self.t("Voorspelling", "Forecast"),
                self.t("Financieel", "Finance"),
            ]
        } else {
            vec![
                self.t("Jaaroverzicht", "Year overview"),
                self.t("Verbruik", "Usage"),
                self.t("Voorspelling", "Forecast"),
                self.t("Kostenposten", "Cost items"),
            ]
        };
        let current = self.report_tab.min(tabs.len() - 1);
        if let Some(tab) = widgets::tabs(ui, &pal, &tabs, current) {
            self.report_tab = tab;
        }
        ui.add_space(12.0);

        // Year selector is shared by the first three tabs.
        if self.report_tab < 3 {
            egui::Frame::none()
                .fill(pal.surface)
                .rounding(10.0)
                .stroke(egui::Stroke::new(1.0, pal.border))
                .inner_margin(egui::Margin::symmetric(14.0, 8.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(self.t("Jaar", "Year")).size(11.5).color(pal.muted));
                        if theme::secondary_small(ui, &pal, "-").clicked() {
                            year_changed = -1;
                        }
                        ui.label(
                            RichText::new(self.report_year.to_string())
                                .size(14.0)
                                .family(theme::bold())
                                .color(pal.text),
                        );
                        if theme::secondary_small(ui, &pal, "+").clicked() {
                            year_changed = 1;
                        }
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(format!(
                                "{} - {}",
                                self.t("bedragen in", "amounts in"),
                                self.settings.currency_code
                            ))
                            .size(10.5)
                            .color(pal.muted),
                        );
                    });
                });
            ui.add_space(12.0);
        }
        if year_changed != 0 {
            self.report_year = (self.report_year + year_changed).clamp(2000, 2100);
        }

        let year = self.report_year;
        let (from, to) = (self.report_from_date(year), self.report_to_date(year));
        let summary = self.db.period_summary(&from, &to);
        let previous_year = self.db.period_summary(&self.report_from_date(year - 1), &self.report_to_date(year - 1));
        let monthly = self.db.monthly_summaries(year);
        let invoices = self.db.year_invoice_count(year);

        match self.report_tab {
            0 => {
                widgets::metrics(
                    ui,
                    &pal,
                    &[
                        (self.t("Prints", "Prints"), summary.print_count.to_string(), None),
                        (self.t("Filament", "Filament"), format!("{} g", format::number(summary.grams, 0)), Some(pal.accent)),
                        (self.t("Materiaalkosten", "Material costs"), format::money(summary.material_cents), None),
                        (self.t("Elektriciteit", "Electricity"), format::money(summary.energy_cents), Some(pal.warning)),
                        (self.t("Bijkomende kosten", "Additional costs"), format::money(summary.extra_cents + summary.custom_cents), None),
                        (self.t("Totale printkosten", "Total print costs"), format::money(summary.total_cents), Some(pal.success)),
                        (self.t("Afrekeningen", "Statements"), invoices.to_string(), None),
                        (self.t("Printtijd", "Print time"), format::duration_for(summary.time_seconds, self.lang).to_string(), None),
                    ],
                );
                ui.add_space(14.0);
                let max_month = monthly.iter().map(|(_, s)| s.total_cents).max().unwrap_or(0).max(1) as f64;
                let labels: Vec<String> = (1..=12).map(|m| format::month_name(m, self.lang).chars().take(3).collect()).collect();
                let values: Vec<f64> = monthly.iter().map(|(_, s)| s.total_cents as f64 / 100.0).collect();
                ui.label(
                    RichText::new(format!("{} - {}", self.t("Kosten per maand", "Cost per month"), year))
                        .size(11.0)
                        .family(theme::bold())
                        .color(pal.muted),
                );
                ui.add_space(4.0);
                widgets::bar_chart(ui, &pal, &labels, &values, pal.accent, 150.0);
                let _ = max_month;
                ui.add_space(14.0);

                let headers = vec![
                    self.t("Maand", "Month").to_string(),
                    self.t("Prints", "Prints").to_string(),
                    self.t("Gram", "Grams").to_string(),
                    self.t("Materiaal", "Material").to_string(),
                    self.t("Elektriciteit", "Electricity").to_string(),
                    self.t("Overig", "Other").to_string(),
                    self.t("Totaal", "Total").to_string(),
                ];
                let rows: Vec<Vec<String>> = monthly
                    .iter()
                    .map(|(key, s)| {
                        vec![
                            format::month_label_for(key, self.lang),
                            s.print_count.to_string(),
                            format::number(s.grams, 0),
                            format::money(s.material_cents),
                            format::money(s.energy_cents),
                            format::money(s.extra_cents + s.custom_cents),
                            format::money(s.total_cents),
                        ]
                    })
                    .collect();
                widgets::table(ui, &pal, &headers, &[1.2, 0.7, 0.8, 1.3, 1.3, 1.1, 1.3], &rows, self.t("Geen gegevens voor dit jaar.", "No data for this year."));
                ui.add_space(14.0);

                theme::plain_card(&pal).show(ui, |ui| {
                    let full = ui.available_width();
                    theme::constrain_width(ui, (full - 28.0).max(160.0));
                    ui.label(
                        RichText::new(self.t("Vergelijking met vorig jaar", "Comparison with last year"))
                            .size(13.5)
                            .family(theme::bold())
                            .color(pal.text),
                    );
                    ui.add_space(6.0);
                    for (label, now, before) in [
                        (self.t("Printkosten", "Print costs"), summary.total_cents, previous_year.total_cents),
                        (self.t("Filamentverbruik (g)", "Filament usage (g)"), summary.grams.round() as i64, previous_year.grams.round() as i64),
                        (self.t("Aantal prints", "Print count"), summary.print_count, previous_year.print_count),
                    ] {
                        let delta = if before > 0 {
                            format!("{:+.1}%", (now - before) as f64 / before as f64 * 100.0)
                        } else if now > 0 {
                            self.t("nieuw", "new").to_string()
                        } else {
                            "-".to_string()
                        };
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(label).size(11.8).color(pal.muted));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(RichText::new(delta).size(11.8).family(theme::bold()).color(pal.text));
                                ui.label(RichText::new(format!("{} / {}", now, before)).size(11.0).color(pal.muted));
                            });
                        });
                    }
                });
            }
            1 => {
                let materials = self.db.consumption_by_material_range(&from, &to);
                let colors = self.db.consumption_by_color_range(&from, &to);
                let printers = self.db.printer_usage_range(&from, &to);
                widgets::metrics(
                    ui,
                    &pal,
                    &[
                        (self.t("Totaal verbruik", "Total usage"), format!("{} g", format::number(summary.grams, 0)), None),
                        (self.t("Elektriciteit", "Electricity"), format!("{} kWh", format::number(summary.energy_kwh, 2)), Some(pal.warning)),
                        (self.t("Elektriciteitskosten", "Electricity costs"), format::money(summary.energy_cents), None),
                        (self.t("Printtijd", "Print time"), format::duration_for(summary.time_seconds, self.lang).to_string(), None),
                    ],
                );
                ui.add_space(14.0);

                self.section_title(ui, &pal, self.t("Verbruik per materiaal", "Usage per material"));
                let headers = vec![
                    self.t("Materiaal", "Material").to_string(),
                    self.t("Gram", "Grams").to_string(),
                    self.t("Kosten", "Cost").to_string(),
                ];
                let rows: Vec<Vec<String>> = materials
                    .iter()
                    .map(|m| vec![m.material.clone(), format::number(m.grams, 0), format::money(m.cost_cents)])
                    .collect();
                widgets::table(ui, &pal, &headers, &[2.2, 1.0, 1.2], &rows, self.t("Geen verbruik in dit jaar.", "No usage in this year."));
                ui.add_space(14.0);

                self.section_title(ui, &pal, self.t("Verbruik per kleur", "Usage per colour"));
                let headers = vec![
                    self.t("Kleur", "Colour").to_string(),
                    self.t("Materiaal", "Material").to_string(),
                    self.t("Gram", "Grams").to_string(),
                    self.t("Kosten", "Cost").to_string(),
                ];
                let rows: Vec<Vec<String>> = colors
                    .iter()
                    .map(|c| {
                        vec![
                            format::color_label(&c.color_hex, self.lang),
                            c.material.clone(),
                            format::number(c.grams, 0),
                            format::money(c.cost_cents),
                        ]
                    })
                    .collect();
                let swatches: Vec<String> = colors.iter().map(|c| c.color_hex.clone()).collect();
                widgets::table_with_swatches(ui, &pal, &headers, &[1.3, 1.3, 1.0, 1.2], &rows, 0, &swatches, self.t("Geen kleurgegevens.", "No colour data."));
                ui.add_space(14.0);

                self.section_title(ui, &pal, self.t("Verbruik per printer", "Usage per printer"));
                let headers = vec![
                    self.t("Printer", "Printer").to_string(),
                    self.t("Prints", "Prints").to_string(),
                    self.t("Tijd", "Time").to_string(),
                    self.t("kWh", "kWh").to_string(),
                    self.t("Elektriciteit", "Electricity").to_string(),
                    self.t("Materiaal", "Material").to_string(),
                    self.t("Totaal", "Total").to_string(),
                ];
                let rows: Vec<Vec<String>> = printers
                    .iter()
                    .map(|p| {
                        vec![
                            p.printer_name.clone(),
                            p.print_count.to_string(),
                            format::duration_for(p.time_seconds, self.lang).to_string(),
                            format::number(p.energy_kwh, 2),
                            format::money(p.energy_cents),
                            format::money(p.material_cents),
                            format::money(p.total_cents),
                        ]
                    })
                    .collect();
                widgets::table(ui, &pal, &headers, &[1.7, 0.7, 1.0, 0.8, 1.1, 1.1, 1.1], &rows, self.t("Geen printergegevens in dit jaar.", "No printer data in this year."));
                ui.add_space(14.0);

                self.section_title(ui, &pal, format!("{} - {}", self.t("Maandvergelijking", "Month comparison"), year).as_str());
                let headers = vec![
                    self.t("Maand", "Month").to_string(),
                    self.t("Prints", "Prints").to_string(),
                    self.t("Gram", "Grams").to_string(),
                    self.t("Tijd", "Time").to_string(),
                    self.t("kWh", "kWh").to_string(),
                    self.t("Kosten", "Cost").to_string(),
                ];
                let rows: Vec<Vec<String>> = monthly
                    .iter()
                    .map(|(key, s)| {
                        vec![
                            format::month_label_for(key, self.lang),
                            s.print_count.to_string(),
                            format::number(s.grams, 0),
                            format::duration_for(s.time_seconds, self.lang).to_string(),
                            format::number(s.energy_kwh, 2),
                            format::money(s.total_cents),
                        ]
                    })
                    .collect();
                widgets::table(ui, &pal, &headers, &[1.3, 0.7, 0.9, 1.1, 0.8, 1.2], &rows, "-");
            }
            2 => {
                self.forecast_tab(ui, &pal, year);
            }
            3 if professional => {
                self.finance_tab(ui, &pal, &from, &to, summary.total_cents);
            }
            _ => {
                // Personal cost items.
                widgets::metrics(
                    ui,
                    &pal,
                    &[
                        (self.t("Kostenposten", "Cost items"), self.custom_costs.len().to_string(), None),
                        (self.t("Totaal", "Total"), format::money(self.db.custom_costs_total_cents()), Some(pal.warning)),
                    ],
                );
                ui.add_space(14.0);
                let headers = vec![
                    self.t("Naam", "Name").to_string(),
                    self.t("Datum", "Date").to_string(),
                    self.t("Bedrag", "Amount").to_string(),
                    self.t("Print", "Print").to_string(),
                    self.t("Project", "Project").to_string(),
                ];
                let rows: Vec<Vec<String>> = self
                    .custom_costs
                    .iter()
                    .map(|c| {
                        vec![
                            c.name.clone(),
                            format::date(&c.cost_date),
                            format::money(c.amount_cents),
                            if c.print_name.is_empty() { "-".to_string() } else { c.print_name.clone() },
                            if c.project_name.is_empty() { "-".to_string() } else { c.project_name.clone() },
                        ]
                    })
                    .collect();
                if let Some(index) = widgets::table(ui, &pal, &headers, &[1.8, 1.1, 1.1, 1.5, 1.3], &rows, self.t("Nog geen kostenposten.", "No cost items yet.")) {
                    edit_cost = self.custom_costs.get(index).and_then(|c| c.id);
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if theme::primary(ui, &pal, self.t("Nieuwe kostenpost", "New cost item")).clicked() {
                        add_cost = true;
                    }
                    if let Some(id) = edit_cost {
                        if theme::secondary(ui, &pal, self.t("Bewerken", "Edit")).clicked() {
                            edit_cost = Some(id);
                        } else {
                            edit_cost = None;
                        }
                        if theme::danger(ui, &pal, self.t("Verwijderen", "Delete")).clicked() {
                            delete_cost = Some(id);
                        }
                    }
                });
                if !self.custom_costs.is_empty() {
                    ui.add_space(8.0);
                    let mut detail_edit: Option<i64> = None;
                    let mut detail_delete: Option<i64> = None;
                    for cost in &self.custom_costs {
                        theme::plain_card(&pal).show(ui, |ui| {
                            let full = ui.available_width();
                            theme::constrain_width(ui, (full - 28.0).max(160.0));
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(&cost.name).size(13.0).family(theme::bold()).color(pal.text));
                                    ui.label(RichText::new(&cost.description).size(11.0).color(pal.muted));
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if theme::danger(ui, &pal, self.t("Verwijderen", "Delete")).clicked() {
                                        detail_delete = cost.id;
                                    }
                                    if theme::secondary_small(ui, &pal, self.t("Bewerken", "Edit")).clicked() {
                                        detail_edit = cost.id;
                                    }
                                    ui.label(RichText::new(format::money(cost.amount_cents)).size(13.0).family(theme::bold()).color(pal.text));
                                });
                            });
                        });
                        ui.add_space(6.0);
                    }
                    if let Some(id) = detail_edit {
                        edit_cost = Some(id);
                    }
                    if let Some(id) = detail_delete {
                        delete_cost = Some(id);
                    }
                }
            }
        }

        if export_pdf || export_csv {
            let result = if export_pdf {
                self.export_report_pdf(year, &summary, &previous_year, &monthly, invoices)
            } else {
                self.export_report_csv(year, &summary, &monthly)
            };
            match result {
                Ok(path) => self.toast(format!("{} {}", self.t("Geëxporteerd:", "Exported:"), path.display()), ToastKind::Success),
                Err(error) => self.toast(error, ToastKind::Error),
            }
        }
        if add_cost {
            self.open_cost_editor(None);
        }
        if let Some(id) = edit_cost {
            self.open_cost_editor(Some(id));
        }
        if let Some(id) = delete_cost {
            self.confirm = Some(ConfirmAction::DeleteCustomCost(id));
        }
    }

    fn section_title(&self, ui: &mut egui::Ui, pal: &theme::Palette, text: &str) {
        ui.label(RichText::new(text).size(13.5).family(theme::bold()).color(pal.text));
        ui.add_space(6.0);
    }

    fn forecast_tab(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, year: i32) {
        use chrono::Datelike;
        let now = chrono::Local::now();
        let current_key = now.format("%Y-%m").to_string();
        let monthly = self.db.monthly_summaries(year);
        let mut completed: Vec<(String, PeriodSummary)> = monthly
            .iter()
            .filter(|(key, s)| s.print_count > 0 && !(year == now.year() && key.as_str() >= current_key.as_str()))
            .cloned()
            .collect();
        if completed.len() > 3 {
            completed = completed.split_off(completed.len() - 3);
        }
        if completed.len() < 2 {
            theme::plain_card(pal).show(ui, |ui| {
                let full = ui.available_width();
                theme::constrain_width(ui, (full - 28.0).max(160.0));
                ui.label(
                    RichText::new(self.t("Onvoldoende historische gegevens", "Not enough historical data"))
                        .size(14.0)
                        .family(theme::bold())
                        .color(pal.text),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(self.t(
                        "Een betrouwbare voorspelling vraagt minstens twee afgeronde maanden met prints. Er worden geen cijfers getoond om schijnnauwkeurigheid te vermijden.",
                        "A reliable forecast needs at least two completed months with prints. No figures are shown to avoid false precision.",
                    ))
                    .size(11.8)
                    .color(pal.muted),
                );
            });
            return;
        }
        let count = completed.len() as f64;
        let avg = |f: &dyn Fn(&PeriodSummary) -> f64| completed.iter().map(|(_, s)| f(s)).sum::<f64>() / count;
        let material = avg(&|s| s.material_cents as f64) as i64;
        let energy = avg(&|s| s.energy_cents as f64) as i64;
        let other = avg(&|s| (s.extra_cents + s.custom_cents + s.machine_cents) as f64) as i64;
        let total = material + energy + other;
        let last = completed.last().map(|(_, s)| s.total_cents).unwrap_or(0);
        let delta = if last > 0 {
            format!("{:+.1}%", (total - last) as f64 / last as f64 * 100.0)
        } else {
            "-".to_string()
        };
        let current_actual = self.db.period_summary(&format!("{:04}-{:02}-01", now.year(), now.month()), &format!("{:04}-{:02}-{}", now.year(), now.month(), now.day()));

        widgets::metrics(
            ui,
            pal,
            &[
                (self.t("Verwachte filamentkosten", "Expected filament costs"), format::money(material), Some(pal.accent)),
                (self.t("Verwachte elektriciteitskosten", "Expected electricity costs"), format::money(energy), Some(pal.warning)),
                (self.t("Overige kosten", "Other costs"), format::money(other), None),
                (self.t("Verwachte totale printkosten", "Expected total print costs"), format::money(total), Some(pal.success)),
            ],
        );
        ui.add_space(12.0);
        theme::banner(pal, pal.info).show(ui, |ui| {
            let full = ui.available_width();
            theme::constrain_width(ui, (full - 26.0).max(160.0));
            ui.label(
                RichText::new(self.t(
                    "Schatting op basis van het gemiddelde van maximaal drie afgeronde maanden met prints. Dit is geen garantie en houdt geen rekening met toekomstige prijs- of tariefwijzigingen.",
                    "Estimate based on the average of up to three completed months with prints. This is not a guarantee and ignores future price or tariff changes.",
                ))
                .size(11.5)
                .color(pal.info),
            );
        });
        ui.add_space(12.0);
        theme::plain_card(pal).show(ui, |ui| {
            let full = ui.available_width();
            theme::constrain_width(ui, (full - 28.0).max(160.0));
            ui.label(RichText::new(self.t("Vergelijking", "Comparison")).size(13.0).family(theme::bold()).color(pal.text));
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "{}: {} ({})",
                    self.t("Verwachting deze maand", "Expected this month"),
                    format::money(total),
                    delta
                ))
                .size(12.0)
                .color(pal.ink_text()),
            );
            ui.label(
                RichText::new(format!(
                    "{}: {} ({}: {})",
                    self.t("Werkelijk deze maand tot vandaag", "Actual this month so far"),
                    format::money(current_actual.total_cents),
                    self.t("verwacht resterend", "expected remaining"),
                    format::money((total - current_actual.total_cents).max(0))
                ))
                .size(12.0)
                .color(pal.muted),
            );
            ui.label(
                RichText::new(format!(
                    "{}: {}",
                    self.t("Vorige maand", "Previous month"),
                    format::money(last)
                ))
                .size(12.0)
                .color(pal.muted),
            );
            ui.add_space(8.0);
            let headers = vec![
                self.t("Basis", "Basis").to_string(),
                self.t("Maand", "Month").to_string(),
                self.t("Materiaal", "Material").to_string(),
                self.t("Elektriciteit", "Electricity").to_string(),
                self.t("Totaal", "Total").to_string(),
            ];
            let rows: Vec<Vec<String>> = completed
                .iter()
                .map(|(key, s)| {
                    vec![
                        self.t("Afgeronde maand", "Completed month").to_string(),
                        format::month_label_for(key, self.lang),
                        format::money(s.material_cents),
                        format::money(s.energy_cents),
                        format::money(s.total_cents),
                    ]
                })
                .collect();
            widgets::table(ui, pal, &headers, &[1.4, 1.1, 1.1, 1.2, 1.1], &rows, "-");
        });
    }

    fn finance_tab(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, from: &str, to: &str, print_costs: i64) {
        let (excl, incl, outstanding, paid, costs, profit) = self.db.finance_summary(from, to);
        widgets::metrics(
            ui,
            pal,
            &[
                (self.t("Omzet (excl. btw)", "Revenue (excl. VAT)"), format::money(excl), Some(pal.success)),
                (self.t("Omzet (incl. btw)", "Revenue (incl. VAT)"), format::money(incl), None),
                (self.t("Kosten", "Costs"), format::money(costs), Some(pal.warning)),
                (self.t("Winst (excl. btw)", "Profit (excl. VAT)"), format::money(profit), Some(if profit >= 0 { pal.success } else { pal.danger })),
                (self.t("Openstaand", "Outstanding"), format::money(outstanding), Some(pal.danger)),
                (self.t("Ontvangen", "Received"), format::money(paid), None),
                (self.t("Printkosten jaar", "Print costs year"), format::money(print_costs), None),
                (self.t("Orders", "Orders"), self.orders.len().to_string(), None),
            ],
        );
        ui.add_space(14.0);

        self.section_title(ui, pal, self.t("Openstaande betalingen", "Outstanding payments"));
        let client_name = |invoice: &crate::models::Invoice| -> String {
            invoice
                .client_id
                .and_then(|id| self.clients.iter().find(|c| c.id == Some(id)))
                .map(|c| c.name.clone())
                .unwrap_or_else(|| invoice.customer_display_name())
        };
        let order_cost = |invoice: &crate::models::Invoice| -> i64 {
            invoice
                .order_id
                .and_then(|id| self.orders.iter().find(|o| o.id == Some(id)))
                .map(|o| o.cost_cents)
                .unwrap_or(invoice.material_cost_cents + invoice.energy_cost_cents + invoice.machine_cost_cents + invoice.extra_cost_cents)
        };
        let overdue_rows: Vec<Vec<String>> = self
            .invoices
            .iter()
            .filter(|i| i.payment_status != "paid" && i.outstanding_cents() > 0)
            .take(50)
            .map(|i| {
                vec![
                    i.document_number.clone(),
                    client_name(i),
                    format::money(i.grand_total_cents()),
                    format::money(i.outstanding_cents()),
                    if i.due_date.trim().is_empty() { i.created_at.get(0..10).unwrap_or("").to_string() } else { format::date(&i.due_date) },
                    if i.is_overdue() { self.t("Vervallen", "Overdue").to_string() } else { self.t("Open", "Open").to_string() },
                ]
            })
            .collect();
        let headers = vec![
            self.t("Nummer", "Number").to_string(),
            self.t("Klant", "Client").to_string(),
            self.t("Totaal", "Total").to_string(),
            self.t("Openstaand", "Outstanding").to_string(),
            self.t("Vervaldatum", "Due date").to_string(),
            self.t("Status", "Status").to_string(),
        ];
        widgets::table(ui, pal, &headers, &[1.1, 1.7, 1.1, 1.1, 1.1, 0.9], &overdue_rows, self.t("Geen openstaande betalingen.", "No outstanding payments."));
        ui.add_space(14.0);

        self.section_title(ui, pal, self.t("Resultaat per klant", "Result per client"));
        let mut per_client: std::collections::BTreeMap<String, (i64, i64, i64, i64)> = std::collections::BTreeMap::new();
        for invoice in self
            .invoices
            .iter()
            .filter(|i| i.payment_status != "cancelled" && i.created_at.get(0..4) == Some(to.get(0..4).unwrap_or("")))
        {
            let name = client_name(invoice);
            let entry = per_client.entry(name).or_default();
            let (line_excl, _, _) = invoice.vat_breakdown();
            entry.0 += line_excl;
            entry.1 += order_cost(invoice);
            entry.2 += invoice.outstanding_cents();
            entry.3 += 1;
        }
        let rows: Vec<Vec<String>> = per_client
            .iter()
            .map(|(name, (revenue, cost, open, count))| {
                vec![
                    name.clone(),
                    count.to_string(),
                    format::money(*revenue),
                    format::money(*cost),
                    format::money(revenue - cost),
                    format::money(*open),
                ]
            })
            .collect();
        let headers = vec![
            self.t("Klant", "Client").to_string(),
            self.t("Aantal", "Count").to_string(),
            self.t("Omzet", "Revenue").to_string(),
            self.t("Kosten", "Costs").to_string(),
            self.t("Winst", "Profit").to_string(),
            self.t("Openstaand", "Outstanding").to_string(),
        ];
        widgets::table(ui, pal, &headers, &[1.8, 0.6, 1.1, 1.1, 1.1, 1.1], &rows, self.t("Geen omzet in dit jaar.", "No revenue in this year."));
        ui.add_space(14.0);

        self.section_title(ui, pal, self.t("Orders", "Orders"));
        let rows: Vec<Vec<String>> = self
            .orders
            .iter()
            .filter(|o| o.order_date.get(0..4) == Some(to.get(0..4).unwrap_or("")) || o.order_date.is_empty())
            .map(|o| {
                let (excl, _, _) = o.vat_breakdown();
                vec![
                    o.order_number.clone(),
                    if o.client_name.is_empty() { "-".to_string() } else { o.client_name.clone() },
                    o.title.clone(),
                    o.status_label(self.lang).to_string(),
                    format::money(excl),
                    format::money(o.cost_cents),
                    format::money(excl - o.cost_cents),
                    o.invoice_number.clone(),
                ]
            })
            .collect();
        let headers = vec![
            self.t("Order", "Order").to_string(),
            self.t("Klant", "Client").to_string(),
            self.t("Titel", "Title").to_string(),
            self.t("Status", "Status").to_string(),
            self.t("Omzet", "Revenue").to_string(),
            self.t("Kosten", "Costs").to_string(),
            self.t("Winst", "Profit").to_string(),
            self.t("Factuur", "Invoice").to_string(),
        ];
        widgets::table(ui, pal, &headers, &[1.0, 1.3, 1.6, 0.9, 1.0, 1.0, 1.0, 1.0], &rows, self.t("Geen orders.", "No orders."));
    }

    fn export_report_pdf(
        &self,
        year: i32,
        summary: &PeriodSummary,
        previous: &PeriodSummary,
        monthly: &[(String, PeriodSummary)],
        invoices: i64,
    ) -> Result<PathBuf, String> {
        let lang = self.lang;
        let currency = self.settings.currency();
        let mut report = ReportDocument {
            title: format!("{} {}", self.t("Jaarrapport", "Annual report"), year),
            subtitle: format!("PrintBill - {} {}", self.t("bedragen in", "amounts in"), currency.code()),
            meta: vec![
                (self.t("Aantal prints", "Print count").to_string(), summary.print_count.to_string()),
                (self.t("Filamentverbruik", "Filament usage").to_string(), format!("{} g", format::number(summary.grams, 1))),
                (self.t("Materiaalkosten", "Material costs").to_string(), format::money(summary.material_cents)),
                (self.t("Elektriciteitskosten", "Electricity costs").to_string(), format::money(summary.energy_cents)),
                (self.t("Bijkomende kosten", "Additional costs").to_string(), format::money(summary.extra_cents + summary.custom_cents)),
                (self.t("Totale printkosten", "Total print costs").to_string(), format::money(summary.total_cents)),
                (self.t("Afrekeningen", "Statements").to_string(), invoices.to_string()),
                (self.t("Vorig jaar", "Previous year").to_string(), format::money(previous.total_cents)),
                (self.t("Elektriciteitsverbruik", "Electricity usage").to_string(), format!("{} kWh", format::number(summary.energy_kwh, 2))),
                (self.t("Printtijd", "Print time").to_string(), format::duration_for(summary.time_seconds, lang).to_string()),
            ],
            sections: Vec::new(),
            note: self.t("Schattingen en bedragen zijn afkomstig uit de lokale PrintBill-database.", "Estimates and amounts come from the local PrintBill database.").to_string(),
        };
        if self.settings.is_professional() {
            let (excl, incl, outstanding, paid, costs, profit) = self.db.finance_summary(&self.report_from_date(year), &self.report_to_date(year));
            report.sections.push(ReportSection {
                heading: self.t("Financieel overzicht", "Financial overview").to_string(),
                columns: vec![self.t("Post", "Item").to_string(), self.t("Bedrag", "Amount").to_string()],
                widths: vec![2.0, 1.0],
                rows: vec![
                    vec![self.t("Omzet exclusief btw", "Revenue excluding VAT").to_string(), format::money(excl)],
                    vec![self.t("Omzet inclusief btw", "Revenue including VAT").to_string(), format::money(incl)],
                    vec![self.t("Kosten", "Costs").to_string(), format::money(costs)],
                    vec![self.t("Winst exclusief btw", "Profit excluding VAT").to_string(), format::money(profit)],
                    vec![self.t("Openstaand", "Outstanding").to_string(), format::money(outstanding)],
                    vec![self.t("Ontvangen", "Received").to_string(), format::money(paid)],
                ],
                footer: Vec::new(),
            });
        }
        let month_rows: Vec<Vec<String>> = monthly
            .iter()
            .map(|(key, s)| {
                vec![
                    format::month_label_for(key, lang),
                    s.print_count.to_string(),
                    format::number(s.grams, 0),
                    format::money(s.material_cents),
                    format::money(s.energy_cents),
                    format::money(s.extra_cents + s.custom_cents),
                    format::money(s.total_cents),
                ]
            })
            .collect();
        report.sections.push(ReportSection {
            heading: self.t("Maandelijkse evolutie", "Monthly evolution").to_string(),
            columns: vec![
                self.t("Maand", "Month").to_string(),
                self.t("Prints", "Prints").to_string(),
                self.t("Gram", "Grams").to_string(),
                self.t("Materiaal", "Material").to_string(),
                self.t("Elektriciteit", "Electricity").to_string(),
                self.t("Overig", "Other").to_string(),
                self.t("Totaal", "Total").to_string(),
            ],
            widths: vec![1.2, 0.95, 0.8, 1.2, 1.3, 1.0, 1.2],
            rows: month_rows,
            footer: Vec::new(),
        });
        let materials = self.db.consumption_by_material_range(&self.report_from_date(year), &self.report_to_date(year));
        let rows: Vec<Vec<String>> = materials
            .iter()
            .map(|m| vec![m.material.clone(), format::number(m.grams, 0), format::money(m.cost_cents)])
            .collect();
        report.sections.push(ReportSection {
            heading: self.t("Verbruik per materiaal", "Usage per material").to_string(),
            columns: vec![self.t("Materiaal", "Material").to_string(), self.t("Gram", "Grams").to_string(), self.t("Kosten", "Cost").to_string()],
            widths: vec![2.0, 1.0, 1.2],
            rows,
            footer: Vec::new(),
        });
        let colors = self.db.consumption_by_color_range(&self.report_from_date(year), &self.report_to_date(year));
        let rows: Vec<Vec<String>> = colors
            .iter()
            .map(|c| {
                vec![
                    format::color_label(&c.color_hex, lang),
                    c.material.clone(),
                    format::number(c.grams, 0),
                    format::money(c.cost_cents),
                ]
            })
            .collect();
        report.sections.push(ReportSection {
            heading: self.t("Verbruik per kleur", "Usage per colour").to_string(),
            columns: vec![
                self.t("Kleur", "Colour").to_string(),
                self.t("Materiaal", "Material").to_string(),
                self.t("Gram", "Grams").to_string(),
                self.t("Kosten", "Cost").to_string(),
            ],
            widths: vec![1.6, 1.4, 1.0, 1.2],
            rows,
            footer: Vec::new(),
        });
        let word = match lang {
            Lang::Nl => "Rapport",
            Lang::En => "Report",
            Lang::Fr => "Rapport",
            Lang::De => "Bericht",
            Lang::Es => "Informe",
        };
        let stem = format!("PrintBill_{word}_{year}_{}", chrono::Local::now().format("%Y%m%d_%H%M%S"));
        crate::reports_pdf::generate_report_pdf(&report, &PathBuf::from(&self.settings.export_folder), &stem, lang, &self.settings.pdf_profile(), currency)
    }

    fn export_report_csv(&self, year: i32, summary: &PeriodSummary, monthly: &[(String, PeriodSummary)]) -> Result<PathBuf, String> {
        let mut rows: Vec<Vec<String>> = Vec::new();
        rows.push(vec![format!("PrintBill {} {year}", self.t("Jaarrapport", "Annual report"))]);
        rows.push(vec![self.t("Van", "From").to_string(), self.report_from_date(year), self.t("Tot", "To").to_string(), self.report_to_date(year)]);
        rows.push(vec![self.t("Valuta", "Currency").to_string(), self.settings.currency_code.clone()]);
        rows.push(vec![self.t("Aantal prints", "Print count").to_string(), summary.print_count.to_string()]);
        rows.push(vec![self.t("Filamentverbruik (g)", "Filament usage (g)").to_string(), format::number(summary.grams, 2)]);
        rows.push(vec![self.t("Materiaalkosten", "Material costs").to_string(), format::money_plain(summary.material_cents)]);
        rows.push(vec![self.t("Elektriciteitskosten", "Electricity costs").to_string(), format::money_plain(summary.energy_cents)]);
        rows.push(vec![self.t("Bijkomende kosten", "Additional costs").to_string(), format::money_plain(summary.extra_cents)]);
        rows.push(vec![self.t("Eigen kostenposten", "Custom cost items").to_string(), format::money_plain(summary.custom_cents)]);
        rows.push(vec![self.t("Totale printkosten", "Total print costs").to_string(), format::money_plain(summary.total_cents)]);
        rows.push(Vec::new());
        rows.push(vec![
            self.t("Maand", "Month").to_string(),
            self.t("Prints", "Prints").to_string(),
            self.t("Gram", "Grams").to_string(),
            self.t("Materiaal", "Material").to_string(),
            self.t("Elektriciteit", "Electricity").to_string(),
            self.t("Overig", "Other").to_string(),
            self.t("Totaal", "Total").to_string(),
            self.t("Tijd", "Time").to_string(),
        ]);
        for (key, s) in monthly {
            rows.push(vec![
                format::month_label_for(key, self.lang),
                s.print_count.to_string(),
                format::number(s.grams, 2),
                format::money_plain(s.material_cents),
                format::money_plain(s.energy_cents),
                format::money_plain(s.extra_cents + s.custom_cents),
                format::money_plain(s.total_cents),
                s.time_seconds.to_string(),
            ]);
        }
        rows.push(Vec::new());
        rows.push(vec![
            self.t("Kleur", "Colour").to_string(),
            self.t("Materiaal", "Material").to_string(),
            self.t("Gram", "Grams").to_string(),
            self.t("Kleurcode", "Colour code").to_string(),
            self.t("Kosten", "Cost").to_string(),
        ]);
        for c in self.db.consumption_by_color_range(&self.report_from_date(year), &self.report_to_date(year)) {
            rows.push(vec![
                format::color_label(&c.color_hex, self.lang),
                c.material.clone(),
                format::number(c.grams, 2),
                c.color_hex.clone(),
                format::money_plain(c.cost_cents),
            ]);
        }
        let word = match self.lang {
            Lang::Nl => "Rapport",
            Lang::En => "Report",
            Lang::Fr => "Rapport",
            Lang::De => "Bericht",
            Lang::Es => "Informe",
        };
        let path = PathBuf::from(&self.settings.export_folder)
            .join(format!("PrintBill_{word}_{year}_{}.csv", chrono::Local::now().format("%Y%m%d_%H%M%S")));
        widgets::write_csv(&path, &rows)?;
        Ok(path)
    }
}

