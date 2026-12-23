//! Overview: one coherent ledger sheet with balanced figures, a compact cost
//! chart, integrated quick actions and rich recent print cards.

use eframe::egui;
use egui::{Color32, FontFamily, FontId, Pos2, Rect, RichText, Sense, Vec2};

use crate::app::{page_header, App, Page, Thumbs};
use crate::format;
use crate::i18n::Lang;
use crate::models::{status_label, status_label_en, PrintJob};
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
            self.t(
                "Alles wat nu aandacht nodig heeft",
                "Everything that needs attention now",
            ),
            |ui| {
                if theme::secondary(ui, &pal, self.t("Gesliced 3MF importeren", "Import sliced 3MF")).clicked() {
                    import_clicked = true;
                }
                if theme::primary(ui, &pal, self.t("Nieuwe afrekening", "New statement")).clicked() {
                    invoice_clicked = true;
                }
            },
        );

        metrics_band(self, ui, &pal);
        ui.add_space(16.0);
        workbench_band(self, ui, &pal, &mut invoice_clicked, &mut import_clicked);
        ui.add_space(16.0);

        let jobs = self.recent_prints.clone();
        let mut open_id: Option<i64> = None;
        recent_panel(self, ui, &pal, &jobs, &mut open_id, &mut import_clicked);

        if import_clicked {
            self.choose_and_import();
        }
        if invoice_clicked {
            self.start_wizard();
        }
        if let Some(id) = open_id {
            self.open_print_editor(id);
        }
    }
}

struct Metric {
    label: String,
    value: String,
    hint: String,
    highlight: bool,
}

/// Four equal ledger columns on one surface. No single figure dominates: the
/// open amount gets only a small accent rule and a faint tinted fill.
fn metrics_band(app: &App, ui: &mut egui::Ui, pal: &theme::Palette) {
    let outer = ui.available_width().max(220.0);
    let inner = (outer - 2.0).max(200.0);
    let open_words = if app.open_count == 1 {
        app.t("open print", "open print")
    } else {
        app.t("open prints", "open prints")
    };
    let open_hint = format!(
        "{} {}  \u{00b7}  {} {}",
        app.open_count,
        open_words,
        app.stats.selected_count,
        app.t("geselecteerd", "selected")
    );
    let metrics = [
        Metric {
            label: app.t("Openstaand bedrag", "Outstanding").to_string(),
            value: format::money(app.stats.unpaid_cents),
            hint: open_hint,
            highlight: true,
        },
        Metric {
            label: app.t("Nieuwe prints", "New prints").to_string(),
            value: app.stats.new_count.to_string(),
            hint: app.t("Klaar om te beoordelen", "Ready to review").to_string(),
            highlight: false,
        },
        Metric {
            label: app.t("Totaalgewicht", "Total weight").to_string(),
            value: format::grams(app.stats.total_grams),
            hint: format!(
                "{} {}",
                app.stats.print_count,
                app.t("prints in het archief", "prints in the archive")
            ),
            highlight: false,
        },
        Metric {
            label: app.t("Afrekeningen", "Statements").to_string(),
            value: app.stats.invoice_count.to_string(),
            hint: format!(
                "{} {} {}",
                app.stats.paid_count,
                app.print_word(app.stats.paid_count),
                app.t("afgerond", "settled")
            ),
            highlight: false,
        },
    ];

    egui::Frame::none()
        .fill(pal.surface)
        .rounding(12.0)
        .stroke(egui::Stroke::new(1.0, pal.border))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                theme::constrain_width(ui, inner);
                let cols = if inner >= 820.0 {
                    4
                } else if inner >= 520.0 {
                    2
                } else {
                    1
                };
                let cell_w = inner / cols as f32;
                let cell_h = if cols == 1 { 92.0 } else { 104.0 };
                for (row_index, chunk) in metrics.chunks(cols).enumerate() {
                    if row_index > 0 {
                        let (line_rect, _) =
                            ui.allocate_exact_size(Vec2::new(inner, 1.0), Sense::hover());
                        ui.painter().rect_filled(line_rect, 0.0, pal.border);
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        for (col_index, metric) in chunk.iter().enumerate() {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::new(cell_w, cell_h), Sense::hover());
                            paint_metric(
                                ui.painter(),
                                rect,
                                pal,
                                metric,
                                cols > 1 && col_index + 1 < cols,
                            );
                        }
                    });
                }
            });
        });
}

fn paint_metric(
    painter: &egui::Painter,
    rect: Rect,
    pal: &theme::Palette,
    metric: &Metric,
    divider: bool,
) {
    let pad = 20.0;
    if metric.highlight {
        let tint = Rect::from_min_max(
            egui::pos2(rect.left() + 6.0, rect.top() + 6.0),
            egui::pos2(rect.right() - 6.0, rect.bottom() - 6.0),
        );
        painter.rect_filled(tint, 8.0, theme::alpha(pal.accent, 10));
        // A narrow accent rule marks the open amount without turning it into
        // a dark billboard.
        let bar = Rect::from_min_size(
            egui::pos2(rect.left() + 8.0, rect.top() + 18.0),
            Vec2::new(3.0, (rect.height() - 36.0).max(20.0)),
        );
        painter.rect_filled(bar, 1.5, pal.accent);
    }
    if divider {
        painter.line_segment(
            [
                egui::pos2(rect.right() - 0.5, rect.top() + 16.0),
                egui::pos2(rect.right() - 0.5, rect.bottom() - 16.0),
            ],
            egui::Stroke::new(1.0, pal.border),
        );
    }
    let x = rect.left() + pad + if metric.highlight { 3.0 } else { 0.0 };
    let max_w = (rect.right() - pad - x).max(60.0);
    let label = fit_text(painter, &metric.label.to_uppercase(), 9.8, theme::bold(), max_w);
    painter.text(
        egui::pos2(x, rect.top() + 16.0),
        egui::Align2::LEFT_TOP,
        label,
        FontId::new(9.8, theme::bold()),
        pal.muted,
    );
    let value_size = if rect.height() < 100.0 { 26.0 } else { 30.0 };
    let value = fit_text(painter, &metric.value, value_size, theme::bold(), max_w);
    painter.text(
        egui::pos2(x, rect.top() + 34.0),
        egui::Align2::LEFT_TOP,
        value,
        FontId::new(value_size, theme::bold()),
        pal.ink_text(),
    );
    let hint = fit_text(painter, &metric.hint, 11.0, FontFamily::Proportional, max_w);
    painter.text(
        egui::pos2(x, rect.top() + 75.0),
        egui::Align2::LEFT_TOP,
        hint,
        FontId::new(11.0, FontFamily::Proportional),
        pal.muted,
    );
}

/// One surface with the compact cost chart on the left and a tile-based action
/// area on the right. Thin painted rules keep the two halves together.
fn workbench_band(
    app: &mut App,
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    invoice_clicked: &mut bool,
    import_clicked: &mut bool,
) {
    let outer = ui.available_width().max(240.0);
    let inner = (outer - 2.0).max(220.0);
    let wide = inner >= 900.0;

    egui::Frame::none()
        .fill(pal.surface)
        .rounding(12.0)
        .stroke(egui::Stroke::new(1.0, pal.border))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                theme::constrain_width(ui, inner);
                if wide {
                    let left_w = (inner * 0.57).floor();
                    let right_w = inner - left_w;
                    let row = ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        ui.allocate_ui_with_layout(
                            Vec2::new(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                theme::constrain_width(ui, left_w);
                                chart_column(app, ui, pal, left_w);
                            },
                        );
                        ui.allocate_ui_with_layout(
                            Vec2::new(right_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                theme::constrain_width(ui, right_w);
                                actions_column(app, ui, pal, right_w, invoice_clicked, import_clicked);
                            },
                        );
                    });
                    let r = row.response.rect;
                    ui.painter().line_segment(
                        [
                            egui::pos2(r.left() + left_w + 0.5, r.top() + 16.0),
                            egui::pos2(r.left() + left_w + 0.5, r.bottom() - 16.0),
                        ],
                        egui::Stroke::new(1.0, pal.border),
                    );
                } else {
                    let pad = 18.0;
                    chart_column_inner(app, ui, pal, inner, pad);
                    let (divider, _) =
                        ui.allocate_exact_size(Vec2::new(inner, 1.0), Sense::hover());
                    ui.painter().rect_filled(divider, 0.0, pal.border);
                    actions_column_inner(
                        app,
                        ui,
                        pal,
                        inner,
                        pad,
                        invoice_clicked,
                        import_clicked,
                    );
                }
            });
        });
}

fn chart_column(app: &App, ui: &mut egui::Ui, pal: &theme::Palette, width: f32) {
    chart_column_inner(app, ui, pal, width, 20.0);
}

fn chart_column_inner(
    app: &App,
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    width: f32,
    pad: f32,
) {
    egui::Frame::none()
        .inner_margin(egui::Margin {
            left: pad,
            right: pad,
            top: 16.0,
            bottom: 16.0,
        })
        .show(ui, |ui| {
            ui.vertical(|ui| {
                theme::constrain_width(ui, (width - 2.0 * pad).max(120.0));
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        theme::heading(ui, app.t("Kosten per maand", "Cost per month"), 15.5, pal.ink_text());
                        ui.label(
                            RichText::new(app.t(
                                "Materiaal, stroom en machine \u{00b7} laatste 6 maanden",
                                "Material, power and machine \u{00b7} last 6 months",
                            ))
                            .size(11.0)
                            .color(pal.muted),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format::money(
                                app.months.iter().map(|(_, value)| *value).sum(),
                            ))
                            .size(19.0)
                            .family(theme::bold())
                            .color(pal.ink_text()),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(app.t("TOTAAL", "TOTAL"))
                                .size(9.4)
                                .family(theme::bold())
                                .color(pal.muted),
                        );
                    });
                });
                ui.add_space(8.0);
                month_chart(ui, pal, &app.months, app.lang, 142.0);
            });
        });
}

fn actions_column(
    app: &mut App,
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    width: f32,
    invoice_clicked: &mut bool,
    import_clicked: &mut bool,
) {
    actions_column_inner(app, ui, pal, width, 20.0, invoice_clicked, import_clicked);
}

fn actions_column_inner(
    app: &mut App,
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    width: f32,
    pad: f32,
    invoice_clicked: &mut bool,
    import_clicked: &mut bool,
) {
    egui::Frame::none()
        .inner_margin(egui::Margin {
            left: pad,
            right: pad,
            top: 16.0,
            bottom: 16.0,
        })
        .show(ui, |ui| {
            ui.vertical(|ui| {
                let content_w = (width - 2.0 * pad).max(140.0);
                theme::constrain_width(ui, content_w);
                theme::heading(ui, app.t("Snelle acties", "Quick actions"), 15.5, pal.ink_text());
                ui.label(
                    RichText::new(app.t("Direct verder werken", "Continue right away"))
                        .size(11.0)
                        .color(pal.muted),
                );
                ui.add_space(10.0);
                if action_tile(
                    ui,
                    pal,
                    content_w,
                    62.0,
                    theme::Icon::Invoices,
                    app.t("Nieuwe afrekening", "New statement"),
                    app.t("Kies prints en maak de PDF", "Choose prints and make the PDF"),
                    true,
                )
                .clicked()
                {
                    *invoice_clicked = true;
                }
                ui.add_space(8.0);
                let gap = 8.0;
                if content_w >= 360.0 {
                    let tile_w = ((content_w - gap) / 2.0).floor();
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        ui.allocate_ui_with_layout(
                            Vec2::new(tile_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                theme::constrain_width(ui, tile_w);
                                if action_tile(
                                    ui,
                                    pal,
                                    tile_w,
                                    86.0,
                                    theme::Icon::Import,
                                    app.t("Gesliced 3MF importeren", "Import sliced 3MF"),
                                    app.t("Bereken kosten uit 3MF", "Calculate costs from 3MF"),
                                    false,
                                )
                                .clicked()
                                {
                                    *import_clicked = true;
                                }
                            },
                        );
                        ui.allocate_ui_with_layout(
                            Vec2::new(tile_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                theme::constrain_width(ui, tile_w);
                                if action_tile(
                                    ui,
                                    pal,
                                    tile_w,
                                    86.0,
                                    theme::Icon::Prints,
                                    app.t("Alle prints bekijken", "View all prints"),
                                    app.t("Zoeken, filteren en openen", "Search, filter and open"),
                                    false,
                                )
                                .clicked()
                                {
                                    app.page = Page::Prints;
                                }
                            },
                        );
                    });
                } else {
                    if action_tile(
                        ui,
                        pal,
                        content_w,
                        86.0,
                        theme::Icon::Import,
                        app.t("Gesliced 3MF importeren", "Import sliced 3MF"),
                        app.t("Bereken kosten uit 3MF", "Calculate costs from 3MF"),
                        false,
                    )
                    .clicked()
                    {
                        *import_clicked = true;
                    }
                    ui.add_space(gap);
                    if action_tile(
                        ui,
                        pal,
                        content_w,
                        86.0,
                        theme::Icon::Prints,
                        app.t("Alle prints bekijken", "View all prints"),
                        app.t("Zoeken, filteren en openen", "Search, filter and open"),
                        false,
                    )
                    .clicked()
                    {
                        app.page = Page::Prints;
                    }
                }
            });
        });
}

#[allow(clippy::too_many_arguments)]
fn action_tile(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    width: f32,
    height: f32,
    icon: theme::Icon,
    title: &str,
    subtitle: &str,
    featured: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let hovered = response.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let painter = ui.painter();
    let fill = if featured {
        if hovered {
            theme::alpha(pal.accent, 30)
        } else {
            theme::alpha(pal.accent, 18)
        }
    } else if hovered {
        theme::alpha(pal.accent, 12)
    } else {
        pal.surface_alt
    };
    let stroke = if hovered {
        egui::Stroke::new(1.0, pal.accent)
    } else if featured {
        egui::Stroke::new(1.0, theme::alpha(pal.accent, 90))
    } else {
        egui::Stroke::new(1.0, pal.border)
    };
    painter.rect_filled(rect, 9.0, fill);
    painter.rect_stroke(rect, 9.0, stroke);

    if featured {
        let bar = Rect::from_min_size(
            egui::pos2(rect.left() + 8.0, rect.top() + 11.0),
            Vec2::new(3.0, (height - 22.0).max(16.0)),
        );
        painter.rect_filled(bar, 1.5, pal.accent);
        let icon_rect = Rect::from_min_size(
            egui::pos2(rect.left() + 18.0, rect.center().y - 16.0),
            Vec2::splat(32.0),
        );
        painter.rect_filled(icon_rect, 8.0, pal.accent);
        theme::draw_icon(painter, icon_rect.center(), icon, Color32::WHITE);
        let text_x = icon_rect.right() + 10.0;
        let text_w = (rect.right() - 34.0 - text_x).max(60.0);
        let title_font = FontId::new(12.8, theme::bold());
        let title_text = fit_text(painter, title, 12.8, theme::bold(), text_w);
        painter.text(
            egui::pos2(text_x, rect.center().y - 14.5),
            egui::Align2::LEFT_TOP,
            title_text,
            title_font,
            pal.ink_text(),
        );
        let sub_text = fit_text(painter, subtitle, 10.5, FontFamily::Proportional, text_w);
        painter.text(
            egui::pos2(text_x, rect.center().y + 2.0),
            egui::Align2::LEFT_TOP,
            sub_text,
            FontId::new(10.5, FontFamily::Proportional),
            pal.muted,
        );
        theme::draw_icon(
            painter,
            egui::pos2(rect.right() - 18.0, rect.center().y),
            theme::Icon::ArrowRight,
            pal.accent_dark,
        );
    } else {
        let icon_rect = Rect::from_min_size(
            egui::pos2(rect.left() + 12.0, rect.top() + 10.0),
            Vec2::splat(28.0),
        );
        painter.rect_filled(icon_rect, 7.0, pal.surface);
        painter.rect_stroke(
            icon_rect,
            7.0,
            egui::Stroke::new(1.0, pal.border),
        );
        theme::draw_icon(painter, icon_rect.center(), icon, pal.accent_dark);
        theme::draw_icon(
            painter,
            egui::pos2(rect.right() - 17.0, rect.top() + 22.0),
            theme::Icon::ChevronRight,
            pal.muted,
        );
        let max_w = (width - 24.0).max(60.0);
        let title_text = fit_text(painter, title, 12.2, theme::bold(), max_w);
        painter.text(
            egui::pos2(rect.left() + 12.0, rect.top() + 43.0),
            egui::Align2::LEFT_TOP,
            title_text,
            FontId::new(12.2, theme::bold()),
            if hovered { pal.accent_dark } else { pal.ink_text() },
        );
        let sub_text = fit_text(painter, subtitle, 10.4, FontFamily::Proportional, max_w);
        painter.text(
            egui::pos2(rect.left() + 12.0, rect.top() + 62.0),
            egui::Align2::LEFT_TOP,
            sub_text,
            FontId::new(10.4, FontFamily::Proportional),
            pal.muted,
        );
    }
    response
}

fn recent_panel(
    app: &mut App,
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    jobs: &[PrintJob],
    open_id: &mut Option<i64>,
    import_clicked: &mut bool,
) {
    let outer = ui.available_width().max(240.0);
    let inner = theme::card_content_width(outer);
    theme::card(pal).show(ui, |ui| {
        ui.vertical(|ui| {
            theme::constrain_width(ui, inner);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    theme::heading(ui, app.t("Recente prints", "Recent prints"), 16.0, pal.ink_text());
                    ui.label(
                        RichText::new(app.t(
                            "De laatst toegevoegde printbestanden",
                            "The most recently added print files",
                        ))
                        .size(11.2)
                        .color(pal.muted),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::ghost(
                        ui,
                        pal,
                        &format!("{}  \u{2192}", app.t("Alles bekijken", "View all")),
                    )
                    .clicked()
                    {
                        app.page = Page::Prints;
                    }
                });
            });
            ui.add_space(12.0);
            if jobs.is_empty() {
                first_steps(ui, pal, app, import_clicked);
                return;
            }
            let gap = 12.0;
            let cols = if inner >= 800.0 { 2 } else { 1 };
            let card_w = ((inner - gap * (cols as f32 - 1.0)) / cols as f32).floor();
            let lang = app.lang;
            let thumbs = &mut app.thumbs;
            for (row_index, chunk) in jobs.chunks(cols).enumerate() {
                if row_index > 0 {
                    ui.add_space(gap);
                }
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for job in chunk {
                        ui.allocate_ui_with_layout(
                            Vec2::new(card_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                theme::constrain_width(ui, card_w);
                                let response = recent_card(ui, pal, thumbs, job, card_w, lang);
                                if response.clicked() {
                                    *open_id = job.id;
                                }
                            },
                        );
                    }
                });
            }
        });
    });
}

fn recent_card(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    thumbs: &mut Thumbs,
    job: &PrintJob,
    width: f32,
    lang: Lang,
) -> egui::Response {
    let height = 100.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let hovered = response.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let painter = ui.painter();
    painter.rect_filled(rect, 10.0, pal.surface_alt);
    painter.rect_stroke(
        rect,
        10.0,
        egui::Stroke::new(
            1.0,
            if hovered {
                pal.accent
            } else {
                theme::alpha(pal.border, 190)
            },
        ),
    );

    // Larger preview so the card shows what the print actually looks like.
    let thumb_size = 76.0;
    let thumb_rect = Rect::from_min_size(
        egui::pos2(rect.left() + 12.0, rect.center().y - thumb_size / 2.0),
        Vec2::splat(thumb_size),
    );
    painter.rect_filled(thumb_rect, 8.0, pal.surface);
    painter.rect_stroke(
        thumb_rect,
        8.0,
        egui::Stroke::new(1.0, theme::alpha(pal.border, 180)),
    );
    if let Some(texture) = thumbs.get(ui.ctx(), &job.thumbnail_path) {
        let image = egui::Image::new(egui::load::SizedTexture::new(
            texture.id(),
            thumb_rect.size(),
        ))
        .rounding(8.0);
        image.paint_at(ui, thumb_rect);
    } else {
        theme::draw_icon(
            painter,
            thumb_rect.center(),
            theme::Icon::Printer,
            pal.muted,
        );
    }

    let text_x = thumb_rect.right() + 14.0;
    let right = rect.right() - 14.0;
    let text_w = (right - text_x).max(80.0);
    let status_text = crate::i18n::status_text(lang, &job.status);
    let pill_w = paint_status_pill(painter, pal, right, rect.top() + 12.0, &job.status, status_text);
    let title_w = (text_w - pill_w - 8.0).max(60.0);
    let title = fit_text(painter, &job.name, 14.0, theme::bold(), title_w);
    painter.text(
        egui::pos2(text_x, rect.top() + 12.0),
        egui::Align2::LEFT_TOP,
        title,
        FontId::new(14.0, theme::bold()),
        pal.ink_text(),
    );
    let meta = job_meta(job, lang);
    let meta_fit = fit_text(painter, &meta, 11.0, FontFamily::Proportional, text_w);
    painter.text(
        egui::pos2(text_x, rect.top() + 35.0),
        egui::Align2::LEFT_TOP,
        meta_fit,
        FontId::new(11.0, FontFamily::Proportional),
        pal.muted,
    );
    let open_text = lang.pick("Openen  \u{2192}", "Open  \u{2192}");
    painter.text(
        egui::pos2(text_x, rect.top() + 66.0),
        egui::Align2::LEFT_TOP,
        open_text,
        FontId::new(11.3, theme::bold()),
        pal.accent_dark,
    );
    let cost = format::money(job.effective_total_cost_cents());
    let cost_galley = painter.layout_no_wrap(cost, FontId::new(15.0, theme::bold()), pal.ink_text());
    painter.galley(
        egui::pos2(
            right - cost_galley.size().x,
            rect.top() + 63.0,
        ),
        cost_galley,
        pal.ink_text(),
    );
    response
}

fn paint_status_pill(
    painter: &egui::Painter,
    pal: &theme::Palette,
    right: f32,
    top: f32,
    status: &str,
    label: &str,
) -> f32 {
    let color = pal.status(status);
    let galley = painter.layout_no_wrap(label.to_string(), FontId::new(10.3, theme::bold()), color);
    let width = galley.size().x + 26.0;
    let rect = Rect::from_min_size(egui::pos2(right - width, top), Vec2::new(width, 22.0));
    painter.rect_filled(rect, 6.0, pal.soft(color));
    painter.circle_filled(egui::pos2(rect.left() + 10.0, rect.center().y), 2.5, color);
    painter.galley(
        egui::pos2(
            rect.left() + 17.0,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        color,
    );
    width
}

fn job_meta(job: &PrintJob, lang: Lang) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !job.project_name.trim().is_empty() {
        parts.push(job.project_name.trim().to_string());
    }
    parts.push(format::date(&job.imported_at));
    if job.total_grams > 0.0 {
        parts.push(format::grams(job.total_grams));
    }
    if job.print_time_seconds > 0 {
        parts.push(format::duration_for(job.print_time_seconds, lang));
    }
    if !job.materials_summary.trim().is_empty() {
        let first = job.materials_summary.split(',').next().unwrap_or("").trim();
        if !first.is_empty() {
            parts.push(first.to_string());
        }
    }
    parts.join("  \u{00b7}  ")
}

/// Compact bar chart: 3 grid lines, readable amounts and only one strong
/// accent bar (the current month). Hovering any month shows the exact value.
fn month_chart(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    months: &[(String, i64)],
    lang: Lang,
    height: f32,
) {
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let painter = ui.painter().clone();
    let chart = Rect::from_min_max(
        egui::pos2(rect.left() + 42.0, rect.top() + 12.0),
        egui::pos2(rect.right() - 4.0, rect.bottom() - 22.0),
    );
    let max_value = months.iter().map(|(_, value)| *value).max().unwrap_or(0).max(1);
    let has_data = months.iter().any(|(_, value)| *value > 0);
    for step in 0..3 {
        let share = step as f32 / 2.0;
        let y = chart.bottom() - share * chart.height();
        painter.line_segment(
            [egui::pos2(chart.left(), y), egui::pos2(chart.right(), y)],
            egui::Stroke::new(
                1.0,
                if step == 0 {
                    pal.border
                } else {
                    theme::alpha(pal.border, 115)
                },
            ),
        );
        let value = (max_value as f32 * share) as i64;
        let symbol = format::current_currency().symbol();
        let label = if !has_data {
            String::new()
        } else if value >= 100_000 {
            format!("{symbol} {:.0}k", value as f32 / 100_000.0)
        } else if max_value < 1000 {
            format!("{symbol} {:.2}", value as f32 / 100.0)
        } else {
            format!("{symbol} {:.0}", value as f32 / 100.0)
        };
        painter.text(
            egui::pos2(rect.left(), y),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::new(9.5, FontFamily::Proportional),
            pal.muted,
        );
    }

    let count = months.len().max(1);
    let slot = chart.width() / count as f32;
    let bar_width = (slot * 0.36).clamp(14.0, 34.0);
    for (index, (key, value)) in months.iter().enumerate() {
        let center_x = chart.left() + slot * (index as f32 + 0.5);
        let is_last = index + 1 == months.len();
        let bar_height = if *value > 0 {
            ((*value as f32 / max_value as f32) * (chart.height() - 20.0)).max(5.0)
        } else {
            0.0
        };
        let slot_rect = Rect::from_min_max(
            egui::pos2(center_x - slot / 2.0, chart.top() - 4.0),
            egui::pos2(center_x + slot / 2.0, rect.bottom()),
        );
        let response = ui.interact(
            slot_rect,
            ui.id().with(("dashboard_month", key)),
            Sense::hover(),
        );
        let hovered = response.hovered();
        if hovered {
            painter.rect_filled(
                Rect::from_min_max(
                    egui::pos2(center_x - bar_width / 2.0 - 6.0, chart.top()),
                    egui::pos2(center_x + bar_width / 2.0 + 6.0, chart.bottom()),
                ),
                7.0,
                theme::alpha(pal.accent, 16),
            );
            response.on_hover_text(format!(
                "{}: {}",
                format::month_label(key),
                format::money(*value)
            ));
        }
        if bar_height > 0.0 {
            let bar = Rect::from_min_max(
                egui::pos2(center_x - bar_width / 2.0, chart.bottom() - bar_height),
                egui::pos2(center_x + bar_width / 2.0, chart.bottom()),
            );
            let color = if is_last {
                pal.accent
            } else if hovered {
                theme::alpha(pal.accent, 200)
            } else {
                theme::alpha(pal.accent, 105)
            };
            painter.rect_filled(
                bar,
                egui::Rounding {
                    nw: 4.0,
                    ne: 4.0,
                    sw: 1.0,
                    se: 1.0,
                },
                color,
            );
            let label = format::money_plain(*value);
            let label = if index + 1 == months.len() || hovered {
                label
            } else {
                String::new()
            };
            if !label.is_empty() {
                painter.text(
                    egui::pos2(center_x, bar.top() - 4.0),
                    egui::Align2::CENTER_BOTTOM,
                    label,
                    FontId::new(9.6, theme::bold()),
                    pal.ink_text(),
                );
            }
        } else {
            painter.line_segment(
                [
                    egui::pos2(center_x - bar_width * 0.22, chart.bottom() - 2.0),
                    egui::pos2(center_x + bar_width * 0.22, chart.bottom() - 2.0),
                ],
                egui::Stroke::new(2.0, theme::alpha(pal.muted, 70)),
            );
        }
        painter.text(
            egui::pos2(center_x, chart.bottom() + 11.0),
            egui::Align2::CENTER_TOP,
            format::month_label(key),
            FontId::new(
                10.0,
                if is_last {
                    theme::bold()
                } else {
                    FontFamily::Proportional
                },
            ),
            if is_last { pal.ink_text() } else { pal.muted },
        );
    }
    if !has_data {
        painter.text(
            chart.center(),
            egui::Align2::CENTER_CENTER,
            lang.pick(
                "Nog geen kosten in deze periode",
                "No costs in this period yet",
            ),
            FontId::new(11.5, FontFamily::Proportional),
            pal.muted,
        );
    }
}

fn first_steps(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    app: &App,
    import_clicked: &mut bool,
) {
    egui::Frame::none()
        .fill(pal.surface_alt)
        .rounding(10.0)
        .stroke(egui::Stroke::new(1.0, theme::alpha(pal.border, 190)))
        .inner_margin(egui::Margin::same(18.0))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                theme::heading(
                    ui,
                    app.t(
                        "Je eerste afrekening in drie stappen",
                        "Your first statement in three steps",
                    ),
                    15.0,
                    pal.ink_text(),
                );
                ui.label(
                    RichText::new(app.t(
                        "Importeer een gesliced printbestand. PrintBill leest tijd, gewicht en filament automatisch uit.",
                        "Import a sliced print file. PrintBill reads time, weight and filament automatically.",
                    ))
                    .size(11.4)
                    .color(pal.muted),
                );
                ui.add_space(14.0);
                let width = ui.available_width();
                let cols = if width >= 680.0 { 3 } else { 1 };
                let gap = 16.0;
                let item_w = ((width - gap * (cols as f32 - 1.0)) / cols as f32).floor();
                let steps = [
                    (
                        "01",
                        app.t("Importeer een gesliced 3MF", "Import a sliced 3MF"),
                        app.t(
                            "Kies een .3mf of .gcode.3mf uit Bambu Studio of OrcaSlicer.",
                            "Choose a .3mf or .gcode.3mf from Bambu Studio or OrcaSlicer.",
                        ),
                    ),
                    (
                        "02",
                        app.t("Controleer de kosten", "Check the costs"),
                        app.t(
                            "Stel een filamentprijs in als die nog ontbreekt.",
                            "Set a filament price if one is still missing.",
                        ),
                    ),
                    (
                        "03",
                        app.t("Maak de afrekening", "Make the statement"),
                        app.t(
                            "Kies prints, bekijk het totaal en maak de PDF.",
                            "Choose prints, review the total and make the PDF.",
                        ),
                    ),
                ];
                for chunk in steps.chunks(cols) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for (number, title, body) in chunk {
                            ui.allocate_ui_with_layout(
                                Vec2::new(item_w, 0.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    theme::constrain_width(ui, item_w);
                                    ui.horizontal(|ui| {
                                        let (dot, _) = ui.allocate_exact_size(
                                            Vec2::splat(22.0),
                                            Sense::hover(),
                                        );
                                        ui.painter().circle_filled(dot.center(), 11.0, pal.accent);
                                        ui.painter().text(
                                            dot.center(),
                                            egui::Align2::CENTER_CENTER,
                                            *number,
                                            FontId::new(9.0, theme::bold()),
                                            Color32::WHITE,
                                        );
                                        ui.label(
                                            RichText::new(*title)
                                                .size(12.5)
                                                .family(theme::bold())
                                                .color(pal.ink_text()),
                                        );
                                    });
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(*body).size(11.0).color(pal.muted),
                                        )
                                        .wrap(),
                                    );
                                },
                            );
                        }
                    });
                    if chunk.as_ptr() != steps.last().map(|s| s as *const _).unwrap_or(chunk.as_ptr()) {
                        ui.add_space(12.0);
                    }
                }
                ui.add_space(14.0);
                if theme::primary(
                    ui,
                    pal,
                    app.t("Gesliced 3MF importeren", "Import sliced 3MF"),
                )
                .clicked()
                {
                    *import_clicked = true;
                }
            });
        });
}

fn fit_text(
    painter: &egui::Painter,
    text: &str,
    size: f32,
    family: FontFamily,
    max_width: f32,
) -> String {
    if max_width <= 0.0 {
        return String::new();
    }
    let fits = |candidate: &str| {
        painter
            .layout_no_wrap(candidate.to_string(), FontId::new(size, family.clone()), Color32::WHITE)
            .size()
            .x
            <= max_width
    };
    if fits(text) {
        return text.to_string();
    }
    let mut out = text.to_string();
    while !out.is_empty() {
        out.pop();
        let candidate = format!("{}...", out.trim_end());
        if fits(&candidate) {
            return candidate;
        }
    }
    "...".to_string()
}

pub fn empty_state(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    title: &str,
    body: &str,
    action: &str,
    clicked: &mut bool,
) {
    ui.add_space(8.0);
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(54.0), Sense::hover());
        ui.painter().rect_filled(rect, 12.0, pal.accent_soft);
        theme::draw_icon(ui.painter(), rect.center(), theme::Icon::Printer, pal.accent_dark);
        ui.add_space(10.0);
        ui.label(
            RichText::new(title)
                .size(16.0)
                .family(theme::bold())
                .color(pal.text),
        );
        ui.add(
            egui::Label::new(RichText::new(body).size(12.0).color(pal.muted)).wrap(),
        );
        ui.add_space(12.0);
        if theme::primary(ui, pal, action).clicked() {
            *clicked = true;
        }
    });
    ui.add_space(8.0);
}
