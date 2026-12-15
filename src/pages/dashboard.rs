//! Dashboard with the key figures, a cost chart and recent activity.

use eframe::egui;
use egui::{Color32, RichText, Sense, Vec2};

use crate::app::{page_header, thumbnail, App, Page};
use crate::format;
use crate::theme;

impl App {
    pub fn page_dashboard(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal.clone();
        let today = chrono::Local::now();
        let date_text = match self.lang {
            crate::i18n::Lang::Nl => today.format("%A %-d %B %Y").to_string(),
            crate::i18n::Lang::En => today.format("%A %-d %B %Y").to_string(),
        };

        let mut import_clicked = false;
        let mut invoice_clicked = false;
        page_header(
            ui,
            &pal,
            self.t("Overzicht", "Overview"),
            &date_text,
            |ui| {
                if theme::primary(ui, &pal, self.t("Nieuwe afrekening", "New statement")).clicked() {
                    invoice_clicked = true;
                }
                if theme::secondary(ui, &pal, self.t("3MF importeren", "Import 3MF")).clicked() {
                    import_clicked = true;
                }
            },
        );

        // Key figures
        let width = (ui.available_width() - 3.0 * 12.0) / 4.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            stat_card(
                ui,
                &pal,
                width,
                self.t("Openstaand", "Outstanding"),
                &format::money(self.stats.unpaid_cents),
                &format!(
                    "{} {} {}",
                    self.open_count,
                    self.t("open", "open"),
                    self.print_word(self.open_count)
                ),
                pal.warning,
                "\u{20ac}",
            );
            stat_card(
                ui,
                &pal,
                width,
                self.t("Nieuwe prints", "New prints"),
                &self.stats.new_count.to_string(),
                self.t("Klaar om te beoordelen", "Ready to review"),
                pal.info,
                "\u{2192}",
            );
            stat_card(
                ui,
                &pal,
                width,
                self.t("Totaal gewicht", "Total weight"),
                &format::grams(self.stats.total_grams),
                &format!("{} {}", self.stats.print_count, self.print_word(self.stats.print_count)),
                pal.accent,
                "\u{25cf}",
            );
            stat_card(
                ui,
                &pal,
                width,
                self.t("Afrekeningen", "Statements"),
                &self.stats.invoice_count.to_string(),
                &format!(
                    "{} {} {}",
                    self.stats.paid_count,
                    self.print_word(self.stats.paid_count),
                    self.t("afgerond", "settled")
                ),
                pal.success,
                "\u{20ac}",
            );
        });
        ui.add_space(16.0);

        // Chart and quick panel
        let chart_width = (ui.available_width() - 16.0) * 0.62;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(chart_width, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    theme::card(&pal).show(ui, |ui| {
                        ui.set_width(chart_width - 36.0);
                        ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(self.t("Kosten per maand", "Cost per month"))
                                        .size(15.0)
                                        .family(theme::bold())
                                        .color(pal.text),
                                );
                                ui.label(
                                    RichText::new(self.t(
                                        "Materiaal, stroom en machine per importmaand",
                                        "Material, power and machine per import month",
                                    ))
                                    .size(11.0)
                                    .color(pal.muted),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format::money(
                                        self.months.iter().map(|(_, value)| *value).sum(),
                                    ))
                                    .size(16.0)
                                    .family(theme::bold())
                                    .color(pal.text),
                                );
                            });
                        });
                        ui.add_space(10.0);
                        month_chart(ui, &pal, &self.months, self.lang);
                        });
                    });
                },
            );
            ui.add_space(16.0);
            ui.vertical(|ui| {
                theme::card(&pal).show(ui, |ui| {
                    ui.set_width(ui.available_width() - 4.0);
                    ui.label(
                        RichText::new(self.t("Snelle acties", "Quick actions"))
                            .size(15.0)
                            .family(theme::bold())
                            .color(pal.text),
                    );
                    ui.add_space(10.0);
                    if theme::primary(ui, &pal, self.t("Nieuwe afrekening", "New statement")).clicked() {
                        invoice_clicked = true;
                    }
                    if theme::secondary(ui, &pal, self.t("3MF-bestand importeren", "Import 3MF file")).clicked() {
                        import_clicked = true;
                    }
                    if theme::secondary(ui, &pal, self.t("Alle prints bekijken", "View all prints")).clicked() {
                        self.page = Page::Prints;
                    }
                    ui.add_space(12.0);
                    theme::divider(ui, &pal);
                    ui.add_space(10.0);
                    theme::kv(ui, &pal, self.t("Geselecteerd", "Selected"), &self.stats.selected_count.to_string());
                    theme::kv(ui, &pal, self.t("Afgerond", "Settled"), &self.stats.paid_count.to_string());
                    theme::kv(ui, &pal, self.t("Gefilamenteerd", "Filament used"), &format::grams(self.stats.total_grams));
                });
            });
        });
        ui.add_space(16.0);

        // Recent prints
        theme::card(&pal).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(self.t("Recente prints", "Recent prints"))
                        .size(15.0)
                        .family(theme::bold())
                        .color(pal.text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::ghost(ui, &pal, self.t("Alles bekijken", "View all")).clicked() {
                        self.page = Page::Prints;
                    }
                });
            });
            ui.add_space(6.0);
            if self.recent_prints.is_empty() {
                empty_state(
                    ui,
                    &pal,
                    self.t("Nog geen prints", "No prints yet"),
                    self.t(
                        "Importeer je eerste 3MF-bestand om kosten te berekenen.",
                        "Import your first 3MF file to calculate costs.",
                    ),
                    self.t("3MF importeren", "Import 3MF"),
                    &mut import_clicked,
                );
            } else {
                let jobs = self.recent_prints.clone();
                for (index, job) in jobs.iter().enumerate() {
                    if index > 0 {
                        theme::divider(ui, &pal);
                    }
                    ui.horizontal(|ui| {
                        ui.add_space(2.0);
                        thumbnail(ui, &mut self.thumbs, &job.thumbnail_path, 40.0, &pal);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(&job.name)
                                    .size(12.8)
                                    .family(theme::bold())
                                    .color(pal.text),
                            );
                            let details = if job.total_grams > 0.0 {
                                format!(
                                    "{}  \u{00b7}  {}",
                                    format::date(&job.imported_at),
                                    format::grams(job.total_grams)
                                )
                            } else {
                                format::date(&job.imported_at)
                            };
                            ui.label(RichText::new(details).size(10.5).color(pal.muted));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            theme::status_pill(ui, &pal, &job.status, self.status_label(&job.status));
                            ui.add_space(12.0);
                            ui.label(
                                RichText::new(format::money(job.effective_total_cost_cents()))
                                    .size(13.0)
                                    .family(theme::bold())
                                    .color(pal.text),
                            );
                            ui.add_space(4.0);
                            if let Some(id) = job.id {
                                if theme::ghost(ui, &pal, self.t("Openen", "Open")).clicked() {
                                    self.open_print_editor(id);
                                }
                            }
                        });
                    });
                    ui.add_space(4.0);
                }
            }
        });

        if import_clicked {
            self.choose_and_import();
        }
        if invoice_clicked {
            self.start_wizard();
        }
    }
}

fn stat_card(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    width: f32,
    label: &str,
    value: &str,
    hint: &str,
    color: Color32,
    badge: &str,
) {
    egui::Frame::none()
        .fill(pal.surface)
        .rounding(14.0)
        .stroke(egui::Stroke::new(1.0, pal.border))
        .inner_margin(egui::Margin::same(16.0))
        .shadow(egui::epaint::Shadow {
            offset: Vec2::new(0.0, 2.0),
            blur: 10.0,
            spread: 0.0,
            color: Color32::from_rgba_unmultiplied(8, 18, 40, 12),
        })
        .show(ui, |ui| {
            ui.set_width(width - 32.0);
            ui.vertical(|ui| {
            ui.horizontal(|ui| {
                theme::small_label(ui, label, pal);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(26.0, 26.0), Sense::hover());
                    ui.painter().rect_filled(rect, 8.0, pal.soft(color));
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        badge,
                        egui::FontId::new(11.0, theme::bold()),
                        color,
                    );
                });
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(value)
                    .size(23.0)
                    .family(theme::bold())
                    .color(pal.text),
            );
            ui.label(RichText::new(hint).size(10.5).color(pal.muted));
            });
        });
}

fn month_chart(ui: &mut egui::Ui, pal: &theme::Palette, months: &[(String, i64)], lang: crate::i18n::Lang) {
    let height = 168.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let painter = ui.painter();
    let chart = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 44.0, rect.top() + 6.0),
        egui::pos2(rect.right(), rect.bottom() - 22.0),
    );
    let max_value = months.iter().map(|(_, value)| *value).max().unwrap_or(0).max(1);
    let has_data = months.iter().any(|(_, value)| *value > 0);
    for step in 0..4 {
        let share = step as f32 / 3.0;
        let y = chart.bottom() - share * chart.height();
        painter.line_segment(
            [egui::pos2(chart.left(), y), egui::pos2(chart.right(), y)],
            egui::Stroke::new(1.0, pal.border),
        );
        let value = (max_value as f32 * share) as i64;
        painter.text(
            egui::pos2(rect.left(), y),
            egui::Align2::LEFT_CENTER,
            if !has_data {
                String::new()
            } else if value >= 10000 {
                format!("\u{20ac} {:.0}k", value as f32 / 100_000.0)
            } else {
                format!("\u{20ac} {:.0}", value as f32 / 100.0)
            },
            egui::FontId::new(9.0, egui::FontFamily::Proportional),
            pal.muted,
        );
    }
    if !has_data {
        painter.text(
            chart.center(),
            egui::Align2::CENTER_CENTER,
            lang.pick("Nog geen kosten in deze periode", "No costs in this period yet"),
            egui::FontId::new(11.0, egui::FontFamily::Proportional),
            pal.muted,
        );
    }
    let count = months.len().max(1);
    let slot = chart.width() / count as f32;
    let bar_width = (slot * 0.44).min(36.0);
    for (index, (key, value)) in months.iter().enumerate() {
        let center_x = chart.left() + slot * (index as f32 + 0.5);
        let bar_height = if *value > 0 {
            ((*value as f32 / max_value as f32) * (chart.height() - 18.0)).max(4.0)
        } else {
            3.0
        };
        let bar = egui::Rect::from_min_max(
            egui::pos2(center_x - bar_width / 2.0, chart.bottom() - bar_height),
            egui::pos2(center_x + bar_width / 2.0, chart.bottom()),
        );
        let is_last = index + 1 == months.len();
        painter.rect_filled(
            bar,
            egui::Rounding {
                nw: 7.0,
                ne: 7.0,
                sw: 2.0,
                se: 2.0,
            },
            if is_last { pal.accent } else { pal.accent.gamma_multiply(0.35) },
        );
        if *value > 0 {
            painter.text(
                egui::pos2(center_x, bar.top() - 4.0),
                egui::Align2::CENTER_BOTTOM,
                format::money_plain(*value),
                egui::FontId::new(8.5, theme::bold()),
                pal.muted,
            );
        }
        painter.text(
            egui::pos2(center_x, chart.bottom() + 10.0),
            egui::Align2::CENTER_TOP,
            format::month_label(key),
            egui::FontId::new(9.5, egui::FontFamily::Proportional),
            if is_last { pal.text } else { pal.muted },
        );
    }
}

pub fn empty_state(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    title: &str,
    body: &str,
    action: &str,
    clicked: &mut bool,
) {
    ui.add_space(10.0);
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(52.0, 52.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 26.0, pal.accent_soft);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "3D",
            egui::FontId::new(15.0, theme::bold()),
            pal.accent,
        );
        ui.add_space(8.0);
        ui.label(
            RichText::new(title)
                .size(15.0)
                .family(theme::bold())
                .color(pal.text),
        );
        ui.label(RichText::new(body).size(11.5).color(pal.muted));
        ui.add_space(10.0);
        if theme::primary(ui, pal, action).clicked() {
            *clicked = true;
        }
    });
    ui.add_space(6.0);
}
