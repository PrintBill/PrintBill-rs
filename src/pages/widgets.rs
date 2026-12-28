//! Shared building blocks of all screens: dialogs, tabs, key figures, list rows,
//! and tables.

use eframe::egui;
use egui::{Color32, RichText, Sense, Vec2};

use crate::theme;

/// Shared dialog: title, scrollable body and a footer that stays visible.
/// The page behind it is dimmed and does not react to clicks.
fn dialog(
    ctx: &egui::Context,
    pal: &theme::Palette,
    title: &str,
    subtitle: &str,
    width: f32,
    reserved: f32,
    add: impl FnOnce(&mut egui::Ui),
    footer: impl FnOnce(&mut egui::Ui),
) {
    let screen = ctx.screen_rect();
    let width = width.min((screen.width() - 32.0).max(300.0));
    let max_body = (screen.height() - reserved).max(140.0);
    egui::Window::new(title)
        .id(egui::Id::new(("printbill_modal", title)))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(theme::modal_frame(pal))
        .min_width(width)
        .max_width(width)
        .show(ctx, |ui| {
            ui.set_width(width - 48.0);
            ui.set_max_width(width - 48.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.add(egui::Label::new(RichText::new(title).size(19.0).family(theme::bold()).color(pal.text)).wrap());
                if !subtitle.is_empty() {
                    ui.add(egui::Label::new(RichText::new(subtitle).size(12.0).color(pal.muted)).wrap());
                }
            });
            ui.add_space(14.0);
            egui::ScrollArea::vertical()
                .id_salt(("printbill_modal_body", title))
                .max_height(max_body)
                .min_scrolled_height(max_body)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    theme::constrain_width(ui, ui.available_width());
                    add(ui);
                });
            footer(ui);
        });
}

pub fn modal(
    ctx: &egui::Context,
    pal: &theme::Palette,
    title: &str,
    subtitle: &str,
    width: f32,
    add: impl FnOnce(&mut egui::Ui),
) {
    dialog(ctx, pal, title, subtitle, width, 160.0, add, |_| {});
}

pub fn modal_with_footer(
    ctx: &egui::Context,
    pal: &theme::Palette,
    title: &str,
    subtitle: &str,
    width: f32,
    add: impl FnOnce(&mut egui::Ui),
    footer: impl FnOnce(&mut egui::Ui),
) {
    dialog(ctx, pal, title, subtitle, width, 220.0, add, footer);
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

/// Views of one page. The line under the active view ties it to the content.
pub fn tabs(ui: &mut egui::Ui, pal: &theme::Palette, labels: &[&str], current: usize) -> Option<usize> {
    let mut clicked = None;
    let row = ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(22.0, 0.0);
        for (index, label) in labels.iter().enumerate() {
            let active = index == current;
            let measure = |color| {
                ui.painter().layout_no_wrap(label.to_string(), egui::FontId::new(13.5, theme::bold()), color)
            };
            let size = measure(pal.text).size();
            let (rect, response) = ui.allocate_exact_size(Vec2::new(size.x, 36.0), Sense::click());
            response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, active, *label));
            let color = if active || response.hovered() || response.has_focus() { pal.text } else { pal.muted };
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::new(13.5, theme::bold()), color);
            if active || response.has_focus() {
                let line = egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - 2.5), rect.max);
                ui.painter().rect_filled(line, 1.0, if active { pal.accent } else { pal.muted });
            }
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                clicked = Some(index);
            }
        }
    });
    let right = row.response.rect.left() + ui.available_width();
    ui.painter().hline(row.response.rect.left()..=right, row.response.rect.bottom() - 0.5, egui::Stroke::new(1.0, pal.border));
    ui.add_space(8.0);
    clicked
}

/// Key figures of a page in one line, separated by space and hairlines.
pub fn metrics(ui: &mut egui::Ui, pal: &theme::Palette, items: &[(&str, String, Option<Color32>)]) {
    let full = ui.available_width();
    let cols = ((full / 165.0).floor() as usize).clamp(1, items.len().max(1));
    let width = full / cols as f32;
    for row in items.chunks(cols) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(full, 58.0), Sense::hover());
        for (index, (label, value, color)) in row.iter().enumerate() {
            let left = rect.left() + width * index as f32 + if index > 0 { 18.0 } else { 0.0 };
            if index > 0 {
                ui.painter().vline(left - 18.0, rect.top() + 6.0..=rect.bottom() - 6.0, egui::Stroke::new(1.0, pal.border));
            }
            let area = egui::Rect::from_min_max(egui::pos2(left, rect.top()), egui::pos2(rect.left() + width * (index + 1) as f32 - 8.0, rect.bottom()));
            let painter = ui.painter().with_clip_rect(area);
            painter.text(area.left_top() + Vec2::new(0.0, 6.0), egui::Align2::LEFT_TOP, label, egui::FontId::proportional(11.5), pal.muted);
            // A colour is only used where the figure asks for attention.
            let attention = color.filter(|color| *color == pal.danger).filter(|_| value != "0");
            painter.text(area.left_bottom() - Vec2::new(0.0, 5.0), egui::Align2::LEFT_BOTTOM, value, egui::FontId::new(19.0, theme::bold()), attention.unwrap_or(pal.text));
        }
        ui.add_space(6.0);
    }
}

/// Column rectangles of a list row. A width of 20 or more is in pixels, a
/// smaller one is a share of the remaining space.
pub fn columns(row: egui::Rect, widths: &[f32]) -> Vec<egui::Rect> {
    const GAP: f32 = 18.0;
    let fixed: f32 = widths.iter().filter(|w| **w >= 20.0).sum();
    let shares: f32 = widths.iter().filter(|w| **w < 20.0).sum::<f32>().max(0.01);
    let free = (row.width() - fixed - GAP * widths.len().saturating_sub(1) as f32).max(40.0);
    let mut left = row.left();
    widths
        .iter()
        .map(|width| {
            let width = if *width >= 20.0 { *width } else { free * width / shares };
            let rect = egui::Rect::from_min_size(egui::pos2(left, row.top()), Vec2::new(width, row.height()));
            left += width + GAP;
            rect
        })
        .collect()
}

/// Content in a fixed cell. It never changes the size of the row around it.
pub fn cell<R>(ui: &mut egui::Ui, rect: egui::Rect, right: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let layout = if right {
        egui::Layout::right_to_left(egui::Align::Center)
    } else {
        egui::Layout::left_to_right(egui::Align::Center)
    };
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout));
    child.set_clip_rect(ui.clip_rect().intersect(rect.expand(3.0)));
    child.spacing_mut().item_spacing.x = 8.0;
    add(&mut child)
}

pub fn text_cell(ui: &mut egui::Ui, rect: egui::Rect, right: bool, text: &str, size: f32, strong: bool, color: Color32) {
    let family = if strong { theme::bold() } else { egui::FontFamily::Proportional };
    cell(ui, rect, right, |ui| {
        ui.add(egui::Label::new(RichText::new(text).size(size).family(family).color(color)).selectable(false).truncate())
    });
}

/// A clickable list row with hover feedback and a hairline below it.
pub fn list_row(ui: &mut egui::Ui, pal: &theme::Palette, height: f32, active: bool) -> (egui::Rect, egui::Response) {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    if active {
        ui.painter().rect_filled(rect, 6.0, pal.accent_soft);
    } else if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, 6.0, pal.hover());
    }
    ui.painter().hline(rect.x_range(), rect.bottom(), egui::Stroke::new(1.0, theme::alpha(pal.border, 150)));
    (rect.shrink2(Vec2::new(10.0, 0.0)), response.on_hover_cursor(egui::CursorIcon::PointingHand))
}

pub fn list_header(ui: &mut egui::Ui, pal: &theme::Palette, titles: &[(&str, bool)], widths: &[f32]) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.bottom(), egui::Stroke::new(1.0, pal.border));
    for ((title, right), area) in titles.iter().zip(columns(rect.shrink2(Vec2::new(10.0, 0.0)), widths)) {
        text_cell(ui, area, *right, title, 11.5, false, pal.muted);
    }
}

/// Menu with the less used actions of a row.
pub fn more_menu(ui: &mut egui::Ui, pal: &theme::Palette, add: impl FnOnce(&mut egui::Ui)) {
    ui.spacing_mut().button_padding = Vec2::new(6.0, 3.0);
    ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::NONE;
    let dots = RichText::new("\u{00b7}\u{00b7}\u{00b7}").size(18.0).family(theme::bold()).color(pal.muted);
    ui.menu_button(dots, |ui| {
        ui.set_min_width(180.0);
        ui.spacing_mut().button_padding = Vec2::new(10.0, 5.0);
        add(ui);
    });
}

pub fn section(ui: &mut egui::Ui, pal: &theme::Palette, title: &str) {
    ui.label(RichText::new(title).size(15.5).family(theme::bold()).color(pal.text));
    ui.add_space(2.0);
}

/// On/off switch.
pub fn switch(ui: &mut egui::Ui, pal: &theme::Palette, value: &mut bool, label: &str) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(40.0, 24.0), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    let on = *value;
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, label));
    let track = if on { pal.accent } else { theme::alpha(pal.muted, if response.hovered() { 150 } else { 115 }) };
    ui.painter().rect_filled(rect, 12.0, track);
    if response.has_focus() {
        ui.painter().rect_stroke(rect.expand(2.5), 14.0, egui::Stroke::new(2.0, theme::alpha(pal.accent, 150)));
    }
    let x = egui::lerp(rect.left() + 12.0..=rect.right() - 12.0, ui.ctx().animate_bool(response.id, on));
    ui.painter().circle_filled(egui::pos2(x, rect.center().y), 9.0, Color32::WHITE);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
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
    // Figures line up on the right, text and dates on the left.
    let is_figure = |text: &String| {
        let date = text.len() == 10 && text.matches(['-', '/', '.']).count() == 2;
        !date && text.trim_start_matches(['-', '\u{20ac}', '$', '\u{a3}', ' ']).starts_with(|c: char| c.is_ascii_digit())
    };
    let right: Vec<bool> = (0..widths.len())
        .map(|col| col > 0 && rows.iter().any(|row| row.get(col).is_some_and(is_figure)) && rows.iter().all(|row| row.get(col).is_some_and(|text| text == "-" || is_figure(text))))
        .collect();
    let titles: Vec<(&str, bool)> = headers
        .iter()
        .enumerate()
        .map(|(col, title)| (title.as_str(), right.get(col).copied().unwrap_or(false)))
        .collect();
    if !titles.is_empty() {
        list_header(ui, pal, &titles, widths);
    }
    if rows.is_empty() {
        ui.add_space(12.0);
        ui.label(RichText::new(empty).size(12.5).color(pal.muted));
        ui.add_space(12.0);
        return None;
    }
    let mut clicked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (index, row) in rows.iter().enumerate() {
            let (rect, response) = list_row(ui, pal, 36.0, false);
            for ((col, text), area) in row.iter().enumerate().zip(columns(rect, widths)) {
                text_cell(ui, area, right.get(col).copied().unwrap_or(false), text, 12.5, false, pal.text);
            }
            if response.clicked() {
                clicked = Some(index);
            }
        }
    });
    clicked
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
        .selected_text(RichText::new(current).size(12.0).color(pal.text))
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
