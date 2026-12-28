//! PrintBill visual language: a tinted window with one white work sheet, hairline
//! separators and the logo blue for actions. Colour carries meaning: filament
//! colours show the material of a print, status colours show what needs doing.

use egui::{
    epaint::Shadow, Align2, Color32, FontFamily, FontId, Frame, Margin, Response, RichText, Sense,
    Stroke, Ui, Vec2,
};

#[derive(Clone, Debug)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub surface: Color32,
    pub surface_alt: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_dark: Color32,
    pub accent_soft: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub info: Color32,
    pub violet: Color32,
}

/// Brand blue from the PrintBill logo, deepened for readable buttons and text.
pub const DEFAULT_ACCENT: &str = "#1877F2";

/// Colours taken from the PrintBill logo: blue cube, cyan arc, deep blue
/// shadow, indigo and sky blue.
pub const ACCENT_OPTIONS: [(&str, &str); 5] = [
    (DEFAULT_ACCENT, "Blue"),
    ("#0E9FB5", "Cyan"),
    ("#1D4ED8", "Deep blue"),
    ("#5457D6", "Indigo"),
    ("#0B84C9", "Sky blue"),
];

pub fn parse_hex(value: &str) -> Color32 {
    let text = value.trim().trim_start_matches('#');
    if text.len() >= 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&text[0..2], 16),
            u8::from_str_radix(&text[2..4], 16),
            u8::from_str_radix(&text[4..6], 16),
        ) {
            return Color32::from_rgb(r, g, b);
        }
    }
    Color32::from_rgb(24, 119, 242)
}

pub fn mix(color: Color32, background: Color32, share: f32) -> Color32 {
    let share = share.clamp(0.0, 1.0);
    Color32::from_rgb(
        (color.r() as f32 * share + background.r() as f32 * (1.0 - share)) as u8,
        (color.g() as f32 * share + background.g() as f32 * (1.0 - share)) as u8,
        (color.b() as f32 * share + background.b() as f32 * (1.0 - share)) as u8,
    )
}

pub fn darken(color: Color32, factor: f32) -> Color32 {
    Color32::from_rgb(
        (color.r() as f32 * factor) as u8,
        (color.g() as f32 * factor) as u8,
        (color.b() as f32 * factor) as u8,
    )
}

/// Text colour with enough contrast on a filled accent surface.
pub fn on_accent(color: Color32) -> Color32 {
    let luminance = 0.2126 * color.r() as f32 + 0.7152 * color.g() as f32 + 0.0722 * color.b() as f32;
    if luminance > 178.0 {
        Color32::from_rgb(10, 22, 36)
    } else {
        Color32::WHITE
    }
}

pub fn alpha(color: Color32, value: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), value)
}

impl Palette {
    pub fn new(accent_hex: &str, dark: bool) -> Self {
        let accent = parse_hex(accent_hex);
        if dark {
            let surface = Color32::from_rgb(27, 31, 39);
            return Self {
                dark,
                bg: Color32::from_rgb(17, 20, 26),
                surface,
                surface_alt: Color32::from_rgb(36, 41, 51),
                border: Color32::from_rgb(52, 59, 72),
                text: Color32::from_rgb(236, 239, 244),
                muted: Color32::from_rgb(155, 164, 178),
                accent,
                accent_dark: mix(accent, Color32::WHITE, 0.55),
                accent_soft: mix(accent, surface, 0.22),
                success: Color32::from_rgb(84, 206, 145),
                warning: Color32::from_rgb(245, 180, 75),
                danger: Color32::from_rgb(247, 118, 118),
                info: Color32::from_rgb(104, 170, 255),
                violet: Color32::from_rgb(176, 156, 255),
            };
        }
        Self {
            dark,
            bg: Color32::from_rgb(233, 238, 245),
            surface: Color32::WHITE,
            surface_alt: Color32::from_rgb(244, 246, 250),
            border: Color32::from_rgb(218, 224, 233),
            text: Color32::from_rgb(23, 29, 40),
            muted: Color32::from_rgb(91, 101, 118),
            accent,
            accent_dark: mix(accent, Color32::from_rgb(8, 18, 32), 0.80),
            accent_soft: mix(accent, Color32::WHITE, 0.10),
            success: Color32::from_rgb(18, 122, 72),
            warning: Color32::from_rgb(168, 84, 0),
            danger: Color32::from_rgb(196, 43, 43),
            info: Color32::from_rgb(20, 98, 214),
            violet: Color32::from_rgb(109, 74, 204),
        }
    }

    pub fn status(&self, status: &str) -> Color32 {
        match status {
            "new" => self.info,
            "unpaid" => self.warning,
            "selected" => self.violet,
            "paid" => self.success,
            _ => self.muted,
        }
    }

    pub fn soft(&self, color: Color32) -> Color32 {
        if self.dark {
            mix(color, self.surface, 0.18)
        } else {
            mix(color, self.surface, 0.12)
        }
    }

    pub fn hover(&self) -> Color32 {
        mix(self.text, self.surface, 0.05)
    }
}

pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn apply_style(ctx: &egui::Context, palette: &Palette) {
    let mut style = (*ctx.style()).clone();
    let mut visuals = if palette.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = palette.bg;
    visuals.window_fill = palette.surface;
    visuals.extreme_bg_color = if palette.dark { palette.surface_alt } else { palette.surface };
    visuals.faint_bg_color = palette.surface_alt;
    visuals.override_text_color = Some(palette.text);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text);
    visuals.widgets.inactive.bg_fill = palette.surface;
    visuals.widgets.inactive.weak_bg_fill = palette.surface;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, palette.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, palette.text);
    visuals.widgets.hovered.bg_fill = palette.hover();
    visuals.widgets.hovered.weak_bg_fill = palette.hover();
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, alpha(palette.accent, 140));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, palette.text);
    visuals.widgets.active.bg_fill = palette.accent_soft;
    visuals.widgets.active.weak_bg_fill = palette.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, palette.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, palette.text);
    visuals.widgets.open.bg_fill = palette.surface;
    visuals.widgets.open.weak_bg_fill = palette.surface;
    let input_rounding: egui::Rounding = 6.0.into();
    visuals.widgets.inactive.rounding = input_rounding;
    visuals.widgets.hovered.rounding = input_rounding;
    visuals.widgets.active.rounding = input_rounding;
    visuals.widgets.open.rounding = input_rounding;
    visuals.selection.bg_fill = alpha(palette.accent, 64);
    visuals.selection.stroke = Stroke::new(1.0, palette.accent);
    visuals.window_rounding = 12.0.into();
    visuals.menu_rounding = 8.0.into();
    visuals.window_shadow = Shadow {
        offset: Vec2::new(0.0, 14.0),
        blur: 44.0,
        spread: 0.0,
        color: Color32::from_black_alpha(64),
    };
    visuals.popup_shadow = Shadow {
        offset: Vec2::new(0.0, 6.0),
        blur: 18.0,
        spread: 0.0,
        color: Color32::from_black_alpha(38),
    };
    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(10.0, 8.0);
    style.spacing.button_padding = Vec2::new(14.0, 7.0);
    style.spacing.interact_size = Vec2::new(40.0, 34.0);
    style.spacing.icon_width = 18.0;
    style.spacing.icon_width_inner = 10.0;
    style.spacing.combo_height = 320.0;
    style.spacing.scroll.bar_width = 10.0;
    style.spacing.scroll.floating = true;
    style.text_styles.insert(
        egui::TextStyle::Body,
        egui::FontId::new(13.5, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        egui::FontId::new(13.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Small,
        egui::FontId::new(11.5, FontFamily::Proportional),
    );
    ctx.set_style(style);
}

/// Bordered group on the work sheet, for content that belongs together.
pub fn card(palette: &Palette) -> Frame {
    Frame::none()
        .fill(palette.surface)
        .rounding(10.0)
        .stroke(Stroke::new(1.0, palette.border))
        .inner_margin(Margin::same(CARD_MARGIN))
}

pub fn plain_card(palette: &Palette) -> Frame {
    card(palette).inner_margin(Margin::same(16.0))
}

/// Quiet panel for secondary information.
pub fn inset(palette: &Palette) -> Frame {
    Frame::none()
        .fill(palette.surface_alt)
        .rounding(8.0)
        .inner_margin(Margin::symmetric(14.0, 12.0))
}

pub fn banner(palette: &Palette, color: Color32) -> Frame {
    Frame::none()
        .fill(palette.soft(color))
        .rounding(8.0)
        .inner_margin(Margin::symmetric(14.0, 11.0))
}

pub fn heading(ui: &mut Ui, text: &str, size: f32, color: Color32) -> Response {
    ui.label(RichText::new(text).size(size).family(bold()).color(color))
}

pub fn body(ui: &mut Ui, text: &str, size: f32, color: Color32) -> Response {
    ui.label(RichText::new(text).size(size).color(color))
}

pub fn small_label(ui: &mut Ui, text: &str, palette: &Palette) {
    ui.label(RichText::new(text).size(11.5).color(palette.muted));
}

struct ButtonLook {
    fill: Color32,
    hover: Color32,
    border: Color32,
    text: Color32,
}

/// Every button in the app: one shape, with visible hover, press, keyboard
/// focus and disabled states.
fn button(ui: &mut Ui, palette: &Palette, label: &str, look: ButtonLook, small: bool) -> Response {
    let (height, size, pad) = if small { (30.0, 12.0, 11.0) } else { (36.0, 13.0, 16.0) };
    let galley = ui.painter().layout_no_wrap(label.to_string(), FontId::new(size, bold()), look.text);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new((galley.size().x + pad * 2.0).ceil(), height), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    if ui.is_rect_visible(rect) {
        let fill = if response.is_pointer_button_down_on() {
            mix(palette.text, look.hover, 0.10)
        } else if response.hovered() {
            look.hover
        } else {
            look.fill
        };
        ui.painter().rect(rect, 7.0, fill, Stroke::new(1.0, look.border));
        if response.has_focus() {
            ui.painter().rect_stroke(rect.expand(2.5), 9.0, Stroke::new(2.0, alpha(palette.accent, 150)));
        }
        let position = rect.center() - galley.size() / 2.0;
        ui.painter().galley(position, galley, look.text);
    }
    if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

fn primary_look(palette: &Palette, color: Color32) -> ButtonLook {
    ButtonLook { fill: color, hover: mix(color, palette.text, 0.88), border: Color32::TRANSPARENT, text: on_accent(color) }
}

fn secondary_look(palette: &Palette) -> ButtonLook {
    ButtonLook { fill: palette.surface, hover: palette.hover(), border: palette.border, text: palette.text }
}

fn danger_look(palette: &Palette) -> ButtonLook {
    ButtonLook {
        fill: palette.surface,
        hover: palette.soft(palette.danger),
        border: palette.border,
        text: palette.danger,
    }
}

pub fn primary(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    button(ui, palette, text, primary_look(palette, palette.accent), false)
}

pub fn primary_small(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    button(ui, palette, text, primary_look(palette, palette.accent), true)
}

pub fn secondary(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    button(ui, palette, text, secondary_look(palette), false)
}

pub fn secondary_small(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    button(ui, palette, text, secondary_look(palette), true)
}

/// Text button for the least important action in a group.
pub fn ghost(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    let look = ButtonLook {
        fill: Color32::TRANSPARENT,
        hover: palette.hover(),
        border: Color32::TRANSPARENT,
        text: palette.accent_dark,
    };
    button(ui, palette, text, look, true)
}

pub fn danger(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    button(ui, palette, text, danger_look(palette), false)
}

pub fn danger_small(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    button(ui, palette, text, danger_look(palette), true)
}

pub fn danger_solid(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    button(ui, palette, text, primary_look(palette, palette.danger), false)
}

/// Filter choice. The active one is tinted, so it never looks like an action.
pub fn chip(ui: &mut Ui, palette: &Palette, text: &str, active: bool) -> Response {
    let look = if active {
        ButtonLook {
            fill: palette.accent_soft,
            hover: palette.accent_soft,
            border: alpha(palette.accent, 90),
            text: palette.accent_dark,
        }
    } else {
        ButtonLook { text: palette.muted, ..secondary_look(palette) }
    };
    button(ui, palette, text, look, true)
}

/// Small pill with a coloured dot and label. Used for print, statement and
/// import states.
pub fn status_pill(ui: &mut Ui, palette: &Palette, status: &str, label: &str) {
    let color = palette.status(status);
    status_badge(ui, palette, color, label);
}

/// Fill colour for a filament swatch. Invalid or empty colours fall back to a
/// neutral grey so the swatch is always visible.
pub fn swatch_fill(hex: &str) -> Color32 {
    match crate::format::parse_hex_rgb(hex) {
        Some((r, g, b)) => Color32::from_rgb(r, g, b),
        None => Color32::from_rgb(128, 128, 128),
    }
}

pub fn paint_swatch(
    painter: &egui::Painter,
    palette: &Palette,
    rect: egui::Rect,
    rounding: f32,
    hex: &str,
) {
    let fill = swatch_fill(hex);
    let luminance = 0.2126 * fill.r() as f32 + 0.7152 * fill.g() as f32 + 0.0722 * fill.b() as f32;
    // Light colours need a stronger border so white or pale swatches stay visible
    // on the paper surface. Darker colours get a subtle border for contrast.
    let border = if luminance > 210.0 {
        Color32::from_black_alpha(105)
    } else {
        alpha(palette.text, 80)
    };
    painter.rect(rect, rounding, fill, Stroke::new(1.0, border));
}

/// Small square colour swatch used everywhere a filament colour is shown.
pub fn color_swatch(ui: &mut Ui, palette: &Palette, hex: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
    paint_swatch(ui.painter(), palette, rect, 3.0, hex);
    response
}

/// Larger colour swatch with a custom size and corner rounding.
pub fn color_swatch_sized(
    ui: &mut Ui,
    palette: &Palette,
    size: f32,
    rounding: f32,
    hex: &str,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_swatch(ui.painter(), palette, rect, rounding, hex);
    response
}

pub fn status_badge(ui: &mut Ui, palette: &Palette, color: Color32, label: &str) {
    let galley = ui.painter().layout_no_wrap(label.to_string(), FontId::new(11.5, bold()), color);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(galley.size().x + 18.0, 24.0), Sense::hover());
    ui.painter().rect_filled(rect, 6.0, palette.soft(color));
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
}

/// The filaments of a print as one strip, as wide as their share of the weight.
/// It is the quickest way to recognise a print in a list.
pub fn layer_bar(ui: &mut Ui, palette: &Palette, parts: &[(String, f64)], width: f32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let total: f64 = parts.iter().map(|part| part.1.max(0.0)).sum();
    if total <= 0.0 {
        ui.painter().rect_filled(rect, 2.0, palette.border);
        return;
    }
    let mut left = rect.left();
    for (index, (hex, grams)) in parts.iter().enumerate() {
        let right = if index + 1 == parts.len() { rect.right() } else { left + rect.width() * (*grams / total) as f32 };
        let part = egui::Rect::from_min_max(egui::pos2(left, rect.top()), egui::pos2(right, rect.bottom()));
        ui.painter().rect_filled(part, 2.0, swatch_fill(hex));
        left = right;
    }
    ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.0, alpha(palette.text, 45)));
}

/// A spool seen from the side: the ring of filament shrinks as it is used.
/// `share` is `None` when the remaining weight is not tracked.
pub fn spool(ui: &mut Ui, palette: &Palette, hex: &str, share: Option<f32>, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let painter = ui.painter();
    let (center, outer, hub) = (rect.center(), size / 2.0, size * 0.17);
    let flange = mix(palette.text, palette.surface, if palette.dark { 0.24 } else { 0.13 });
    painter.circle_filled(center, outer, flange);
    let full = outer - size * 0.05;
    let wound = hub + size * 0.04 + (full - hub - size * 0.04) * share.unwrap_or(1.0).clamp(0.0, 1.0).sqrt();
    let fill = swatch_fill(hex);
    if share.map_or(true, |share| share > 0.0) {
        painter.circle(center, wound, fill, Stroke::new(1.0, alpha(palette.text, 60)));
        let light = 0.2126 * fill.r() as f32 + 0.7152 * fill.g() as f32 + 0.0722 * fill.b() as f32;
        let winding = if light > 110.0 { Color32::from_black_alpha(30) } else { Color32::from_white_alpha(34) };
        let mut radius = hub + size * 0.09;
        while radius < wound - 1.0 {
            painter.circle_stroke(center, radius, Stroke::new(1.0, winding));
            radius += size * 0.07;
        }
    }
    painter.circle(center, hub, palette.surface, Stroke::new(size * 0.05, flange));
    response
}

pub fn dot(ui: &mut Ui, color: Color32, radius: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(radius * 2.0 + 2.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), radius, color);
}

pub const CARD_MARGIN: f32 = 20.0;

/// Usable width inside a card frame. The frame grows around its content by the
/// inner margin on both sides, so the content must be this much smaller than
/// the outer width.
pub fn card_content_width(outer_width: f32) -> f32 {
    (outer_width - 2.0 * CARD_MARGIN).max(120.0)
}

/// Fix the width of a container, including its maximum. Without the maximum
/// child rows still measure the parent width and push controls out of view.
pub fn constrain_width(ui: &mut Ui, width: f32) {
    let width = width.max(40.0);
    ui.set_width(width);
    ui.set_max_width(width);
}

pub fn text_field(ui: &mut Ui, label: &str, value: &mut String, palette: &Palette, hint: &str) {
    small_label(ui, label, palette);
    ui.add(
        egui::TextEdit::singleline(value)
            .hint_text(RichText::new(hint).color(palette.muted))
            .desired_width(f32::INFINITY)
            .margin(Vec2::new(11.0, 8.0)),
    );
}

/// One row of labelled text fields with equal top alignment. Weights divide
/// the available width, so the fields always fit the container.
pub fn field_row(ui: &mut Ui, palette: &Palette, fields: &mut [(&str, &mut String, &str, f32)]) {
    if fields.is_empty() {
        return;
    }
    let gap = 12.0;
    let total = ui.available_width().max(120.0);
    let gaps = gap * (fields.len().saturating_sub(1)) as f32;
    let usable = (total - gaps).max(40.0);
    let weight_sum: f32 = fields.iter().map(|field| field.3.max(0.1)).sum();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (label, value, hint, weight) in fields.iter_mut() {
            let width = (usable * (*weight).max(0.1) / weight_sum).max(60.0);
            ui.allocate_ui_with_layout(
                Vec2::new(width, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(width);
                    text_field(ui, label, value, palette, hint);
                },
            );
        }
    });
}

pub fn multiline_field(ui: &mut Ui, label: &str, value: &mut String, palette: &Palette, rows: usize) {
    small_label(ui, label, palette);
    ui.add(
        egui::TextEdit::multiline(value)
            .desired_rows(rows)
            .desired_width(f32::INFINITY)
            .margin(Vec2::new(11.0, 8.0)),
    );
}

/// Rounded search field with a leading icon. Returns true when the text changed.
pub fn search_field(
    ui: &mut Ui,
    palette: &Palette,
    value: &mut String,
    hint: &str,
    width: f32,
) -> bool {
    let mut changed = false;
    egui::Frame::none()
        .fill(if palette.dark { palette.surface_alt } else { palette.surface })
        .rounding(7.0)
        .stroke(Stroke::new(1.0, palette.border))
        .inner_margin(Margin::symmetric(10.0, 2.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                draw_icon(ui.painter(), rect.center(), Icon::Search, palette.muted);
                let edit = ui.add(
                    egui::TextEdit::singleline(value)
                        .hint_text(RichText::new(hint).color(palette.muted))
                        .frame(false)
                        .desired_width((width - 52.0).max(80.0))
                        .margin(Vec2::new(2.0, 4.0)),
                );
                if edit.changed() {
                    changed = true;
                }
            });
        });
    changed
}

pub fn kv(ui: &mut Ui, palette: &Palette, key: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(key).size(12.0).color(palette.muted));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .size(12.5)
                    .family(bold())
                    .color(palette.text),
            );
        });
    });
}

pub fn divider(ui: &mut Ui, palette: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, palette.border);
}

/// Consistent line icons drawn with shapes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Dashboard,
    Prints,
    Import,
    Projects,
    Filament,
    Invoices,
    Settings,
    Search,
    Plus,
    ArrowRight,
    ChevronRight,
    Folder,
    Edit,
    Trash,
    Check,
    Close,
    Alert,
    Download,
    Printer,
    Update,
    Clock,
    Weight,
    Chart,
    Business,
}

pub fn draw_icon(painter: &egui::Painter, center: egui::Pos2, icon: Icon, color: Color32) {
    let stroke = Stroke::new(1.6, color);
    let thin = Stroke::new(1.4, color);
    let r = 8.0;
    let s = 5.0;
    match icon {
        Icon::Dashboard => {
            for (dx, dy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let c = center + Vec2::new(dx * (s / 2.0 + 1.5), dy * (s / 2.0 + 1.5));
                painter.rect_stroke(
                    egui::Rect::from_center_size(c, Vec2::splat(s)),
                    1.5,
                    stroke,
                );
            }
        }
        Icon::Prints => {
            for offset in [-4.5f32, 0.0, 4.5] {
                painter.line_segment(
                    [
                        center + Vec2::new(-r + 1.0, offset),
                        center + Vec2::new(r - 1.0, offset),
                    ],
                    stroke,
                );
            }
        }
        Icon::Import => {
            painter.line_segment([center + Vec2::new(0.0, -r), center + Vec2::new(0.0, 2.0)], stroke);
            painter.line_segment(
                [center + Vec2::new(-3.5, -1.5), center + Vec2::new(0.0, 2.5)],
                stroke,
            );
            painter.line_segment(
                [center + Vec2::new(3.5, -1.5), center + Vec2::new(0.0, 2.5)],
                stroke,
            );
            painter.line_segment(
                [center + Vec2::new(-r + 1.0, 5.0), center + Vec2::new(r - 1.0, 5.0)],
                stroke,
            );
            painter.line_segment(
                [center + Vec2::new(-r + 1.0, 5.0), center + Vec2::new(-r + 1.0, r - 3.0)],
                stroke,
            );
            painter.line_segment(
                [center + Vec2::new(r - 1.0, 5.0), center + Vec2::new(r - 1.0, r - 3.0)],
                stroke,
            );
        }
        Icon::Projects => {
            let top = center + Vec2::new(-r + 1.0, -5.5);
            let bottom = center + Vec2::new(r - 1.0, 5.5);
            painter.rect_stroke(
                egui::Rect::from_min_max(top, bottom),
                2.0,
                stroke,
            );
            painter.line_segment(
                [center + Vec2::new(-r + 1.0, -2.0), center + Vec2::new(-2.0, -2.0)],
                stroke,
            );
            painter.line_segment(
                [center + Vec2::new(-2.0, -2.0), center + Vec2::new(-0.5, -5.5)],
                stroke,
            );
        }
        Icon::Filament => {
            painter.circle_stroke(center, r - 1.0, stroke);
            painter.circle_stroke(center, 2.5, stroke);
            painter.line_segment(
                [center + Vec2::new(r - 1.0, 0.0), center + Vec2::new(r + 3.0, -4.0)],
                stroke,
            );
        }
        Icon::Invoices => {
            let rect = egui::Rect::from_min_size(center + Vec2::new(-5.5, -r), Vec2::new(11.0, 2.0 * r));
            painter.rect_stroke(rect, 1.5, stroke);
            for offset in [-3.0f32, 0.5, 4.0] {
                painter.line_segment(
                    [center + Vec2::new(-2.5, offset), center + Vec2::new(2.5, offset)],
                    thin,
                );
            }
        }
        Icon::Settings => {
            for offset in [-4.5f32, 0.0, 4.5] {
                painter.line_segment(
                    [center + Vec2::new(-r + 1.0, offset), center + Vec2::new(r - 1.0, offset)],
                    thin,
                );
                let knob_x = match offset {
                    -4.5 => -2.0,
                    0.0 => 2.5,
                    _ => -0.5,
                };
                painter.circle_filled(center + Vec2::new(knob_x, offset), 1.8, color);
            }
        }
        Icon::Search => {
            painter.circle_stroke(center + Vec2::new(-1.5, -1.5), 5.0, stroke);
            painter.line_segment(
                [
                    center + Vec2::new(2.3, 2.3),
                    center + Vec2::new(6.0, 6.0),
                ],
                stroke,
            );
        }
        Icon::Plus => {
            painter.line_segment(
                [center + Vec2::new(-5.0, 0.0), center + Vec2::new(5.0, 0.0)],
                stroke,
            );
            painter.line_segment(
                [center + Vec2::new(0.0, -5.0), center + Vec2::new(0.0, 5.0)],
                stroke,
            );
        }
        Icon::ArrowRight => {
            painter.line_segment(
                [center + Vec2::new(-6.0, 0.0), center + Vec2::new(6.0, 0.0)],
                stroke,
            );
            painter.line_segment(
                [center + Vec2::new(1.5, -4.0), center + Vec2::new(6.0, 0.0)],
                stroke,
            );
            painter.line_segment(
                [center + Vec2::new(1.5, 4.0), center + Vec2::new(6.0, 0.0)],
                stroke,
            );
        }
        Icon::ChevronRight => {
            painter.line_segment(
                [center + Vec2::new(-2.5, -4.5), center + Vec2::new(2.5, 0.0)],
                stroke,
            );
            painter.line_segment(
                [center + Vec2::new(2.5, 0.0), center + Vec2::new(-2.5, 4.5)],
                stroke,
            );
        }
        Icon::Folder => {
            let rect = egui::Rect::from_min_max(
                center + Vec2::new(-r, -5.0),
                center + Vec2::new(r, 6.0),
            );
            painter.rect_stroke(rect, 2.0, stroke);
            painter.line_segment(
                [center + Vec2::new(-r, -2.0), center + Vec2::new(-1.0, -2.0)],
                stroke,
            );
        }
        Icon::Edit => {
            painter.line_segment(
                [center + Vec2::new(-5.5, 5.5), center + Vec2::new(4.5, -4.5)],
                stroke,
            );
            painter.line_segment(
                [center + Vec2::new(1.5, -6.0), center + Vec2::new(5.5, -2.0)],
                stroke,
            );
            painter.line_segment(
                [center + Vec2::new(-5.5, 5.5), center + Vec2::new(-3.0, 5.5)],
                thin,
            );
        }
        Icon::Trash => {
            painter.line_segment(
                [center + Vec2::new(-6.0, -4.5), center + Vec2::new(6.0, -4.5)],
                stroke,
            );
            painter.line_segment(
                [center + Vec2::new(-2.5, -4.5), center + Vec2::new(-2.0, -6.5)],
                thin,
            );
            painter.line_segment(
                [center + Vec2::new(2.5, -4.5), center + Vec2::new(2.0, -6.5)],
                thin,
            );
            let rect = egui::Rect::from_min_max(
                center + Vec2::new(-4.5, -4.5),
                center + Vec2::new(4.5, 6.5),
            );
            painter.rect_stroke(rect, 1.5, thin);
        }
        Icon::Check => {
            painter.line_segment(
                [center + Vec2::new(-5.5, 0.0), center + Vec2::new(-1.5, 4.0)],
                Stroke::new(1.9, color),
            );
            painter.line_segment(
                [center + Vec2::new(-1.5, 4.0), center + Vec2::new(5.5, -4.5)],
                Stroke::new(1.9, color),
            );
        }
        Icon::Close => {
            painter.line_segment(
                [center + Vec2::new(-4.5, -4.5), center + Vec2::new(4.5, 4.5)],
                stroke,
            );
            painter.line_segment(
                [center + Vec2::new(4.5, -4.5), center + Vec2::new(-4.5, 4.5)],
                stroke,
            );
        }
        Icon::Alert => {
            let top = center + Vec2::new(0.0, -7.0);
            let left = center + Vec2::new(-7.0, 6.0);
            let right = center + Vec2::new(7.0, 6.0);
            painter.line_segment([top, left], stroke);
            painter.line_segment([left, right], stroke);
            painter.line_segment([right, top], stroke);
            painter.line_segment(
                [center + Vec2::new(0.0, -2.5), center + Vec2::new(0.0, 1.5)],
                stroke,
            );
            painter.circle_filled(center + Vec2::new(0.0, 4.0), 1.0, color);
        }
        Icon::Download => {
            painter.line_segment([center + Vec2::new(0.0, -7.0), center + Vec2::new(0.0, 2.5)], stroke);
            painter.line_segment(
                [center + Vec2::new(-4.0, -1.5), center + Vec2::new(0.0, 2.5)],
                stroke,
            );
            painter.line_segment(
                [center + Vec2::new(4.0, -1.5), center + Vec2::new(0.0, 2.5)],
                stroke,
            );
            painter.line_segment(
                [center + Vec2::new(-6.5, 6.5), center + Vec2::new(6.5, 6.5)],
                stroke,
            );
        }
        Icon::Printer => {
            let body = egui::Rect::from_min_max(
                center + Vec2::new(-7.0, -2.0),
                center + Vec2::new(7.0, 5.5),
            );
            painter.rect_stroke(body, 1.5, stroke);
            painter.line_segment(
                [center + Vec2::new(-4.0, -2.0), center + Vec2::new(-4.0, -6.5)],
                thin,
            );
            painter.line_segment(
                [center + Vec2::new(4.0, -2.0), center + Vec2::new(4.0, -6.5)],
                thin,
            );
            painter.line_segment(
                [center + Vec2::new(-4.0, -6.5), center + Vec2::new(4.0, -6.5)],
                thin,
            );
            painter.line_segment(
                [center + Vec2::new(-3.5, 5.5), center + Vec2::new(-3.5, 8.0)],
                thin,
            );
            painter.line_segment(
                [center + Vec2::new(3.5, 5.5), center + Vec2::new(3.5, 8.0)],
                thin,
            );
        }
        Icon::Update => {
            painter.circle_stroke(center, r - 1.5, stroke);
            painter.circle_stroke(center, 2.0, stroke);
            painter.line_segment(
                [center + Vec2::new(-r + 1.5, -2.5), center + Vec2::new(-r - 1.5, -0.5)],
                stroke,
            );
            painter.line_segment(
                [center + Vec2::new(-r + 1.5, -2.5), center + Vec2::new(-r + 3.0, -5.5)],
                stroke,
            );
        }
        Icon::Clock => {
            painter.circle_stroke(center, r - 1.0, stroke);
            painter.line_segment(
                [center + Vec2::new(0.0, -4.0), center + Vec2::new(0.0, 0.5)],
                stroke,
            );
            painter.line_segment(
                [center + Vec2::new(0.0, 0.5), center + Vec2::new(3.0, 2.0)],
                stroke,
            );
        }
        Icon::Weight => {
            let top = center + Vec2::new(-4.0, -5.5);
            let left = center + Vec2::new(-7.0, 6.0);
            let right = center + Vec2::new(7.0, 6.0);
            painter.line_segment([top, left], stroke);
            painter.line_segment([left, right], stroke);
            painter.line_segment([right, top], stroke);
            painter.circle_stroke(top, 1.8, thin);
        }
        Icon::Chart => {
            let base = center + Vec2::new(0.0, 6.0);
            painter.line_segment([center + Vec2::new(-7.0, 6.0), center + Vec2::new(7.0, 6.0)], stroke);
            for (dx, top) in [(-4.5f32, 1.5f32), (0.0, -5.0), (4.5, -1.5)] {
                painter.line_segment(
                    [center + Vec2::new(dx, 6.0), center + Vec2::new(dx, top)],
                    stroke,
                );
            }
            let _ = base;
        }
        Icon::Business => {
            let rect = egui::Rect::from_min_max(center + Vec2::new(-7.0, -2.0), center + Vec2::new(7.0, 7.0));
            painter.rect_stroke(rect, 1.5, stroke);
            painter.line_segment([center + Vec2::new(-4.0, -2.0), center + Vec2::new(-4.0, -6.5)], thin);
            painter.line_segment([center + Vec2::new(-4.0, -6.5), center + Vec2::new(5.0, -6.5)], thin);
            painter.line_segment([center + Vec2::new(5.0, -6.5), center + Vec2::new(5.0, -3.5)], thin);
            painter.line_segment([center + Vec2::new(-3.0, 1.5), center + Vec2::new(3.0, 1.5)], thin);
            painter.line_segment([center + Vec2::new(0.0, 1.5), center + Vec2::new(0.0, 4.0)], thin);
        }
    }
}

pub fn nav_item(
    ui: &mut Ui,
    palette: &Palette,
    icon: Icon,
    label: &str,
    active: bool,
    badge: Option<i64>,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, active, label));
    if active {
        ui.painter().rect_filled(rect, 8.0, palette.surface);
    } else if response.hovered() {
        ui.painter().rect_filled(rect, 8.0, alpha(palette.surface, if palette.dark { 150 } else { 120 }));
    }
    if response.has_focus() {
        ui.painter().rect_stroke(rect, 8.0, Stroke::new(2.0, alpha(palette.accent, 150)));
    }
    let text_color = if active || response.hovered() { palette.text } else { mix(palette.text, palette.bg, 0.78) };
    draw_icon(
        ui.painter(),
        egui::pos2(rect.left() + 21.0, rect.center().y),
        icon,
        if active { palette.accent } else { mix(palette.text, palette.bg, 0.62) },
    );
    let count = badge.filter(|value| *value > 0).map(|value| {
        ui.painter().text(
            egui::pos2(rect.right() - 12.0, rect.center().y),
            Align2::RIGHT_CENTER,
            value,
            FontId::new(12.0, bold()),
            if active { palette.accent } else { palette.muted },
        )
    });
    let font = FontId::new(13.2, if active { bold() } else { FontFamily::Proportional });
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_string(), font, text_color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(
        count.map_or(rect.right() - 10.0, |count| count.left() - 8.0) - rect.left() - 41.0,
    );
    let galley = ui.fonts(|fonts| fonts.layout_job(job));
    ui.painter().galley(
        egui::pos2(rect.left() + 41.0, rect.center().y - galley.size().y / 2.0),
        galley,
        text_color,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn modal_frame(palette: &Palette) -> Frame {
    Frame::popup(&egui::Style::default())
        .fill(palette.surface)
        .rounding(12.0)
        .stroke(Stroke::new(1.0, palette.border))
        .inner_margin(Margin::same(24.0))
        .shadow(Shadow {
            offset: Vec2::new(0.0, 18.0),
            blur: 52.0,
            spread: 0.0,
            color: Color32::from_black_alpha(86),
        })
}

pub fn dim_background(ctx: &egui::Context) {
    egui::Area::new(egui::Id::new("printbill_dim"))
        .order(egui::Order::Middle)
        .fixed_pos(egui::Pos2::ZERO)
        .show(ctx, |ui| {
            let screen = ctx.screen_rect();
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(6, 14, 24, 128));
        });
}
