//! Charts of the overview, reports and filament pages. All of them show the
//! exact figures on hover; colours belong to a cost type, never to a position.

use eframe::egui;
use egui::{pos2, Align2, Color32, FontFamily, FontId, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2};

use crate::format;
use crate::theme;

#[derive(Clone, Copy, PartialEq)]
pub enum Unit {
    /// Values are cents.
    Money,
    Grams,
    /// Values are seconds.
    Time,
    Count,
}

impl Unit {
    pub fn text(self, value: f64) -> String {
        match self {
            Unit::Money => format::money(value.round() as i64),
            Unit::Grams => format::grams(value),
            Unit::Time => format::duration_for(value.round() as i64, format::context().lang).to_string(),
            Unit::Count => format::number(value, 0),
        }
    }

    /// Short text for an axis, where zeros behind the comma only add noise.
    fn tick(self, value: f64) -> String {
        let plain = |value: f64| {
            let decimals = (0..2).find(|d| (value * 10f64.powi(*d) - (value * 10f64.powi(*d)).round()).abs() < 1e-6).unwrap_or(2);
            format::number(value, decimals as usize)
        };
        match self {
            Unit::Money if value.round() as i64 % 100 == 0 => format::money(value.round() as i64).replace(",00", "").replace(".00", ""),
            Unit::Grams if value >= 1000.0 => format!("{} kg", plain(value / 1000.0)),
            Unit::Grams => format!("{} g", plain(value)),
            Unit::Time => format!("{} {}", plain(value / 3600.0), format::context().lang.pick("u", "h")),
            _ => self.text(value),
        }
    }

    fn step_base(self) -> f64 {
        match self {
            Unit::Money => 1.0,
            Unit::Time => 3600.0,
            _ => 1.0,
        }
    }
}

pub struct Series {
    pub name: String,
    pub color: Color32,
    /// One value per label; a shorter list simply stops earlier.
    pub values: Vec<f64>,
}

impl Series {
    pub fn new(name: &str, color: Color32, values: Vec<f64>) -> Self {
        Self { name: name.to_string(), color, values }
    }
}

/// Three series colours that stay apart for colour-blind readers, chosen per
/// theme: material/revenue, electricity/costs and everything else.
pub fn series_colors(pal: &theme::Palette) -> [Color32; 3] {
    let hex = if pal.dark { ["#338ced", "#e76624", "#00a888"] } else { ["#257de0", "#f47230", "#00b894"] };
    hex.map(theme::parse_hex)
}

fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

fn strong(size: f32) -> FontId {
    FontId::new(size, theme::bold())
}

/// A round step so that about four grid lines cover `max`.
fn nice_step(max: f64, base: f64) -> f64 {
    let raw = (max / base / 4.0).max(f64::MIN_POSITIVE);
    let power = 10f64.powf(raw.log10().floor());
    let factor = [1.0, 2.0, 2.5, 5.0, 10.0].into_iter().find(|f| f * power >= raw * 0.999).unwrap_or(10.0);
    factor * power * base
}

struct Plot {
    rect: Rect,
    low: f64,
    high: f64,
}

impl Plot {
    fn y(&self, value: f64) -> f32 {
        let share = (value - self.low) / (self.high - self.low).max(f64::EPSILON);
        self.rect.bottom() - share as f32 * self.rect.height()
    }
}

/// Grid, axis texts and month labels. Returns the plot area.
fn frame(ui: &egui::Ui, pal: &theme::Palette, area: Rect, labels: &[String], range: (f64, f64), unit: Unit) -> Plot {
    let painter = ui.painter();
    let whole = matches!(unit, Unit::Count | Unit::Time);
    let step = {
        let step = nice_step(range.1.max(-range.0), unit.step_base());
        if whole { step.max(unit.step_base()).ceil() } else { step }
    };
    let high = (range.1 / step).ceil().max(if range.0 < 0.0 { 0.0 } else { 1.0 }) * step;
    let low = (range.0 / step).floor().min(0.0) * step;
    let ticks: Vec<f64> = (0..=((high - low) / step).round() as i32).map(|i| low + step * i as f64).collect();
    let texts: Vec<_> = ticks.iter().map(|v| painter.layout_no_wrap(unit.tick(*v), font(10.5), pal.muted)).collect();
    let gutter = texts.iter().map(|g| g.size().x).fold(0.0, f32::max) + 10.0;
    let plot = Plot { rect: Rect::from_min_max(area.min + Vec2::new(gutter, 8.0), area.max - Vec2::new(0.0, 24.0)), low, high };
    for (value, text) in ticks.iter().zip(texts) {
        let y = plot.y(*value).round() + 0.5;
        let zero = value.abs() < step * 0.01;
        painter.hline(plot.rect.x_range(), y, Stroke::new(1.0, if zero { theme::mix(pal.muted, pal.surface, 0.5) } else { theme::alpha(pal.border, 130) }));
        let size = text.size();
        painter.galley(pos2(plot.rect.left() - 10.0 - size.x, y - size.y / 2.0), text, pal.muted);
    }
    let slot = plot.rect.width() / labels.len().max(1) as f32;
    // Skip labels rather than letting them run into each other.
    let widest = labels.iter().map(|l| painter.layout_no_wrap(l.clone(), font(11.0), pal.muted).size().x).fold(0.0, f32::max);
    let every = ((widest + 6.0) / slot).ceil().max(1.0) as usize;
    for (index, label) in labels.iter().enumerate().filter(|(index, _)| index % every == 0) {
        painter.text(pos2(plot.rect.left() + slot * (index as f32 + 0.5), area.bottom()), Align2::CENTER_BOTTOM, label, font(11.0), pal.muted);
    }
    plot
}

fn tooltip(ui: &egui::Ui, pal: &theme::Palette, id: egui::Id, title: &str, rows: &[(Option<Color32>, String, String)]) {
    egui::show_tooltip_at_pointer(ui.ctx(), ui.layer_id(), id, |ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
        ui.label(RichText::new(title).size(12.5).family(theme::bold()).color(pal.text));
        egui::Grid::new(id.with("rows")).num_columns(2).spacing([18.0, 4.0]).show(ui, |ui| {
            for (color, name, value) in rows {
                ui.horizontal(|ui| {
                    if let Some(color) = color {
                        theme::dot(ui, *color, 4.0);
                    }
                    ui.label(RichText::new(name).size(12.0).color(pal.muted));
                });
                ui.label(RichText::new(value).size(12.0).family(theme::bold()).color(pal.text));
                ui.end_row();
            }
        });
    });
}

pub fn legend(ui: &mut egui::Ui, pal: &theme::Palette, items: &[(&str, Color32)]) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
        for (name, color) in items {
            theme::dot(ui, *color, 4.0);
            ui.label(RichText::new(*name).size(12.0).color(pal.muted));
            ui.add_space(10.0);
        }
    });
}

fn series_legend(ui: &mut egui::Ui, pal: &theme::Palette, series: &[Series]) {
    if series.len() > 1 {
        legend(ui, pal, &series.iter().map(|s| (s.name.as_str(), s.color)).collect::<Vec<_>>());
        ui.add_space(4.0);
    }
}

fn empty(ui: &mut egui::Ui, pal: &theme::Palette, rect: Rect) {
    let text = format::context().lang.pick("Nog geen gegevens in deze periode", "No data in this period yet");
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, font(12.5), pal.muted);
}

#[derive(Clone, Copy, PartialEq)]
pub enum Columns {
    Stacked,
    Grouped,
}

/// Columns per month. `soft` marks the first column that is an estimate.
pub fn columns(ui: &mut egui::Ui, pal: &theme::Palette, labels: &[String], series: &[Series], kind: Columns, unit: Unit, height: f32, soft: Option<usize>) {
    series_legend(ui, pal, series);
    let (area, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let at = |s: &Series, i: usize| s.values.get(i).copied().unwrap_or(0.0);
    let sums = |i: usize| series.iter().map(|s| at(s, i)).sum::<f64>();
    let all = || series.iter().flat_map(|s| s.values.iter().copied());
    let max = if kind == Columns::Stacked { (0..labels.len()).map(sums).fold(0.0, f64::max) } else { all().fold(0.0, f64::max) };
    let min = all().fold(0.0, f64::min);
    if max <= 0.0 && min >= 0.0 {
        return empty(ui, pal, area);
    }
    let plot = frame(ui, pal, area, labels, (min, max), unit);
    let slot = plot.rect.width() / labels.len() as f32;
    let zero = plot.y(0.0);
    for (index, label) in labels.iter().enumerate() {
        let hit = Rect::from_min_max(pos2(plot.rect.left() + slot * index as f32, area.top()), pos2(plot.rect.left() + slot * (index + 1) as f32, area.bottom()));
        let id = ui.id().with(("column", index));
        let hovered = ui.interact(hit, id, Sense::hover()).hovered();
        if hovered {
            ui.painter().rect_filled(hit.with_max_y(plot.rect.bottom()), 4.0, pal.hover());
        }
        let painter = ui.painter();
        let estimate = soft.is_some_and(|from| index >= from);
        let fill = |color: Color32| if estimate { theme::mix(color, pal.surface, 0.4) } else { color };
        let center = hit.center().x;
        if kind == Columns::Stacked {
            let width = (slot * 0.6).clamp(4.0, 30.0);
            let last = series.iter().rposition(|s| at(s, index) > 0.0);
            let mut bottom = zero;
            for (number, s) in series.iter().enumerate().filter(|(_, s)| at(s, index) > 0.0) {
                let top = bottom - (zero - plot.y(at(s, index)));
                let end = Some(number) == last;
                // A sliver of surface keeps the parts of a stack apart.
                let gap = if end || bottom - top < 3.0 { 0.0 } else { 1.5 };
                let round = if end { 4.0f32.min(bottom - top) } else { 0.0 };
                painter.rect_filled(Rect::from_min_max(pos2(center - width / 2.0, top + gap), pos2(center + width / 2.0, bottom)), Rounding { nw: round, ne: round, sw: 0.0, se: 0.0 }, fill(s.color));
                bottom = top;
            }
        } else {
            let count = series.len() as f32;
            let width = ((slot * 0.7 - 2.0 * (count - 1.0)) / count).clamp(3.0, 22.0);
            let left = center - (width * count + 2.0 * (count - 1.0)) / 2.0;
            for (number, s) in series.iter().enumerate() {
                let value = at(s, index);
                if value == 0.0 {
                    continue;
                }
                let x = left + number as f32 * (width + 2.0);
                let y = plot.y(value);
                let round = 4.0f32.min((zero - y).abs());
                let rounding = if value > 0.0 { Rounding { nw: round, ne: round, sw: 0.0, se: 0.0 } } else { Rounding { nw: 0.0, ne: 0.0, sw: round, se: round } };
                painter.rect_filled(Rect::from_min_max(pos2(x, y.min(zero)), pos2(x + width, y.max(zero))), rounding, fill(s.color));
            }
        }
        if hovered {
            let mut rows: Vec<_> = series.iter().map(|s| (Some(s.color), s.name.clone(), unit.text(at(s, index)))).collect();
            if kind == Columns::Stacked && series.len() > 1 {
                rows.push((None, format::context().lang.pick("Totaal", "Total").to_string(), unit.text(sums(index))));
            }
            tooltip(ui, pal, id, label, &rows);
        }
    }
}

/// Lines over the same labels, with the last value of the first line marked.
pub fn lines(ui: &mut egui::Ui, pal: &theme::Palette, labels: &[String], series: &[Series], unit: Unit, height: f32) {
    series_legend(ui, pal, series);
    let (area, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let max = series.iter().flat_map(|s| s.values.iter().copied()).fold(0.0, f64::max);
    let min = series.iter().flat_map(|s| s.values.iter().copied()).fold(0.0, f64::min);
    if max <= 0.0 && min >= 0.0 {
        return empty(ui, pal, area);
    }
    let plot = frame(ui, pal, area, labels, (min, max), unit);
    let slot = plot.rect.width() / labels.len().max(1) as f32;
    let point = |index: usize, value: f64| pos2(plot.rect.left() + slot * (index as f32 + 0.5), plot.y(value));
    let painter = ui.painter();
    if let Some(s) = series.first() {
        let points: Vec<Pos2> = s.values.iter().enumerate().map(|(i, v)| point(i, *v)).collect();
        let zero = plot.y(0.0);
        let mut mesh = egui::Mesh::default();
        for p in &points {
            mesh.colored_vertex(*p, s.color.gamma_multiply(0.13));
            mesh.colored_vertex(pos2(p.x, zero), s.color.gamma_multiply(0.13));
        }
        for i in 0..points.len().saturating_sub(1) as u32 {
            mesh.add_triangle(i * 2, i * 2 + 1, i * 2 + 2);
            mesh.add_triangle(i * 2 + 1, i * 2 + 2, i * 2 + 3);
        }
        painter.add(mesh);
    }
    // The first series is the one the chart is about, so it is drawn on top.
    for (number, s) in series.iter().enumerate().rev() {
        let points: Vec<Pos2> = s.values.iter().enumerate().map(|(i, v)| point(i, *v)).collect();
        if let Some(last) = points.last().copied() {
            painter.add(egui::Shape::line(points, Stroke::new(2.0, s.color)));
            if number == 0 {
                painter.circle(last, 5.0, s.color, Stroke::new(2.0, pal.surface));
            }
        }
    }
    let Some(pointer) = response.hover_pos().filter(|p| p.x >= plot.rect.left()) else { return };
    let index = (((pointer.x - plot.rect.left()) / slot) as usize).min(labels.len().saturating_sub(1));
    let x = plot.rect.left() + slot * (index as f32 + 0.5);
    painter.vline(x, plot.rect.y_range(), Stroke::new(1.0, theme::alpha(pal.muted, 130)));
    let mut rows = Vec::new();
    for s in series {
        if let Some(value) = s.values.get(index) {
            painter.circle(point(index, *value), 5.0, s.color, Stroke::new(2.0, pal.surface));
            rows.push((Some(s.color), s.name.clone(), unit.text(*value)));
        }
    }
    if let (Some(label), false) = (labels.get(index), rows.is_empty()) {
        tooltip(ui, pal, response.id, label, &rows);
    }
}

/// Ring with the total in the middle and a legend that carries every figure.
pub fn donut(ui: &mut egui::Ui, pal: &theme::Palette, parts: &[(String, Color32, f64)], unit: Unit, caption: &str, size: f32) {
    let total: f64 = parts.iter().map(|p| p.2.max(0.0)).sum();
    if total <= 0.0 {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), size), Sense::hover());
        return empty(ui, pal, rect);
    }
    let share_text = |value: f64| format!("{}%", format::number(value / total * 100.0, if value / total < 0.1 { 1 } else { 0 }));
    ui.vertical_centered(|ui| {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        let thickness = (size * 0.13).max(12.0);
        let radius = size / 2.0 - thickness / 2.0 - 3.0;
        let from_center = response.hover_pos().map(|p| p - rect.center()).filter(|v| (v.length() - radius).abs() < thickness);
        let mut start = 0.0f64;
        let mut focus = None;
        let several = parts.iter().filter(|p| p.2 > 0.0).count() > 1;
        for (index, (_, color, value)) in parts.iter().enumerate().filter(|(_, p)| p.2 > 0.0) {
            let sweep = value / total * std::f64::consts::TAU;
            let hovered = from_center.is_some_and(|v| {
                let angle = (v.x.atan2(-v.y) as f64).rem_euclid(std::f64::consts::TAU);
                angle >= start && angle < start + sweep
            });
            if hovered {
                focus = Some(index);
            }
            let gap = if several { (1.5 / radius as f64).min(sweep * 0.2) } else { 0.0 };
            let steps = ((sweep * 40.0) as usize).max(3);
            let points: Vec<Pos2> = (0..=steps)
                .map(|i| {
                    let angle = (start + gap + (sweep - 2.0 * gap) * i as f64 / steps as f64) as f32;
                    rect.center() + radius * Vec2::new(angle.sin(), -angle.cos())
                })
                .collect();
            ui.painter().add(egui::Shape::line(points, Stroke::new(if hovered { thickness + 4.0 } else { thickness }, *color)));
            start += sweep;
        }
        let (value, below) = match focus {
            Some(index) => (unit.text(parts[index].2), parts[index].0.as_str()),
            None => (unit.text(total), caption),
        };
        ui.painter().text(rect.center() - Vec2::new(0.0, 7.0), Align2::CENTER_CENTER, value, strong(size * 0.115), pal.text);
        let room = ui.painter().with_clip_rect(Rect::from_center_size(rect.center(), Vec2::new((radius - thickness / 2.0) * 1.8, size)));
        room.text(rect.center() + Vec2::new(0.0, 12.0), Align2::CENTER_CENTER, below, font(11.5), pal.muted);
    });
    ui.add_space(10.0);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (name, color, value) in parts {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());
            ui.painter().circle_filled(pos2(rect.left() + 5.0, rect.center().y), 4.5, *color);
            let cells = crate::pages::widgets::columns(rect.with_min_x(rect.left() + 18.0), &[1.0, 74.0, 42.0]);
            crate::pages::widgets::text_cell(ui, cells[0], false, name, 12.5, false, pal.text);
            crate::pages::widgets::text_cell(ui, cells[1], true, &unit.text(*value), 12.5, true, pal.text);
            crate::pages::widgets::text_cell(ui, cells[2], true, &share_text(*value), 12.0, false, pal.muted);
        }
    });
}

pub struct Rank {
    pub name: String,
    /// Colour of the filament; without it the bar uses the accent colour.
    pub hex: Option<String>,
    pub value: f64,
    pub note: String,
}

/// Longest bar first, with the name above and the figures at the end.
pub fn ranking(ui: &mut egui::Ui, pal: &theme::Palette, rows: &[Rank], unit: Unit, limit: usize) {
    let max = rows.iter().map(|r| r.value).fold(0.0, f64::max);
    if max <= 0.0 {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 90.0), Sense::hover());
        return empty(ui, pal, rect);
    }
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for row in rows.iter().take(limit) {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 42.0), Sense::hover());
            let line = rect.with_max_y(rect.top() + 22.0);
            // A narrow block has no room for the note; the name matters more.
            let note = rect.width() >= 300.0;
            let cells = crate::pages::widgets::columns(line, if note { &[1.0, 96.0, 92.0] } else { &[1.0, 92.0] });
            crate::pages::widgets::text_cell(ui, cells[0], false, &row.name, 12.5, false, pal.text);
            if note {
                crate::pages::widgets::text_cell(ui, cells[1], true, &row.note, 12.0, false, pal.muted);
            }
            crate::pages::widgets::text_cell(ui, cells[cells.len() - 1], true, &unit.text(row.value), 12.5, true, pal.text);
            let track = Rect::from_min_size(pos2(rect.left(), rect.top() + 25.0), Vec2::new(rect.width(), 8.0));
            ui.painter().rect_filled(track, 4.0, pal.surface_alt);
            let bar = track.with_max_x(track.left() + (track.width() * (row.value / max) as f32).max(8.0));
            match &row.hex {
                Some(hex) => {
                    ui.painter().rect_filled(bar, 4.0, theme::swatch_fill(hex));
                    // White and black filament need an outline to be visible.
                    ui.painter().rect_stroke(bar, 4.0, Stroke::new(1.0, theme::alpha(pal.muted, 120)));
                }
                None => {
                    ui.painter().rect_filled(bar, 4.0, pal.accent);
                }
            }
        }
    });
}

/// One amount split into parts, with the figures in the legend below it.
pub fn split_bar(ui: &mut egui::Ui, pal: &theme::Palette, parts: &[(&str, Color32, i64)]) {
    let total: i64 = parts.iter().map(|p| p.2.max(0)).sum();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 12.0), Sense::hover());
    if total <= 0 {
        ui.painter().rect_filled(rect, 6.0, pal.surface_alt);
    }
    let shown: Vec<_> = parts.iter().filter(|p| p.2 > 0).collect();
    let free = rect.width() - 2.0 * shown.len().saturating_sub(1) as f32;
    let mut left = rect.left();
    for (index, part) in shown.iter().enumerate() {
        let width = (free * part.2 as f32 / total as f32).max(3.0);
        let (first, last) = (index == 0, index + 1 == shown.len());
        let (l, r) = (if first { 6.0 } else { 0.0 }, if last { 6.0 } else { 0.0 });
        let right = if last { rect.right() } else { left + width };
        ui.painter().rect_filled(Rect::from_min_max(pos2(left, rect.top()), pos2(right, rect.bottom())), Rounding { nw: l, sw: l, ne: r, se: r }, part.1);
        left += width + 2.0;
    }
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
        for (name, color, value) in parts {
            if *name != parts[0].0 {
                ui.add_space(14.0);
            }
            theme::dot(ui, *color, 4.0);
            ui.label(RichText::new(*name).size(12.5).color(pal.muted));
            ui.label(RichText::new(format::money(*value)).size(12.5).family(theme::bold()).color(pal.text));
        }
    });
}

/// Every day of a year as a square; darker means more filament printed.
pub fn calendar(ui: &mut egui::Ui, pal: &theme::Palette, year: i32, days: &std::collections::BTreeMap<String, (i64, i64)>) {
    use chrono::Datelike;
    let lang = format::context().lang;
    let Some(first) = chrono::NaiveDate::from_ymd_opt(year, 1, 1) else { return };
    let offset = first.weekday().num_days_from_monday() as i64;
    let pitch = ((ui.available_width() - 4.0) / 54.0).clamp(8.0, 19.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0 + pitch * 7.0), Sense::hover());
    let max = days.values().map(|d| d.0).max().unwrap_or(0).max(1) as f32;
    let shade = |count: i64| {
        if count == 0 { pal.surface_alt } else { theme::mix(pal.accent, pal.surface, 0.35 + 0.65 * (count as f32 / max)) }
    };
    let painter = ui.painter();
    let mut hovered = None;
    for date in first.iter_days().take_while(|d| d.year() == year) {
        let slot = date.ordinal0() as i64 + offset;
        let cell = Rect::from_min_size(rect.min + Vec2::new((slot / 7) as f32 * pitch, 20.0 + (slot % 7) as f32 * pitch), Vec2::splat(pitch - 2.5));
        if date.day() == 1 {
            let label = format::month_label_for(&date.format("%Y-%m").to_string(), lang);
            painter.text(pos2(cell.left(), rect.top()), Align2::LEFT_TOP, label.split(' ').next().unwrap_or(""), font(11.0), pal.muted);
        }
        let key = date.format("%Y-%m-%d").to_string();
        let day = days.get(&key).copied().unwrap_or_default();
        painter.rect_filled(cell, 2.5, shade(day.0));
        if response.hover_pos().is_some_and(|p| cell.expand(1.25).contains(p)) {
            painter.rect_stroke(cell, 2.5, Stroke::new(1.5, pal.text));
            hovered = Some((key, day));
        }
    }
    if let Some((key, (count, cents))) = hovered {
        let rows = [
            (None, lang.pick("Prints", "Prints").to_string(), count.to_string()),
            (None, lang.pick("Kosten", "Costs").to_string(), format::money(cents)),
        ];
        tooltip(ui, pal, response.id, &format::date_long(&key, lang), &rows);
    }
}

impl<'a> Figure<'a> {
    pub fn plain(label: &'a str, value: String, note: String) -> Self {
        Self { label, value, note, trend: Vec::new() }
    }
}

pub struct Figure<'a> {
    pub label: &'a str,
    pub value: String,
    /// Text below the value, such as the change against last year.
    pub note: String,
    pub trend: Vec<f64>,
}

/// Change against an earlier period as readable text.
pub fn change(now: f64, before: f64, against: &str) -> String {
    if before <= 0.0 {
        return String::new();
    }
    let percent = (now - before) / before * 100.0;
    let sign = if percent.round() > 0.0 { "+" } else { "" };
    format!("{sign}{}% {against}", format::number(percent, 0))
}

/// Key figures with their course over time.
pub fn figures(ui: &mut egui::Ui, pal: &theme::Palette, items: &[Figure<'_>]) {
    let gap = 12.0;
    let full = ui.available_width();
    let fit = (((full + gap) / (190.0 + gap)).floor() as usize).max(1);
    // Rows of equal length look calmer than one that leaves a single figure over.
    let cols = if items.len() <= fit { items.len() } else { (2..=fit).rev().find(|c| items.len() % c == 0).unwrap_or(fit) };
    let width = (full - gap * (cols - 1) as f32) / cols as f32;
    let height = if items.iter().all(|i| i.note.is_empty()) { 72.0 } else { 92.0 };
    for row in items.chunks(cols) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(full, height), Sense::hover());
        for (index, item) in row.iter().enumerate() {
            let tile = Rect::from_min_size(pos2(rect.left() + index as f32 * (width + gap), rect.top()), Vec2::new(width, rect.height()));
            ui.painter().rect(tile, 10.0, pal.surface, Stroke::new(1.0, pal.border));
            let inner = tile.shrink2(Vec2::new(16.0, 13.0));
            let painter = ui.painter().with_clip_rect(tile);
            painter.text(inner.left_top(), Align2::LEFT_TOP, item.label, font(12.0), pal.muted);
            let value = painter.text(inner.left_top() + Vec2::new(0.0, 19.0), Align2::LEFT_TOP, &item.value, strong(21.0), pal.text);
            painter.text(inner.left_bottom(), Align2::LEFT_BOTTOM, &item.note, font(11.5), pal.muted);
            let space = Rect::from_min_max(pos2((inner.right() - 74.0).max(value.right() + 14.0), inner.top() + 22.0), pos2(inner.right(), inner.top() + 46.0));
            if space.width() > 34.0 {
                sparkline(&painter, pal, space, &item.trend);
            }
        }
        ui.add_space(4.0);
    }
}

fn sparkline(painter: &egui::Painter, pal: &theme::Palette, rect: Rect, values: &[f64]) {
    let max = values.iter().copied().fold(0.0, f64::max);
    if values.len() < 2 || max <= 0.0 {
        return;
    }
    let points: Vec<Pos2> = values
        .iter()
        .enumerate()
        .map(|(i, v)| pos2(egui::lerp(rect.left()..=rect.right() - 3.0, i as f32 / (values.len() - 1) as f32), rect.bottom() - (v / max) as f32 * rect.height()))
        .collect();
    let last = points[points.len() - 1];
    painter.add(egui::Shape::line(points, Stroke::new(1.8, theme::mix(pal.accent, pal.surface, 0.6))));
    painter.circle_filled(last, 3.0, pal.accent);
}

/// Height that the blocks of one pair share: wanted, and needed so far.
fn pair_height() -> egui::Id {
    egui::Id::new("chart_pair_height")
}

/// A titled block for one chart. Blocks in a pair get the same height.
pub fn panel(ui: &mut egui::Ui, pal: &theme::Palette, title: &str, note: &str, add: impl FnOnce(&mut egui::Ui)) {
    let width = ui.available_width() - 36.0;
    egui::Frame::none().stroke(Stroke::new(1.0, pal.border)).rounding(10.0).inner_margin(egui::Margin::symmetric(18.0, 16.0)).show(ui, |ui| {
        theme::constrain_width(ui, width);
        ui.label(RichText::new(title).size(14.5).family(theme::bold()).color(pal.text));
        if !note.is_empty() {
            ui.add(egui::Label::new(RichText::new(note).size(12.0).color(pal.muted)).wrap());
        }
        ui.add_space(10.0);
        add(ui);
        if let Some((wanted, needed)) = ui.data(|d| d.get_temp::<(f32, f32)>(pair_height())) {
            let own = ui.min_rect().height();
            ui.data_mut(|d| d.insert_temp(pair_height(), (wanted, needed.max(own))));
            ui.add_space((wanted - own).max(0.0));
        }
    });
}

/// Two blocks side by side, or below each other when there is no room.
pub fn pair(ui: &mut egui::Ui, share: f32, left: impl FnOnce(&mut egui::Ui), right: impl FnOnce(&mut egui::Ui)) {
    let full = ui.available_width();
    let gap = 14.0;
    if full < 760.0 {
        left(ui);
        ui.add_space(gap);
        right(ui);
    } else {
        let first = ((full - gap) * share).floor();
        let id = ui.next_auto_id().with("pair");
        let wanted = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0);
        ui.data_mut(|d| d.insert_temp(pair_height(), (wanted, 0.0f32)));
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            column(ui, first, left);
            ui.add_space(gap);
            column(ui, full - gap - first, right);
        });
        let needed = ui.data(|d| d.get_temp::<(f32, f32)>(pair_height())).map_or(0.0, |h| h.1);
        ui.data_mut(|d| {
            d.remove::<(f32, f32)>(pair_height());
            d.insert_temp(id, needed);
        });
        if (needed - wanted).abs() > 0.5 {
            ui.ctx().request_repaint();
        }
    }
    ui.add_space(gap);
}

fn column(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(Vec2::new(width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
        theme::constrain_width(ui, width);
        ui.spacing_mut().item_spacing.x = 8.0;
        add(ui);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axis_steps_are_round_and_cover_the_highest_value() {
        for (max, step) in [(1_536.0, 500.0), (97.0, 25.0), (4.0, 1.0), (22_000.0, 10_000.0)] {
            assert_eq!(nice_step(max, 1.0), step, "for {max}");
        }
        assert_eq!(nice_step(7.0 * 3600.0, 3600.0), 2.0 * 3600.0);
    }

    #[test]
    fn a_change_needs_an_earlier_figure() {
        assert_eq!(change(10.0, 0.0, "x"), "");
        assert!(change(150.0, 100.0, "x").starts_with("+50%"));
        assert!(change(50.0, 100.0, "x").starts_with("-50%"));
    }
}
