//! Reports: yearly overview, usage analysis, cost forecast, finance (Business)
//! and personal cost items. All figures come from the existing database.

use std::path::PathBuf;

use eframe::egui;
use egui::RichText;

use crate::app::{page_header, App, ConfirmAction, ToastKind};
use crate::format;
use crate::i18n::Lang;
use crate::models::*;
use crate::pages::charts::{self, Columns, Figure, Rank, Series, Unit};
use crate::pages::widgets;
use crate::reports_pdf::{ReportDocument, ReportSection};
use crate::theme;

/// Everything the report tabs show for one year. Kept for a moment, so moving
/// the mouse over a chart does not query the database again for every frame.
pub struct ReportData {
    year: i32,
    loaded: std::time::Instant,
    summary: PeriodSummary,
    /// The same days of the year before, so a running year compares fairly.
    before: PeriodSummary,
    monthly: Vec<(String, PeriodSummary)>,
    monthly_before: Vec<(String, PeriodSummary)>,
    materials: Vec<MaterialUsage>,
    colors: Vec<ColorUsage>,
    printers: Vec<PrinterUsage>,
    projects: Vec<(String, i64, i64)>,
    days: std::collections::BTreeMap<String, (i64, i64)>,
    /// Last months up to and including the current one.
    recent: Vec<(String, PeriodSummary)>,
    invoices: Vec<Invoice>,
    invoice_count: i64,
    /// Per month: revenue, costs, invoiced including VAT and received.
    finance: Vec<(i64, i64, i64, i64)>,
}

/// Machine rate, fixed amounts and own cost items together.
fn other_cents(s: &PeriodSummary) -> i64 {
    (s.total_cents - s.material_cents - s.energy_cents).max(0)
}

fn running_total(values: impl Iterator<Item = i64>) -> Vec<f64> {
    values
        .scan(0i64, |sum, value| {
            *sum += value;
            Some(*sum as f64)
        })
        .collect()
}

impl App {
    fn load_report(&self, year: i32) -> ReportData {
        use chrono::Datelike;
        let today = chrono::Local::now().date_naive();
        let (from, to) = (self.report_from_date(year), self.report_to_date(year));
        let before_to = if year == today.year() {
            format!("{:04}-{}", year - 1, today.format("%m-%d"))
        } else {
            self.report_to_date(year - 1)
        };
        let finance = (1..=12)
            .map(|month| {
                let key = format!("{year:04}-{month:02}");
                let (excl, incl, _, paid, costs, _) = self.db.finance_summary(&format!("{key}-01"), &format!("{key}-31"));
                (excl, costs, incl, paid)
            })
            .collect();
        ReportData {
            year,
            loaded: std::time::Instant::now(),
            summary: self.db.period_summary(&from, &to),
            before: self.db.period_summary(&self.report_from_date(year - 1), &before_to),
            monthly: self.db.monthly_summaries(year),
            monthly_before: self.db.monthly_summaries(year - 1),
            materials: self.db.consumption_by_material_range(&from, &to),
            colors: self.db.consumption_by_color_range(&from, &to),
            printers: self.db.printer_usage_range(&from, &to),
            projects: self.db.costs_by_project(&from, &to),
            days: self.db.prints_per_day(&from, &to),
            recent: self.db.recent_months(7),
            invoices: self.db.list_invoices(""),
            invoice_count: self.db.year_invoice_count(year),
            finance,
        }
    }

    pub fn page_reports(&mut self, ui: &mut egui::Ui) {
        use chrono::Datelike;
        let pal = self.pal.clone();
        let this_year = chrono::Local::now().year();
        let year = self.report_year;
        let mut year_changed = 0i32;
        let mut export_pdf = false;
        let mut export_csv = false;
        let mut add_cost = false;
        self.report_tab = self.report_tab.min(4);
        let tab = self.report_tab;

        page_header(
            ui,
            &pal,
            self.t("Rapporten", "Reports"),
            self.t("Waar je geld en filament naartoe gaan", "Where your money and filament go"),
            |ui| match tab {
                4 => add_cost = theme::primary(ui, &pal, self.t("Nieuwe kostenpost", "New cost item")).clicked(),
                2 => {}
                _ => {
                    export_pdf = theme::primary(ui, &pal, self.t("PDF exporteren", "Export PDF")).clicked();
                    export_csv = theme::secondary(ui, &pal, self.t("CSV exporteren", "Export CSV")).clicked();
                    ui.add_space(12.0);
                    // Fixed order: the header runs right to left when wide.
                    ui.allocate_ui_with_layout(egui::vec2(124.0, 36.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if theme::secondary(ui, &pal, "\u{2039}").on_hover_text(self.t("Vorig jaar", "Previous year")).clicked() {
                            year_changed = -1;
                        }
                        ui.label(RichText::new(year.to_string()).size(16.0).family(theme::bold()).color(pal.text));
                        ui.add_enabled_ui(year < this_year, |ui| {
                            if theme::secondary(ui, &pal, "\u{203a}").on_hover_text(self.t("Volgend jaar", "Next year")).clicked() {
                                year_changed = 1;
                            }
                        });
                    });
                }
            },
        );

        let tabs = [
            self.t("Jaaroverzicht", "Year overview"),
            self.t("Verbruik", "Usage"),
            self.t("Voorspelling", "Forecast"),
            self.t("Financieel", "Finance"),
            self.t("Kostenposten", "Cost items"),
        ];
        if let Some(chosen) = widgets::tabs(ui, &pal, &tabs, tab) {
            self.report_tab = chosen;
        }
        ui.add_space(12.0);

        let data = match self.report_data.take() {
            Some(data) if data.year == year && data.loaded.elapsed().as_secs() < 3 => data,
            _ => self.load_report(year),
        };
        match self.report_tab {
            0 => self.year_tab(ui, &pal, &data),
            1 => self.usage_tab(ui, &pal, &data),
            2 => self.forecast_tab(ui, &pal, &data),
            3 => self.finance_tab(ui, &pal, &data),
            _ => self.cost_items_tab(ui, &pal),
        }

        if export_pdf || export_csv {
            let result = if export_pdf {
                let previous = self.db.period_summary(&self.report_from_date(year - 1), &self.report_to_date(year - 1));
                self.export_report_pdf(year, &data.summary, &previous, &data.monthly, data.invoice_count)
            } else {
                self.export_report_csv(year, &data.summary, &data.monthly)
            };
            match result {
                Ok(path) => self.toast(format!("{} {}", self.t("Geëxporteerd:", "Exported:"), path.display()), ToastKind::Success),
                Err(error) => self.toast(error, ToastKind::Error),
            }
        }
        self.report_data = Some(data);
        if year_changed != 0 {
            self.report_year = (year + year_changed).clamp(2000, this_year);
        }
        if add_cost {
            self.open_cost_editor(None);
        }
    }

    fn month_names(&self, months: &[(String, PeriodSummary)]) -> Vec<String> {
        months
            .iter()
            .map(|(key, _)| format::month_label_for(key, self.lang).split(' ').next().unwrap_or("").to_string())
            .collect()
    }

    /// Material, electricity and other costs as chart series.
    pub fn cost_series(&self, pal: &theme::Palette, months: &[(String, PeriodSummary)]) -> [Series; 3] {
        let [material, energy, other] = charts::series_colors(pal);
        let values = |pick: fn(&PeriodSummary) -> i64| months.iter().map(|(_, s)| pick(s) as f64).collect();
        [
            Series::new(self.t("Materiaal", "Material"), material, values(|s| s.material_cents)),
            Series::new(self.t("Elektriciteit", "Electricity"), energy, values(|s| s.energy_cents)),
            Series::new(self.t("Overig", "Other"), other, values(other_cents)),
        ]
    }

    fn year_tab(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, data: &ReportData) {
        use chrono::Datelike;
        let year = data.year;
        let now = chrono::Local::now();
        let running = year == now.year();
        // Months that still have to come are not zero, they are unknown.
        let known = if running { now.month() as usize } else { 12 };
        let against = format!("{} {}", self.t("t.o.v.", "vs"), year - 1);
        let (sum, before) = (&data.summary, &data.before);
        let trend = |pick: fn(&PeriodSummary) -> f64| data.monthly.iter().take(known).map(|(_, s)| pick(s)).collect::<Vec<f64>>();
        charts::figures(
            ui,
            pal,
            &[
                Figure {
                    label: self.t("Totale printkosten", "Total print costs"),
                    value: format::money(sum.total_cents),
                    note: charts::change(sum.total_cents as f64, before.total_cents as f64, &against),
                    trend: trend(|s| s.total_cents as f64),
                },
                Figure {
                    label: self.t("Prints", "Prints"),
                    value: sum.print_count.to_string(),
                    note: charts::change(sum.print_count as f64, before.print_count as f64, &against),
                    trend: trend(|s| s.print_count as f64),
                },
                Figure {
                    label: self.t("Filament", "Filament"),
                    value: format::grams(sum.grams),
                    note: charts::change(sum.grams, before.grams, &against),
                    trend: trend(|s| s.grams),
                },
                Figure {
                    label: self.t("Printtijd", "Print time"),
                    value: format::duration_for(sum.time_seconds, self.lang).to_string(),
                    note: charts::change(sum.time_seconds as f64, before.time_seconds as f64, &against),
                    trend: trend(|s| s.time_seconds as f64),
                },
            ],
        );
        ui.add_space(10.0);

        let labels = self.month_names(&data.monthly);
        let series = self.cost_series(pal, &data.monthly);
        let parts: Vec<(String, egui::Color32, f64)> =
            series.iter().map(|s| (s.name.clone(), s.color, s.values.iter().sum::<f64>())).collect();
        let average = if sum.print_count > 0 {
            format!("{} {}", format::money(sum.total_cents / sum.print_count), self.t("gemiddeld per print", "average per print"))
        } else {
            String::new()
        };
        charts::pair(
            ui,
            0.64,
            |ui| {
                charts::panel(ui, pal, self.t("Kosten per maand", "Cost per month"), "", |ui| {
                    charts::columns(ui, pal, &labels, &series, Columns::Stacked, Unit::Money, 246.0, None);
                });
            },
            |ui| {
                charts::panel(ui, pal, self.t("Waar het geld naartoe gaat", "Where the money goes"), &average, |ui| {
                    charts::donut(ui, pal, &parts, Unit::Money, self.t("totaal", "total"), 164.0);
                });
            },
        );

        let lines = [
            Series::new(&year.to_string(), pal.accent, running_total(data.monthly.iter().take(known).map(|(_, s)| s.total_cents))),
            Series::new(&(year - 1).to_string(), theme::mix(pal.muted, pal.surface, 0.75), running_total(data.monthly_before.iter().map(|(_, s)| s.total_cents))),
        ];
        let compare = if data.monthly_before.iter().any(|(_, s)| s.total_cents > 0) { 2 } else { 1 };
        let projects: Vec<Rank> = data
            .projects
            .iter()
            .map(|(name, count, cents)| Rank {
                name: if name.is_empty() { self.t("Zonder project", "No project").to_string() } else { name.clone() },
                hex: None,
                value: *cents as f64,
                note: format!("{count} {}", if *count == 1 { self.t("print", "print") } else { self.t("prints", "prints") }),
            })
            .collect();
        charts::pair(
            ui,
            0.64,
            |ui| {
                charts::panel(ui, pal, self.t("Oplopend totaal", "Running total"), self.t("Alles wat je dit jaar tot en met elke maand hebt uitgegeven", "Everything spent this year up to and including each month"), |ui| {
                    charts::lines(ui, pal, &labels, &lines[..compare], Unit::Money, 200.0);
                });
            },
            |ui| {
                charts::panel(ui, pal, self.t("Kosten per project", "Cost per project"), "", |ui| charts::ranking(ui, pal, &projects, Unit::Money, 5));
            },
        );

        let active = data.days.len();
        let best = data.days.iter().max_by_key(|(_, day)| day.0);
        let note = match best {
            Some((day, (count, _))) => format!(
                "{active} {}  \u{00b7}  {} {} ({count})",
                self.t("dagen geprint", "days with prints"),
                self.t("drukste dag:", "busiest day:"),
                format::date_long(day, self.lang)
            ),
            None => String::new(),
        };
        charts::panel(ui, pal, self.t("Printkalender", "Print calendar"), &note, |ui| charts::calendar(ui, pal, year, &data.days));
        ui.add_space(22.0);

        widgets::section(ui, pal, self.t("Per maand", "By month"));
        let headers = vec![
            self.t("Maand", "Month").to_string(),
            self.t("Prints", "Prints").to_string(),
            self.t("Gram", "Grams").to_string(),
            self.t("Tijd", "Time").to_string(),
            self.t("Materiaal", "Material").to_string(),
            self.t("Elektriciteit", "Electricity").to_string(),
            self.t("Overig", "Other").to_string(),
            self.t("Totaal", "Total").to_string(),
        ];
        let rows: Vec<Vec<String>> = data
            .monthly
            .iter()
            .filter(|(_, s)| s.print_count > 0)
            .map(|(key, s)| {
                vec![
                    format::month_label_for(key, self.lang),
                    s.print_count.to_string(),
                    format::number(s.grams, 0),
                    format::duration_for(s.time_seconds, self.lang).to_string(),
                    format::money(s.material_cents),
                    format::money(s.energy_cents),
                    format::money(other_cents(s)),
                    format::money(s.total_cents),
                ]
            })
            .collect();
        widgets::table(ui, pal, &headers, &[1.1, 0.7, 0.8, 1.2, 1.1, 1.1, 1.0, 1.1], &rows, self.t("Geen gegevens voor dit jaar.", "No data for this year."));
    }

    fn usage_tab(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, data: &ReportData) {
        let sum = &data.summary;
        let prints = sum.print_count.max(1);
        let kwh_price = if sum.energy_kwh > 0.0 && sum.energy_cents > 0 { format!("{} / kWh", format::money((sum.energy_cents as f64 / sum.energy_kwh).round() as i64)) } else { String::new() };
        let gram_price = if sum.grams > 0.0 { format!("{} / kg", format::money((sum.material_cents as f64 * 1000.0 / sum.grams).round() as i64)) } else { String::new() };
        let trend = |pick: fn(&PeriodSummary) -> f64| data.monthly.iter().map(|(_, s)| pick(s)).collect::<Vec<f64>>();
        charts::figures(
            ui,
            pal,
            &[
                Figure { label: self.t("Filament", "Filament"), value: format::grams(sum.grams), note: gram_price, trend: trend(|s| s.grams) },
                Figure {
                    label: self.t("Gemiddeld per print", "Average per print"),
                    value: format::grams(sum.grams / prints as f64),
                    note: format::duration_for(sum.time_seconds / prints, self.lang).to_string(),
                    trend: Vec::new(),
                },
                Figure {
                    label: self.t("Elektriciteit", "Electricity"),
                    value: format!("{} kWh", format::number(sum.energy_kwh, 1)),
                    note: kwh_price,
                    trend: trend(|s| s.energy_kwh),
                },
                Figure {
                    label: self.t("Printtijd", "Print time"),
                    value: format::duration_for(sum.time_seconds, self.lang).to_string(),
                    note: format!("{} {}", sum.print_count, self.t("prints", "prints")),
                    trend: trend(|s| s.time_seconds as f64),
                },
            ],
        );
        ui.add_space(10.0);

        let labels = self.month_names(&data.monthly);
        let single = |pick: fn(&PeriodSummary) -> f64| [Series::new("", pal.accent, data.monthly.iter().map(|(_, s)| pick(s)).collect())];
        let mut grams = single(|s| s.grams);
        grams[0].name = self.t("Filament", "Filament").to_string();
        let mut hours = single(|s| s.time_seconds as f64);
        hours[0].name = self.t("Printtijd", "Print time").to_string();
        charts::pair(
            ui,
            0.5,
            |ui| {
                charts::panel(ui, pal, self.t("Filament per maand", "Filament per month"), "", |ui| {
                    charts::columns(ui, pal, &labels, &grams, Columns::Stacked, Unit::Grams, 196.0, None);
                });
            },
            |ui| {
                charts::panel(ui, pal, self.t("Printuren per maand", "Print hours per month"), "", |ui| {
                    charts::columns(ui, pal, &labels, &hours, Columns::Stacked, Unit::Time, 196.0, None);
                });
            },
        );
        let (materials, colors) = self.usage_ranks(&data.materials, &data.colors);
        charts::pair(
            ui,
            0.5,
            |ui| charts::panel(ui, pal, self.t("Verbruik per materiaal", "Usage per material"), "", |ui| charts::ranking(ui, pal, &materials, Unit::Grams, 8)),
            |ui| charts::panel(ui, pal, self.t("Verbruik per kleur", "Usage per colour"), "", |ui| charts::ranking(ui, pal, &colors, Unit::Grams, 8)),
        );
        ui.add_space(8.0);

        widgets::section(ui, pal, self.t("Verbruik per printer", "Usage per printer"));
        let headers = vec![
            self.t("Printer", "Printer").to_string(),
            self.t("Prints", "Prints").to_string(),
            self.t("Tijd", "Time").to_string(),
            self.t("kWh", "kWh").to_string(),
            self.t("Elektriciteit", "Electricity").to_string(),
            self.t("Materiaal", "Material").to_string(),
            self.t("Totaal", "Total").to_string(),
        ];
        let rows: Vec<Vec<String>> = data
            .printers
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
        widgets::table(ui, pal, &headers, &[1.7, 0.7, 1.0, 0.8, 1.1, 1.1, 1.1], &rows, self.t("Geen printergegevens in dit jaar.", "No printer data in this year."));
    }

    /// Usage per material and per colour, ready for a ranking chart.
    pub fn usage_ranks(&self, materials: &[MaterialUsage], colors: &[ColorUsage]) -> (Vec<Rank>, Vec<Rank>) {
        let materials = materials
            .iter()
            .map(|m| Rank { name: m.material.clone(), hex: None, value: m.grams, note: format::money(m.cost_cents) })
            .collect();
        let colors = colors
            .iter()
            .map(|c| Rank {
                name: format!("{}  \u{00b7}  {}", format::color_label(&c.color_hex, self.lang), c.material),
                hex: Some(c.color_hex.clone()),
                value: c.grams,
                note: format::money(c.cost_cents),
            })
            .collect();
        (materials, colors)
    }

    fn forecast_tab(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, data: &ReportData) {
        use chrono::Datelike;
        let Some(((current_key, current), past)) = data.recent.split_last() else { return };
        let basis: Vec<&(String, PeriodSummary)> = past.iter().rev().filter(|(_, s)| s.print_count > 0).take(3).collect();
        if basis.len() < 2 {
            ui.add_space(20.0);
            ui.label(RichText::new(self.t("Onvoldoende historische gegevens", "Not enough historical data")).size(17.0).family(theme::bold()).color(pal.text));
            ui.add(
                egui::Label::new(
                    RichText::new(self.t(
                        "Een betrouwbare voorspelling vraagt minstens twee afgeronde maanden met prints. Er worden geen cijfers getoond om schijnnauwkeurigheid te vermijden.",
                        "A reliable forecast needs at least two completed months with prints. No figures are shown to avoid false precision.",
                    ))
                    .size(13.0)
                    .color(pal.muted),
                )
                .wrap(),
            );
            return;
        }
        let average = |pick: fn(&PeriodSummary) -> f64| basis.iter().map(|(_, s)| pick(s)).sum::<f64>() / basis.len() as f64;
        let expected = PeriodSummary {
            grams: average(|s| s.grams),
            material_cents: average(|s| s.material_cents as f64).round() as i64,
            energy_cents: average(|s| s.energy_cents as f64).round() as i64,
            total_cents: average(|s| s.total_cents as f64).round() as i64,
            ..Default::default()
        };
        let stock: f64 = self.db.list_filaments("").iter().filter(|f| f.status == "active").map(|f| f.remaining_or_weight()).sum();
        let lasts = if expected.grams > 0.0 { format!("{} {}", format::number(stock / expected.grams, 1), self.t("maanden", "months")) } else { "-".to_string() };
        charts::figures(
            ui,
            pal,
            &[
                Figure {
                    label: self.t("Verwacht per maand", "Expected per month"),
                    value: format::money(expected.total_cents),
                    note: format!("{} {} {}", self.t("gemiddelde van", "average of"), basis.len(), self.t("maanden", "months")),
                    trend: past.iter().map(|(_, s)| s.total_cents as f64).collect(),
                },
                Figure {
                    label: self.t("Deze maand tot nu toe", "This month so far"),
                    value: format::money(current.total_cents),
                    note: format!("{} {}", format::money((expected.total_cents - current.total_cents).max(0)), self.t("verwacht resterend", "expected remaining")),
                    trend: Vec::new(),
                },
                Figure {
                    label: self.t("Verwacht filament", "Expected filament"),
                    value: format::grams(expected.grams),
                    note: format::money(expected.material_cents),
                    trend: past.iter().map(|(_, s)| s.grams).collect(),
                },
                Figure { label: self.t("Voorraad reikt nog", "Stock lasts for"), value: lasts, note: format!("{} {}", format::grams(stock), self.t("op voorraad", "in stock")), trend: Vec::new() },
            ],
        );
        ui.add_space(10.0);

        // Six months behind, this month, and three expected months ahead.
        let mut months = data.recent.clone();
        let soft = months.len();
        let start = chrono::NaiveDate::parse_from_str(&format!("{current_key}-01"), "%Y-%m-%d").unwrap_or_default();
        for ahead in 1..=3 {
            let date = start.checked_add_months(chrono::Months::new(ahead)).unwrap_or(start);
            months.push((format!("{:04}-{:02}", date.year(), date.month()), expected.clone()));
        }
        let labels = self.month_names(&months);
        let series = self.cost_series(pal, &months);
        charts::panel(
            ui,
            pal,
            self.t("Kosten en verwachting", "Costs and forecast"),
            self.t("De lichte kolommen zijn een schatting", "The lighter columns are an estimate"),
            |ui| charts::columns(ui, pal, &labels, &series, Columns::Stacked, Unit::Money, 280.0, Some(soft)),
        );
        ui.add_space(12.0);
        ui.add(
            egui::Label::new(
                RichText::new(self.t(
                    "Schatting op basis van het gemiddelde van maximaal drie afgeronde maanden met prints. Dit is geen garantie en houdt geen rekening met toekomstige prijs- of tariefwijzigingen.",
                    "Estimate based on the average of up to three completed months with prints. This is not a guarantee and ignores future price or tariff changes.",
                ))
                .size(12.0)
                .color(pal.muted),
            )
            .wrap(),
        );
    }

    fn finance_tab(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, data: &ReportData) {
        let professional = self.settings.is_professional();
        let year = data.year.to_string();
        let (excl, incl, outstanding, paid, _, profit) = self.db.finance_summary(&self.report_from_date(data.year), &self.report_to_date(data.year));
        let trend = |pick: fn(&(i64, i64, i64, i64)) -> i64| data.finance.iter().map(|m| pick(m).max(0) as f64).collect::<Vec<f64>>();
        let share = |part: i64, whole: i64, text: &str| if whole > 0 { format!("{}% {text}", format::number(part as f64 / whole as f64 * 100.0, 0)) } else { String::new() };
        let received = Figure { label: self.t("Ontvangen", "Received"), value: format::money(paid), note: share(paid, incl, self.t("van alles wat is afgerekend", "of all statements")), trend: trend(|m| m.3) };
        let open_count = data.invoices.iter().filter(|i| i.created_at.starts_with(&year) && i.payment_status != "cancelled" && i.outstanding_cents() > 0).count();
        let open = Figure {
            label: self.t("Openstaand", "Outstanding"),
            value: format::money(outstanding),
            note: if open_count > 0 { format!("{open_count} {}", if open_count == 1 { self.t("afrekening", "statement") } else { self.t("afrekeningen", "statements") }) } else { self.t("Alles is betaald", "Everything is paid").to_string() },
            trend: Vec::new(),
        };
        if professional {
            charts::figures(
                ui,
                pal,
                &[
                    Figure { label: self.t("Omzet (excl. btw)", "Revenue (excl. VAT)"), value: format::money(excl), note: format!("{} {}", format::money(incl), self.t("incl. btw", "incl. VAT")), trend: trend(|m| m.0) },
                    Figure { label: self.t("Winst (excl. btw)", "Profit (excl. VAT)"), value: format::money(profit), note: share(profit, excl, self.t("marge", "margin")), trend: trend(|m| m.0 - m.1) },
                    received,
                    open,
                ],
            );
        } else {
            charts::figures(
                ui,
                pal,
                &[
                    Figure { label: self.t("Printkosten", "Print costs"), value: format::money(data.summary.total_cents), note: format!("{} {}", data.summary.print_count, self.t("prints", "prints")), trend: data.monthly.iter().map(|(_, s)| s.total_cents as f64).collect() },
                    Figure { label: self.t("Afgerekend", "Billed"), value: format::money(incl), note: format!("{} {}", data.invoice_count, if data.invoice_count == 1 { self.t("afrekening", "statement") } else { self.t("afrekeningen", "statements") }), trend: trend(|m| m.2) },
                    received,
                    open,
                ],
            );
        }
        ui.add_space(10.0);

        let labels = self.month_names(&data.monthly);
        let [blue, orange, aqua] = charts::series_colors(pal);
        let month = |pick: fn(&(i64, i64, i64, i64)) -> i64| data.finance.iter().map(|m| pick(m) as f64).collect::<Vec<f64>>();
        let (title, note, series) = if professional {
            (
                self.t("Omzet, kosten en winst per maand", "Revenue, costs and profit per month"),
                self.t("Zonder btw, op de datum van de afrekening", "Without VAT, by date of the statement"),
                [
                    Series::new(self.t("Omzet", "Revenue"), blue, month(|m| m.0)),
                    Series::new(self.t("Kosten", "Costs"), orange, month(|m| m.1)),
                    Series::new(self.t("Winst", "Profit"), aqua, month(|m| m.0 - m.1)),
                ],
            )
        } else {
            (
                self.t("Gemaakt, afgerekend en ontvangen per maand", "Spent, billed and received per month"),
                self.t("Een betaling telt mee in de maand van de afrekening", "A payment counts in the month of its statement"),
                [
                    Series::new(self.t("Printkosten", "Print costs"), orange, data.monthly.iter().map(|(_, s)| s.total_cents as f64).collect()),
                    Series::new(self.t("Afgerekend", "Billed"), blue, month(|m| m.2)),
                    Series::new(self.t("Ontvangen", "Received"), aqua, month(|m| m.3)),
                ],
            )
        };
        charts::panel(ui, pal, title, note, |ui| charts::columns(ui, pal, &labels, &series, Columns::Grouped, Unit::Money, 250.0, None));
        ui.add_space(14.0);

        let clients = &self.clients;
        let client_name = |invoice: &Invoice| -> String {
            let name = invoice
                .client_id
                .and_then(|id| clients.iter().find(|c| c.id == Some(id)))
                .map(|c| c.name.clone())
                .unwrap_or_else(|| invoice.customer_display_name());
            if name.trim().is_empty() { self.t("Geen naam", "No name").to_string() } else { name }
        };
        let order_cost = |invoice: &Invoice| -> i64 {
            invoice
                .order_id
                .and_then(|id| self.orders.iter().find(|o| o.id == Some(id)))
                .map(|o| o.cost_cents)
                .unwrap_or(invoice.material_cost_cents + invoice.energy_cost_cents + invoice.machine_cost_cents + invoice.extra_cost_cents)
        };
        // Revenue, costs, outstanding and number of statements per client.
        let mut per_client: std::collections::BTreeMap<String, (i64, i64, i64, i64)> = Default::default();
        let mut overdue = 0;
        for invoice in data.invoices.iter().filter(|i| i.payment_status != "cancelled" && i.created_at.starts_with(&year)) {
            let entry = per_client.entry(client_name(invoice)).or_default();
            entry.0 += invoice.vat_breakdown().0;
            entry.1 += order_cost(invoice);
            entry.2 += invoice.outstanding_cents();
            entry.3 += 1;
            if invoice.is_overdue() {
                overdue += invoice.outstanding_cents();
            }
        }
        let mut by_client: Vec<(String, (i64, i64, i64, i64))> = per_client.into_iter().collect();
        by_client.sort_by_key(|(_, values)| -values.0);
        let ranks: Vec<Rank> = by_client
            .iter()
            .map(|(name, values)| Rank {
                name: name.clone(),
                hex: None,
                value: values.0 as f64,
                note: if professional { share(values.0 - values.1, values.0, self.t("marge", "margin")) } else { format!("{} {}", values.3, if values.3 == 1 { self.t("afrekening", "statement") } else { self.t("afrekeningen", "statements") }) },
            })
            .collect();
        let running = Series::new(if professional { self.t("Winst", "Profit") } else { self.t("Nog te ontvangen", "Still to receive") }, if professional { aqua } else { blue }, {
            use chrono::Datelike;
            let now = chrono::Local::now();
            let known = if data.year == now.year() { now.month() as usize } else { 12 };
            running_total(data.finance.iter().take(known).map(|m| if professional { m.0 - m.1 } else { m.2 - m.3 }))
        });
        let (line_title, line_note) = if professional {
            (self.t("Opgebouwde winst", "Profit built up"), self.t("Winst van het jaar tot en met elke maand", "Profit of the year up to and including each month"))
        } else {
            (self.t("Nog te ontvangen", "Still to receive"), self.t("Openstaand bedrag van de afrekeningen tot en met elke maand", "Outstanding amount of the statements up to and including each month"))
        };
        charts::pair(
            ui,
            0.56,
            |ui| charts::panel(ui, pal, line_title, line_note, |ui| charts::lines(ui, pal, &labels, std::slice::from_ref(&running), Unit::Money, 196.0)),
            |ui| {
                charts::panel(ui, pal, self.t("Betalingen", "Payments"), "", |ui| {
                    charts::split_bar(
                        ui,
                        pal,
                        &[
                            (self.t("Ontvangen", "Received"), pal.success, paid),
                            (self.t("Openstaand", "Outstanding"), pal.warning, outstanding - overdue),
                            (self.t("Te laat", "Overdue"), pal.danger, overdue),
                        ],
                    );
                    ui.add_space(18.0);
                    ui.label(RichText::new(if professional { self.t("Omzet per klant", "Revenue per client") } else { self.t("Afgerekend per persoon", "Billed per person") }).size(13.0).family(theme::bold()).color(pal.text));
                    ui.add_space(6.0);
                    charts::ranking(ui, pal, &ranks, Unit::Money, 3);
                });
            },
        );
        ui.add_space(8.0);

        widgets::section(ui, pal, self.t("Openstaande betalingen", "Outstanding payments"));
        let unpaid: Vec<&Invoice> = data.invoices.iter().filter(|i| !matches!(i.payment_status.as_str(), "paid" | "cancelled") && i.outstanding_cents() > 0).take(50).collect();
        let rows: Vec<Vec<String>> = unpaid
            .iter()
            .map(|i| {
                vec![
                    i.document_number.clone(),
                    client_name(i),
                    format::money(i.grand_total_cents()),
                    format::money(i.outstanding_cents()),
                    if i.due_date.trim().is_empty() { "-".to_string() } else { format::date(&i.due_date) },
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
        let open_invoice = widgets::table(ui, pal, &headers, &[1.1, 1.7, 1.1, 1.1, 1.1, 0.9], &rows, self.t("Geen openstaande betalingen.", "No outstanding payments."))
            .and_then(|index| unpaid.get(index).map(|invoice| (*invoice).clone()));

        if professional {
            ui.add_space(22.0);
            widgets::section(ui, pal, self.t("Resultaat per klant", "Result per client"));
            let rows: Vec<Vec<String>> = by_client
                .iter()
                .map(|(name, (revenue, cost, open, count))| {
                    vec![name.clone(), count.to_string(), format::money(*revenue), format::money(*cost), format::money(revenue - cost), format::money(*open)]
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
            ui.add_space(22.0);

            widgets::section(ui, pal, self.t("Orders", "Orders"));
            let rows: Vec<Vec<String>> = self
                .orders
                .iter()
                .filter(|o| o.order_date.starts_with(&year) || o.order_date.is_empty())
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
        if let Some(invoice) = open_invoice {
            self.invoice_open = Some(invoice);
            self.open_page(crate::app::Page::Invoices);
        }
    }

    fn cost_items_tab(&mut self, ui: &mut egui::Ui, pal: &theme::Palette) {
        if self.custom_costs.is_empty() {
            let mut add = false;
            crate::pages::dashboard::empty_state(
                ui,
                pal,
                self.t("Nog geen kostenposten", "No cost items yet"),
                self.t("Houd hier losse uitgaven bij, zoals onderdelen, lijm of verzending.", "Keep track of separate expenses here, such as parts, glue or shipping."),
                self.t("Nieuwe kostenpost", "New cost item"),
                &mut add,
            );
            if add {
                self.open_cost_editor(None);
            }
            return;
        }
        ui.label(RichText::new(self.t("Totaal", "Total")).size(12.0).color(pal.muted));
        ui.label(RichText::new(format::money(self.db.custom_costs_total_cents())).size(26.0).family(theme::bold()).color(pal.text));
        ui.add_space(12.0);
        let widths = [1.8, 110.0, 1.2, 1.2, 90.0, 30.0];
        let titles = [
            (self.t("Naam", "Name"), false),
            (self.t("Datum", "Date"), false),
            (self.t("Print", "Print"), false),
            (self.t("Project", "Project"), false),
            (self.t("Bedrag", "Amount"), true),
            ("", false),
        ];
        widgets::list_header(ui, pal, &titles, &widths);
        let (mut edit, mut delete) = (None, None);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for cost in &self.custom_costs {
                let (rect, response) = widgets::list_row(ui, pal, if cost.description.is_empty() { 42.0 } else { 54.0 }, false);
                let cells = widgets::columns(rect, &widths);
                if cost.description.is_empty() {
                    widgets::text_cell(ui, cells[0], false, &cost.name, 13.0, true, pal.text);
                } else {
                    let middle = cells[0].center().y;
                    widgets::text_cell(ui, cells[0].with_max_y(middle).with_min_y(middle - 20.0), false, &cost.name, 13.0, true, pal.text);
                    widgets::text_cell(ui, cells[0].with_min_y(middle).with_max_y(middle + 18.0), false, &cost.description, 12.0, false, pal.muted);
                }
                let or_dash = |text: &str| if text.is_empty() { "-".to_string() } else { text.to_string() };
                widgets::text_cell(ui, cells[1], false, &format::date(&cost.cost_date), 12.5, false, pal.muted);
                widgets::text_cell(ui, cells[2], false, &or_dash(&cost.print_name), 12.5, false, pal.text);
                widgets::text_cell(ui, cells[3], false, &or_dash(&cost.project_name), 12.5, false, pal.text);
                widgets::text_cell(ui, cells[4], true, &format::money(cost.amount_cents), 13.0, true, pal.text);
                widgets::cell(ui, cells[5], true, |ui| {
                    widgets::more_menu(ui, pal, |ui| {
                        if ui.button(self.t("Bewerken", "Edit")).clicked() {
                            edit = cost.id;
                            ui.close_menu();
                        }
                        if ui.button(RichText::new(self.t("Verwijderen", "Delete")).color(pal.danger)).clicked() {
                            delete = cost.id;
                            ui.close_menu();
                        }
                    });
                });
                if response.clicked() {
                    edit = cost.id;
                }
            }
        });
        if edit.is_some() {
            self.open_cost_editor(edit);
        }
        if let Some(id) = delete {
            self.confirm = Some(ConfirmAction::DeleteCustomCost(id));
        }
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
                (self.t("Bijkomende kosten", "Additional costs").to_string(), format::money(other_cents(summary))),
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
                    format::money(other_cents(s)),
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
        rows.push(vec![self.t("Bijkomende kosten", "Additional costs").to_string(), format::money_plain(other_cents(summary) - summary.custom_cents)]);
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
                format::money_plain(other_cents(s)),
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

