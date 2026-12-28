//! Overview: what is still open, what needs attention and the latest prints.

use eframe::egui;
use egui::{RichText, Vec2};

use crate::app::{page_header, App, Page};
use crate::format;
use crate::models::PeriodSummary;
use crate::pages::charts::{self, Figure, Unit};
use crate::pages::widgets;
use crate::theme;

impl App {
    pub fn page_dashboard(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal.clone();
        let mut import_clicked = false;
        let mut invoice_clicked = false;
        page_header(
            ui,
            &pal,
            self.t("Overzicht", "Overview"),
            &format::date_long(&format::today_iso(), self.lang),
            |ui| {
                if theme::secondary(ui, &pal, self.t("3MF importeren", "Import 3MF")).clicked() {
                    import_clicked = true;
                }
            },
        );

        if self.stats.print_count == 0 {
            first_steps(ui, &pal, self, &mut import_clicked);
        } else {
            let full = ui.available_width();
            if full < 820.0 {
                self.open_amount(ui, &pal, &mut invoice_clicked);
                ui.add_space(22.0);
                self.month_costs(ui, &pal);
            } else {
                let gap = 48.0;
                let right = ((full - gap) * 0.45).floor();
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (index, width) in [full - gap - right, right].into_iter().enumerate() {
                        if index == 1 {
                            ui.add_space(gap);
                        }
                        ui.allocate_ui_with_layout(Vec2::new(width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                            theme::constrain_width(ui, width);
                            if index == 0 {
                                self.open_amount(ui, &pal, &mut invoice_clicked);
                            } else {
                                self.month_costs(ui, &pal);
                            }
                        });
                    }
                });
            }
            ui.add_space(22.0);
            self.this_month(ui, &pal);
            ui.add_space(18.0);
            self.attention(ui, &pal);
            self.recent(ui, &pal);
        }

        if import_clicked {
            self.choose_and_import();
        }
        if invoice_clicked {
            self.start_wizard();
        }
    }

    fn open_amount(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, invoice_clicked: &mut bool) {
        ui.label(RichText::new(self.t("Nog af te rekenen", "Still to settle")).size(13.5).color(pal.muted));
        ui.label(RichText::new(format::money(self.stats.unpaid_cents)).size(42.0).family(theme::bold()).color(pal.text));
        if self.open_count == 0 {
            ui.label(RichText::new(self.t("Alles is afgerekend.", "Everything is settled.")).size(13.0).color(pal.muted));
        } else {
            let grams: f64 = self.open_colors.iter().map(|part| part.1).sum();
            ui.label(
                RichText::new(format!(
                    "{} {}  \u{00b7}  {}",
                    self.open_count,
                    if self.open_count == 1 { self.t("open print", "open print") } else { self.t("open prints", "open prints") },
                    format::grams(grams)
                ))
                .size(13.0)
                .color(pal.muted),
            );
            ui.add_space(10.0);
            // The filament that is still unpaid, in its real colours.
            let width = ui.available_width();
            theme::layer_bar(ui, pal, &self.open_colors, width, 14.0);
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                for (hex, grams) in self.open_colors.iter().take(5) {
                    theme::color_swatch(ui, pal, hex);
                    ui.label(
                        RichText::new(format!("{} {}", format::color_label(hex, self.lang), format::grams(*grams)))
                            .size(12.0)
                            .color(pal.muted),
                    );
                    ui.add_space(8.0);
                }
            });
            ui.add_space(12.0);
            if theme::primary(ui, pal, self.t("Nieuwe afrekening", "New statement")).clicked() {
                *invoice_clicked = true;
            }
        }
    }

    fn month_costs(&mut self, ui: &mut egui::Ui, pal: &theme::Palette) {
        let labels: Vec<String> = self.months.iter().map(|(key, _)| format::month_label(key)).collect();
        let series = self.cost_series(pal, &self.months);
        widgets::section(ui, pal, self.t("Printkosten per maand", "Print costs per month"));
        charts::columns(ui, pal, &labels, &series, charts::Columns::Stacked, Unit::Money, 200.0, None);
    }

    /// This month next to the months before it.
    fn this_month(&mut self, ui: &mut egui::Ui, pal: &theme::Palette) {
        let Some((_, now)) = self.months.last() else { return };
        let stock: f64 = self.filaments.iter().filter(|f| f.status == "active").map(|f| f.remaining_or_weight()).sum();
        let rolls = self.filaments.iter().filter(|f| f.status == "active").count();
        let trend = |pick: fn(&PeriodSummary) -> f64| self.months.iter().map(|(_, s)| pick(s)).collect::<Vec<f64>>();
        charts::figures(
            ui,
            pal,
            &[
                Figure {
                    label: self.t("Kosten deze maand", "Costs this month"),
                    value: format::money(now.total_cents),
                    note: format!("{} {}", now.print_count, if now.print_count == 1 { self.t("print", "print") } else { self.t("prints", "prints") }),
                    trend: trend(|s| s.total_cents as f64),
                },
                Figure {
                    label: self.t("Filament deze maand", "Filament this month"),
                    value: format::grams(now.grams),
                    note: format::money(now.material_cents),
                    trend: trend(|s| s.grams),
                },
                Figure {
                    label: self.t("Printtijd deze maand", "Print time this month"),
                    value: format::duration_for(now.time_seconds, self.lang).to_string(),
                    note: format!("{} kWh", format::number(now.energy_kwh, 1)),
                    trend: trend(|s| s.time_seconds as f64),
                },
                Figure {
                    label: self.t("Filament op voorraad", "Filament in stock"),
                    value: format::grams(stock),
                    note: format!("{rolls} {}", if rolls == 1 { self.t("actieve rol", "active roll") } else { self.t("actieve rollen", "active rolls") }),
                    trend: Vec::new(),
                },
            ],
        );
    }

    /// Only things the user can act on; nothing is shown when all is well.
    fn attention(&mut self, ui: &mut egui::Ui, pal: &theme::Palette) {
        let mut items: Vec<(egui::Color32, String, &'static str, Page)> = Vec::new();
        let waiting = self.slices_waiting();
        if waiting > 0 {
            items.push((
                pal.warning,
                format!("{waiting} {}", self.t("Bambu Studio-slice(s) wachten op jouw keuze", "Bambu Studio slice(s) need your decision")),
                self.t("Bekijken", "Review"),
                Page::Import,
            ));
        }
        let unpriced: Vec<String> = self
            .filaments
            .iter()
            .filter(|f| f.status == "active" && !(f.price_set && f.price_per_kg_cents() > 0))
            .map(|f| f.display_name())
            .collect();
        if !unpriced.is_empty() && self.filament_search.is_empty() {
            items.push((
                pal.warning,
                format!("{}: {}", self.t("Prijs ontbreekt", "Price missing"), unpriced.join(", ")),
                self.t("Prijs invullen", "Set price"),
                Page::Filaments,
            ));
        }
        let low: Vec<String> = self.low_stock.iter().map(|f| f.display_name()).collect();
        if !low.is_empty() {
            items.push((
                pal.warning,
                format!("{}: {}", self.t("Bijna op", "Running low"), low.join(", ")),
                self.t("Voorraad", "Stock"),
                Page::Filaments,
            ));
        }
        let overdue: Vec<&str> =
            self.invoices.iter().filter(|i| i.is_overdue()).map(|i| i.document_number.as_str()).collect();
        if !overdue.is_empty() {
            items.push((
                pal.danger,
                format!("{}: {}", self.t("Betaling te laat", "Payment overdue"), overdue.join(", ")),
                self.t("Afrekeningen", "Statements"),
                Page::Invoices,
            ));
        }
        if items.is_empty() {
            return;
        }
        widgets::section(ui, pal, self.t("Vraagt aandacht", "Needs attention"));
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (color, text, action, page) in items {
                let (rect, response) = widgets::list_row(ui, pal, 40.0, false);
                let cells = widgets::columns(rect, &[20.0, 1.0, 130.0]);
                ui.painter().circle_filled(egui::pos2(cells[0].left() + 6.0, rect.center().y), 4.5, color);
                widgets::text_cell(ui, cells[1], false, &text, 13.0, false, pal.text);
                widgets::text_cell(ui, cells[2], true, action, 12.5, true, pal.accent_dark);
                if response.clicked() {
                    self.open_page(page);
                }
            }
        });
        ui.add_space(24.0);
    }

    fn recent(&mut self, ui: &mut egui::Ui, pal: &theme::Palette) {
        let mut show_all = false;
        ui.horizontal(|ui| {
            widgets::section(ui, pal, self.t("Laatste prints", "Latest prints"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                show_all = theme::ghost(ui, pal, self.t("Alle prints", "All prints")).clicked();
            });
        });
        let jobs = self.recent_prints.clone();
        let mut open = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for job in &jobs {
                if crate::pages::prints::print_row(ui, pal, self.lang, &mut self.thumbs, job, None).open {
                    open = job.id;
                }
            }
        });
        if show_all {
            self.open_page(Page::Prints);
        }
        if let Some(id) = open {
            self.open_print_editor(id);
        }
    }
}

fn first_steps(ui: &mut egui::Ui, pal: &theme::Palette, app: &App, import_clicked: &mut bool) {
    ui.add_space(12.0);
    theme::heading(ui, app.t("Je eerste print komt vanzelf binnen", "Your first print arrives by itself"), 20.0, pal.text);
    ui.add_space(12.0);
    let steps = [
        (
            app.t("Slice een model in Bambu Studio", "Slice a model in Bambu Studio"),
            app.t(
                "PrintBill neemt naam, printtijd en filament over. Exporteren is niet nodig.",
                "PrintBill picks up the name, print time and filament. No export needed.",
            ),
        ),
        (
            app.t("Vul de prijs van je filament in", "Enter the price of your filament"),
            app.t("Dat vraagt PrintBill één keer per kleur.", "PrintBill asks this once per colour."),
        ),
        (
            app.t("Maak een afrekening", "Make a statement"),
            app.t("Kies de prints, controleer het totaal en maak de PDF.", "Choose the prints, check the total and make the PDF."),
        ),
    ];
    for (index, (title, body)) in steps.into_iter().enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            ui.label(RichText::new((index + 1).to_string()).size(22.0).family(theme::bold()).color(pal.accent));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(RichText::new(title).size(14.0).family(theme::bold()).color(pal.text));
                ui.label(RichText::new(body).size(12.5).color(pal.muted));
            });
        });
        ui.add_space(10.0);
    }
    ui.add_space(8.0);
    ui.label(
        RichText::new(app.t("Heb je al een gesliced bestand? Dan kun je dat ook importeren.", "Already have a sliced file? You can import that too."))
            .size(12.5)
            .color(pal.muted),
    );
    ui.add_space(4.0);
    if theme::secondary(ui, pal, app.t("3MF-bestand kiezen", "Choose 3MF file")).clicked() {
        *import_clicked = true;
    }
}

pub fn empty_state(ui: &mut egui::Ui, pal: &theme::Palette, title: &str, body: &str, action: &str, clicked: &mut bool) {
    ui.add_space(36.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(title).size(17.0).family(theme::bold()).color(pal.text));
        ui.add(egui::Label::new(RichText::new(body).size(13.0).color(pal.muted)).wrap());
        ui.add_space(10.0);
        if theme::secondary(ui, pal, action).clicked() {
            *clicked = true;
        }
    });
    ui.add_space(36.0);
}
