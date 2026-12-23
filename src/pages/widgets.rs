//! Small shared building blocks for the new report and business screens.
//! They use the same palette, frames and buttons as the existing pages.

use eframe::egui;
use egui::{Color32, RichText, Sense, Vec2};

use crate::theme;

pub fn modal(
    ctx: &egui::Context,
    pal: &theme::Palette,
    title: &str,
    subtitle: &str,
    width: f32,
    add: impl FnOnce(&mut egui::Ui),
) {
    let screen = ctx.screen_rect();
    let width = width.min((screen.width() - 32.0).max(300.0));
    let max_body = (screen.height() - 170.0).max(160.0);
    egui::Window::new(title)
        .id(egui::Id::new(("extra_modal", title)))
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
                                .size(19.0)
                                .family(theme::bold())
                                .color(pal.text),
                        );
                        ui.add(
                            egui::Label::new(RichText::new(subtitle).size(11.5).color(pal.muted)).wrap(),
                        );
                    });
                });
                ui.add_space(10.0);
                theme::divider(ui, pal);
                ui.add_space(12.0);
                egui::ScrollArea::vertical()
                    .id_salt(("extra_modal_body", title))
                    .max_height(max_body)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        theme::constrain_width(ui, ui.available_width());
                        add(ui);
                    });
            });
        });
}

/// Modal with a scrollable body and a footer that stays visible.
pub fn modal_with_footer(
    ctx: &egui::Context,
    pal: &theme::Palette,
    title: &str,
    subtitle: &str,
    width: f32,
    add: impl FnOnce(&mut egui::Ui),
    footer: impl FnOnce(&mut egui::Ui),
) {
    let screen = ctx.screen_rect();
    let width = width.min((screen.width() - 32.0).max(300.0));
    let max_body = (screen.height() - 220.0).max(140.0);
    egui::Window::new(title)
        .id(egui::Id::new(("extra_modal", title)))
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
                                .size(19.0)
                                .family(theme::bold())
                                .color(pal.text),
                        );
                        ui.add(
                            egui::Label::new(RichText::new(subtitle).size(11.5).color(pal.muted)).wrap(),
                        );
                    });
                });
                ui.add_space(10.0);
                theme::divider(ui, pal);
                ui.add_space(10.0);
                egui::ScrollArea::vertical()
                    .id_salt(("extra_modal_body", title))
                    .max_height(max_body)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        theme::constrain_width(ui, ui.available_width());
                        add(ui);
                    });
                footer(ui);
            });
        });
}

pub fn footer_buttons(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    cancel: &mut bool,
    save: &mut bool,
    cancel_label: &str,
    save_label: &str,
) {
    ui.add_space(12.0);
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

pub fn error_banner(ui: &mut egui::Ui, pal: &theme::Palette, error: &Option<String>) {
    if let Some(error) = error {
        ui.add_space(6.0);
        theme::banner(pal, pal.danger).show(ui, |ui| {
            ui.label(RichText::new(error).size(11.5).color(pal.danger));
        });
        ui.add_space(4.0);
    }
}

pub fn tabs(ui: &mut egui::Ui, pal: &theme::Palette, labels: &[&str], current: usize) -> Option<usize> {
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(7.0, 6.0);
        for (index, label) in labels.iter().enumerate() {
            if theme::chip(ui, pal, label, index == current).clicked() {
                clicked = Some(index);
            }
        }
    });
    clicked
}

pub fn metrics(ui: &mut egui::Ui, pal: &theme::Palette, items: &[(&str, String, Option<Color32>)]) {
    let full = ui.available_width();
    let usable = (full - 34.0).max(200.0);
    let cols = if usable >= 760.0 {
        4
    } else if usable >= 480.0 {
        2
    } else {
        1
    };
    let gap = 12.0;
    let width = ((full - gap * (cols as f32 - 1.0)) / cols as f32).max(120.0);
    let mut index = 0;
    while index < items.len() {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
            for (label, value, color) in &items[index..(index + cols).min(items.len())] {
                egui::Frame::none()
                    .fill(pal.surface)
                    .rounding(10.0)
                    .stroke(egui::Stroke::new(1.0, pal.border))
                    .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                    .show(ui, |ui| {
                        ui.set_width((width - 30.0).max(80.0));
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(label.to_uppercase())
                                        .size(9.0)
                                        .family(theme::bold())
                                        .color(pal.muted),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(value)
                                            .size(17.0)
                                            .family(theme::bold())
                                            .color(pal.text),
                                    )
                                    .truncate(),
                                );
                            });
                            if let Some(color) = color {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                                    ui.painter().circle_filled(rect.center(), 4.0, *color);
                                });
                            }
                        });
                    });
            }
        });
        index += cols;
        if index < items.len() {
            ui.add_space(gap);
        }
    }
}

/// Simple report table. Widths are relative weights. Returns the clicked row.
pub fn table(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    headers: &[String],
    widths: &[f32],
    rows: &[Vec<String>],
    empty: &str,
) -> Option<usize> {
    table_impl(ui, pal, headers, widths, rows, empty, None, &[])
}

/// Report table where one column shows a real colour swatch before its label.
/// `swatches` holds the filament colour for each row.
pub fn table_with_swatches(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    headers: &[String],
    widths: &[f32],
    rows: &[Vec<String>],
    swatch_col: usize,
    swatches: &[String],
    empty: &str,
) -> Option<usize> {
    table_impl(ui, pal, headers, widths, rows, empty, Some(swatch_col), swatches)
}

fn table_impl(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    headers: &[String],
    widths: &[f32],
    rows: &[Vec<String>],
    empty: &str,
    swatch_col: Option<usize>,
    swatches: &[String],
) -> Option<usize> {
    let mut clicked = None;
    egui::Frame::none()
        .fill(pal.surface)
        .rounding(10.0)
        .stroke(egui::Stroke::new(1.0, pal.border))
        .inner_margin(egui::Margin::symmetric(12.0, 8.0))
        .show(ui, |ui| {
            let available = ui.available_width();
            let total: f32 = widths.iter().sum::<f32>().max(0.1);
            let col_w = |index: usize| -> f32 {
                ((available - 8.0) * widths.get(index).copied().unwrap_or(1.0) / total).max(24.0)
            };
            if !headers.is_empty() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (index, header) in headers.iter().enumerate() {
                        ui.allocate_ui_with_layout(
                            Vec2::new(col_w(index), 18.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.set_min_width(col_w(index));
                                ui.set_max_width(col_w(index));
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(header)
                                            .size(9.5)
                                            .family(theme::bold())
                                            .color(pal.muted),
                                    )
                                    .truncate(),
                                );
                            },
                        );
                    }
                });
                theme::divider(ui, pal);
            }
            if rows.is_empty() {
                ui.add_space(10.0);
                ui.label(RichText::new(empty).size(11.5).color(pal.muted));
                ui.add_space(10.0);
                return;
            }
            let mut stripe = false;
            for (row_index, row) in rows.iter().enumerate() {
                let fill = if stripe { pal.surface_alt } else { pal.surface };
                stripe = !stripe;
                let response = egui::Frame::none()
                    .fill(fill)
                    .rounding(5.0)
                    .inner_margin(egui::Margin::symmetric(3.0, 5.0))
                    .show(ui, |ui| {
                        ui.set_min_width(available);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            for (index, cell) in row.iter().enumerate() {
                                ui.allocate_ui_with_layout(
                                    Vec2::new(col_w(index), 18.0),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.set_min_width(col_w(index));
                                        ui.set_max_width(col_w(index));
                                        if swatch_col == Some(index) {
                                            ui.spacing_mut().item_spacing.x = 7.0;
                                            let hex = swatches.get(row_index).map(|value| value.as_str()).unwrap_or("");
                                            theme::color_swatch(ui, pal, hex);
                                        }
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(cell).size(11.5).color(pal.ink_text()),
                                            )
                                            .truncate(),
                                        );
                                    },
                                );
                            }
                        });
                    })
                    .response
                    .interact(Sense::click());
                if response.clicked() {
                    clicked = Some(row_index);
                }
            }
        });
    clicked
}

pub fn bar_chart(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    labels: &[String],
    values: &[f64],
    color: Color32,
    height: f32,
) {
    let width = ui.available_width().max(120.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 8.0, pal.surface);
    painter.rect_stroke(rect, 8.0, egui::Stroke::new(1.0, pal.border));
    if values.is_empty() || values.iter().all(|v| *v <= 0.0) {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "-",
            egui::FontId::proportional(11.0),
            pal.muted,
        );
        return;
    }
    let max = values.iter().cloned().fold(0.0f64, f64::max).max(1.0);
    let base = rect.bottom() - 20.0;
    let top = rect.top() + 8.0;
    let usable_h = (base - top).max(10.0);
    let slot = (rect.width() - 16.0) / values.len() as f32;
    let bar_w = (slot * 0.62).clamp(3.0, 26.0);
    for (index, value) in values.iter().enumerate() {
        let x = rect.left() + 8.0 + slot * index as f32 + (slot - bar_w) / 2.0;
        let h = ((*value / max) * usable_h as f64) as f32;
        let bar = egui::Rect::from_min_max(
            egui::pos2(x, base - h.max(1.0)),
            egui::pos2(x + bar_w, base),
        );
        painter.rect_filled(bar, 2.0, color);
        if let Some(label) = labels.get(index) {
            painter.text(
                egui::pos2(x + bar_w / 2.0, base + 10.0),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(8.5),
                pal.muted,
            );
        }
    }
    painter.line_segment(
        [egui::pos2(rect.left() + 6.0, base), egui::pos2(rect.right() - 6.0, base)],
        egui::Stroke::new(1.0, pal.border),
    );
}

pub fn dropdown<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    id: &str,
    selected: &mut T,
    options: &[(T, String)],
) {
    let current = options
        .iter()
        .find(|(value, _)| value == selected)
        .map(|(_, label)| label.clone())
        .unwrap_or_else(|| "-".to_string());
    egui::ComboBox::from_id_salt(id)
        .selected_text(RichText::new(current).size(12.0).color(pal.ink_text()))
        .width((ui.available_width() - 4.0).max(110.0))
        .show_ui(ui, |ui| {
            for (value, label) in options {
                ui.selectable_value(selected, value.clone(), label);
            }
        });
}

pub fn percent_input(cents: i64) -> String {
    format!("{:.2}", cents as f64 / 100.0)
}

pub fn parse_percent(text: &str) -> i64 {
    let cleaned = text.trim().replace(',', ".").replace('%', "");
    cleaned
        .parse::<f64>()
        .map(|v| (v * 100.0).round() as i64)
        .unwrap_or(0)
        .clamp(0, 100_000)
}

pub fn write_csv(path: &std::path::Path, rows: &[Vec<String>]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut content = String::from("\u{feff}");
    for row in rows {
        let cells: Vec<String> = row
            .iter()
            .map(|cell| {
                if cell.contains(';') || cell.contains('"') || cell.contains('\n') {
                    format!("\"{}\"", cell.replace('"', "\"\""))
                } else {
                    cell.clone()
                }
            })
            .collect();
        content.push_str(&cells.join(";"));
        content.push_str("\r\n");
    }
    std::fs::write(path, content).map_err(|e| e.to_string())
}
