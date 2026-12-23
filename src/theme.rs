//! PrintBill visual language: an ink navigation rail, warm paper surfaces,
//! hairline borders, brand blue accents and a clear type hierarchy.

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
    /// Deep ink used by the navigation rail and feature panels.
    pub ink: Color32,
    pub sidebar: Color32,
    pub sidebar_text: Color32,
    pub sidebar_muted: Color32,
    pub brand_cyan: Color32,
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

fn mix(color: Color32, background: Color32, share: f32) -> Color32 {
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
            let surface = Color32::from_rgb(15, 26, 39);
            return Self {
                dark,
                bg: Color32::from_rgb(9, 16, 25),
                surface,
                surface_alt: Color32::from_rgb(20, 34, 50),
                border: Color32::from_rgb(36, 55, 76),
                text: Color32::from_rgb(238, 243, 248),
                muted: Color32::from_rgb(144, 163, 183),
                accent,
                accent_dark: mix(accent, Color32::WHITE, 0.42),
                accent_soft: mix(accent, surface, 0.19),
                success: Color32::from_rgb(74, 222, 160),
                warning: Color32::from_rgb(251, 191, 36),
                danger: Color32::from_rgb(248, 113, 113),
                info: Color32::from_rgb(96, 165, 250),
                violet: Color32::from_rgb(155, 150, 255),
                ink: Color32::from_rgb(7, 13, 21),
                sidebar: Color32::from_rgb(7, 13, 21),
                sidebar_text: Color32::from_rgb(238, 243, 248),
                sidebar_muted: Color32::from_rgb(132, 152, 172),
                brand_cyan: Color32::from_rgb(34, 211, 238),
            };
        }
        Self {
            dark,
            bg: Color32::from_rgb(243, 241, 235),
            surface: Color32::from_rgb(255, 254, 251),
            surface_alt: Color32::from_rgb(247, 245, 239),
            border: Color32::from_rgb(220, 216, 206),
            text: Color32::from_rgb(15, 28, 42),
            muted: Color32::from_rgb(99, 113, 128),
            accent,
            accent_dark: mix(accent, Color32::from_rgb(8, 18, 32), 0.78),
            accent_soft: mix(accent, Color32::from_rgb(255, 254, 251), 0.10),
            success: Color32::from_rgb(21, 128, 77),
            warning: Color32::from_rgb(180, 83, 9),
            danger: Color32::from_rgb(190, 48, 48),
            info: Color32::from_rgb(29, 99, 216),
            violet: Color32::from_rgb(84, 87, 214),
            ink: Color32::from_rgb(13, 27, 42),
            sidebar: Color32::from_rgb(11, 25, 39),
            sidebar_text: Color32::from_rgb(240, 245, 249),
            sidebar_muted: Color32::from_rgb(139, 159, 177),
            brand_cyan: Color32::from_rgb(20, 184, 196),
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

    /// Ink-coloured text. In the light theme this is the original deep ink.
    /// In the dark theme it uses the readable primary text colour instead of
    /// the dark ink that is meant for filled panels.
    pub fn ink_text(&self) -> Color32 {
        if self.dark {
            self.text
        } else {
            self.ink
        }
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
    visuals.extreme_bg_color = palette.surface_alt;
    visuals.faint_bg_color = palette.surface_alt;
    visuals.override_text_color = Some(palette.text);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text);
    visuals.widgets.inactive.bg_fill = palette.surface_alt;
    visuals.widgets.inactive.weak_bg_fill = palette.surface_alt;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, palette.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, palette.text);
    visuals.widgets.hovered.bg_fill = palette.accent_soft;
    visuals.widgets.hovered.weak_bg_fill = palette.accent_soft;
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
    visuals.window_rounding = 14.0.into();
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
    style.spacing.interact_size = Vec2::new(40.0, 32.0);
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

/// Main content panel. Used sparingly for grouped information.
pub fn card(palette: &Palette) -> Frame {
    Frame::none()
        .fill(palette.surface)
        .rounding(12.0)
        .stroke(Stroke::new(1.0, palette.border))
        .inner_margin(Margin::same(20.0))
        .shadow(Shadow {
            offset: Vec2::new(0.0, 1.0),
            blur: 2.0,
            spread: 0.0,
            color: Color32::from_rgba_unmultiplied(15, 28, 42, 12),
        })
}

pub fn plain_card(palette: &Palette) -> Frame {
    Frame::none()
        .fill(palette.surface)
        .rounding(10.0)
        .stroke(Stroke::new(1.0, palette.border))
        .inner_margin(Margin::same(16.0))
}

pub fn inset(palette: &Palette) -> Frame {
    Frame::none()
        .fill(palette.surface_alt)
        .rounding(8.0)
        .stroke(Stroke::new(1.0, alpha(palette.border, 170)))
        .inner_margin(Margin::symmetric(12.0, 10.0))
}

pub fn banner(palette: &Palette, color: Color32) -> Frame {
    Frame::none()
        .fill(palette.soft(color))
        .rounding(8.0)
        .stroke(Stroke::new(1.0, alpha(color, 48)))
        .inner_margin(Margin::symmetric(12.0, 10.0))
}

pub fn heading(ui: &mut Ui, text: &str, size: f32, color: Color32) -> Response {
    ui.label(RichText::new(text).size(size).family(bold()).color(color))
}

pub fn body(ui: &mut Ui, text: &str, size: f32, color: Color32) -> Response {
    ui.label(RichText::new(text).size(size).color(color))
}

pub fn small_label(ui: &mut Ui, text: &str, palette: &Palette) {
    ui.label(
        RichText::new(text.to_uppercase())
            .size(10.0)
            .family(bold())
            .color(palette.muted),
    );
}

pub fn primary(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    let color = on_accent(palette.accent);
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .size(13.0)
                .family(bold())
                .color(color),
        )
        .fill(palette.accent)
        .rounding(7.0)
        .stroke(Stroke::NONE)
        .min_size(Vec2::new(0.0, 36.0)),
    )
}

pub fn primary_small(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    let color = on_accent(palette.accent);
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .size(12.0)
                .family(bold())
                .color(color),
        )
        .fill(palette.accent)
        .rounding(6.0)
        .stroke(Stroke::NONE)
        .min_size(Vec2::new(0.0, 30.0)),
    )
}

pub fn secondary(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .size(13.0)
                .family(bold())
                .color(palette.text),
        )
        .fill(palette.surface)
        .rounding(7.0)
        .stroke(Stroke::new(1.0, palette.border))
        .min_size(Vec2::new(0.0, 36.0)),
    )
}

pub fn secondary_small(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .size(12.0)
                .family(bold())
                .color(palette.text),
        )
        .fill(palette.surface)
        .rounding(6.0)
        .stroke(Stroke::new(1.0, palette.border))
        .min_size(Vec2::new(0.0, 30.0)),
    )
}

pub fn ghost(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .size(12.5)
                .family(bold())
                .color(palette.muted),
        )
        .fill(Color32::TRANSPARENT)
        .rounding(6.0)
        .stroke(Stroke::NONE)
        .min_size(Vec2::new(0.0, 30.0)),
    )
}

pub fn danger(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .size(12.5)
                .family(bold())
                .color(palette.danger),
        )
        .fill(palette.soft(palette.danger))
        .rounding(7.0)
        .stroke(Stroke::new(1.0, alpha(palette.danger, 60)))
        .min_size(Vec2::new(0.0, 34.0)),
    )
}

pub fn danger_small(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .size(12.0)
                .family(bold())
                .color(palette.danger),
        )
        .fill(palette.soft(palette.danger))
        .rounding(6.0)
        .stroke(Stroke::new(1.0, alpha(palette.danger, 60)))
        .min_size(Vec2::new(0.0, 30.0)),
    )
}

pub fn danger_solid(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .size(13.0)
                .family(bold())
                .color(Color32::WHITE),
        )
        .fill(palette.danger)
        .rounding(7.0)
        .stroke(Stroke::NONE)
        .min_size(Vec2::new(0.0, 36.0)),
    )
}

pub fn chip(ui: &mut Ui, palette: &Palette, text: &str, active: bool) -> Response {
    let (fill, stroke, color) = if active {
        (
            palette.accent,
            Stroke::new(1.0, palette.accent),
            on_accent(palette.accent),
        )
    } else {
        (
            palette.surface,
            Stroke::new(1.0, palette.border),
            palette.muted,
        )
    };
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .size(12.0)
                .family(if active { bold() } else { FontFamily::Proportional })
                .color(color),
        )
        .fill(fill)
        .rounding(7.0)
        .stroke(stroke)
        .min_size(Vec2::new(0.0, 30.0)),
    )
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
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::new(10.5, bold()), color);
    let width = galley.size().x + 26.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
    ui.painter().rect_filled(rect, 6.0, palette.soft(color));
    ui.painter()
        .circle_filled(egui::pos2(rect.left() + 10.0, rect.center().y), 2.5, color);
    ui.painter().galley(
        egui::pos2(
            rect.left() + 17.0,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        color,
    );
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
            .hint_text(hint)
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
        .fill(palette.surface_alt)
        .rounding(8.0)
        .stroke(Stroke::new(1.0, palette.border))
        .inner_margin(Margin::symmetric(10.0, 4.0))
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

pub fn progress_bar(ui: &mut Ui, palette: &Palette, share: f32, color: Color32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    ui.painter().rect_filled(rect, 999.0, palette.surface_alt);
    let filled = egui::Rect::from_min_size(
        rect.min,
        Vec2::new((rect.width() * share.clamp(0.0, 1.0)).max(4.0), rect.height()),
    );
    ui.painter().rect_filled(filled, 999.0, color);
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
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 38.0), Sense::click());
    let hovered = response.hovered();
    if active {
        ui.painter()
            .rect_filled(rect, 8.0, alpha(palette.accent, 54));
        let bar = egui::Rect::from_min_size(
            egui::pos2(rect.left(), rect.top() + 9.0),
            Vec2::new(3.0, rect.height() - 18.0),
        );
        ui.painter().rect_filled(bar, 2.0, palette.brand_cyan);
    } else if hovered {
        ui.painter()
            .rect_filled(rect, 8.0, alpha(Color32::WHITE, 16));
    }
    let icon_color = if active {
        palette.brand_cyan
    } else if hovered {
        palette.sidebar_text
    } else {
        palette.sidebar_muted
    };
    let text_color = if active {
        palette.sidebar_text
    } else if hovered {
        palette.sidebar_text
    } else {
        Color32::from_rgb(207, 219, 230)
    };
    let icon_center = egui::pos2(rect.left() + 24.0, rect.center().y);
    draw_icon(ui.painter(), icon_center, icon, icon_color);
    let font_id = FontId::new(13.2, if active { bold() } else { FontFamily::Proportional });
    let has_badge = badge.filter(|value| *value > 0).is_some();
    let max_text_w = (rect.width() - 44.0 - if has_badge { 42.0 } else { 8.0 }).max(24.0);
    let mut shown = label.to_string();
    let measure = |text: &str| -> f32 {
        ui.fonts(|fonts| {
            fonts
                .layout_no_wrap(text.to_string(), font_id.clone(), text_color)
                .size()
                .x
        })
    };
    if measure(&shown) > max_text_w {
        while shown.chars().count() > 1 && measure(&format!("{shown}\u{2026}")) > max_text_w {
            shown.pop();
        }
        shown = format!("{}\u{2026}", shown.trim_end());
    }
    ui.painter().text(
        egui::pos2(rect.left() + 44.0, rect.center().y),
        Align2::LEFT_CENTER,
        &shown,
        font_id,
        text_color,
    );
    if let Some(value) = badge.filter(|value| *value > 0) {
        let text = if value > 99 { "99+".to_string() } else { value.to_string() };
        let badge_rect = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 40.0, rect.center().y - 10.0),
            Vec2::new(28.0, 20.0),
        );
        let (fill, text_color) = if active {
            (palette.accent, on_accent(palette.accent))
        } else {
            (alpha(Color32::WHITE, 26), palette.sidebar_text)
        };
        ui.painter().rect_filled(badge_rect, 6.0, fill);
        ui.painter().text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::new(10.5, bold()),
            text_color,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn modal_frame(palette: &Palette) -> Frame {
    Frame::popup(&egui::Style::default())
        .fill(palette.surface)
        .rounding(14.0)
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
