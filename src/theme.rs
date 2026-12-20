//! Visual language of the new interface: light surfaces, rounded cards, one
//! accent colour, clear type hierarchy.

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

/// Brand blue from the PrintBill logo. Used when no accent is chosen yet and
/// for databases that still hold the old teal default.
pub const DEFAULT_ACCENT: &str = "#3090F8";

/// Colours taken from the PrintBill logo: blue cube, cyan arc, deep blue
/// shadow, indigo and sky blue.
pub const ACCENT_OPTIONS: [(&str, &str); 5] = [
    (DEFAULT_ACCENT, "Blue"),
    ("#38D0D8", "Cyan"),
    ("#1D63D8", "Deep blue"),
    ("#6366F1", "Indigo"),
    ("#0EA5E9", "Sky blue"),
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
    Color32::from_rgb(48, 144, 248)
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

impl Palette {
    pub fn new(accent_hex: &str, dark: bool) -> Self {
        let accent = parse_hex(accent_hex);
        if dark {
            let surface = Color32::from_rgb(12, 21, 38);
            return Self {
                dark,
                bg: Color32::from_rgb(6, 11, 23),
                surface,
                surface_alt: Color32::from_rgb(9, 17, 32),
                border: Color32::from_rgb(31, 48, 80),
                text: Color32::from_rgb(233, 239, 251),
                muted: Color32::from_rgb(142, 161, 194),
                accent,
                accent_dark: mix(accent, Color32::WHITE, 0.34),
                accent_soft: mix(accent, surface, 0.22),
                success: Color32::from_rgb(52, 211, 153),
                warning: Color32::from_rgb(251, 191, 36),
                danger: Color32::from_rgb(248, 113, 113),
                info: Color32::from_rgb(90, 169, 250),
                violet: Color32::from_rgb(139, 147, 255),
            };
        }
        Self {
            dark,
            bg: Color32::from_rgb(241, 245, 252),
            surface: Color32::WHITE,
            surface_alt: Color32::from_rgb(246, 249, 254),
            border: Color32::from_rgb(215, 225, 243),
            text: Color32::from_rgb(10, 22, 48),
            muted: Color32::from_rgb(94, 113, 150),
            accent,
            accent_dark: darken(accent, 0.78),
            accent_soft: mix(accent, Color32::WHITE, 0.11),
            success: Color32::from_rgb(16, 185, 129),
            warning: Color32::from_rgb(217, 119, 6),
            danger: Color32::from_rgb(220, 38, 38),
            info: Color32::from_rgb(29, 99, 216),
            violet: Color32::from_rgb(99, 102, 241),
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
            mix(color, Color32::WHITE, 0.12)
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
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, palette.accent.gamma_multiply(0.5));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, palette.text);
    visuals.widgets.active.bg_fill = palette.accent_soft;
    visuals.widgets.active.weak_bg_fill = palette.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, palette.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, palette.text);
    visuals.selection.bg_fill = palette.accent.gamma_multiply(0.25);
    visuals.selection.stroke = Stroke::new(1.0, palette.accent);
    visuals.window_rounding = 16.0.into();
    visuals.menu_rounding = 10.0.into();
    visuals.window_shadow = Shadow {
        offset: Vec2::new(0.0, 10.0),
        blur: 30.0,
        spread: 0.0,
        color: Color32::from_black_alpha(28),
    };
    visuals.popup_shadow = Shadow {
        offset: Vec2::new(0.0, 4.0),
        blur: 14.0,
        spread: 0.0,
        color: Color32::from_black_alpha(22),
    };
    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(10.0, 9.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    style.spacing.interact_size = Vec2::new(40.0, 30.0);
    style.spacing.scroll.bar_width = 9.0;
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
        egui::FontId::new(11.0, FontFamily::Proportional),
    );
    ctx.set_style(style);
}

pub fn card(palette: &Palette) -> Frame {
    Frame::none()
        .fill(palette.surface)
        .rounding(14.0)
        .stroke(Stroke::new(1.0, palette.border))
        .inner_margin(Margin::same(18.0))
        .shadow(Shadow {
            offset: Vec2::new(0.0, 2.0),
            blur: 10.0,
            spread: 0.0,
            color: Color32::from_rgba_unmultiplied(15, 30, 46, 10),
        })
}

pub fn plain_card(palette: &Palette) -> Frame {
    Frame::none()
        .fill(palette.surface)
        .rounding(14.0)
        .stroke(Stroke::new(1.0, palette.border))
        .inner_margin(Margin::same(16.0))
}

pub fn banner(palette: &Palette, color: Color32) -> Frame {
    Frame::none()
        .fill(palette.soft(color))
        .rounding(10.0)
        .inner_margin(Margin::symmetric(12.0, 10.0))
}

pub fn heading(ui: &mut Ui, text: &str, size: f32, color: Color32) -> Response {
    ui.label(
        RichText::new(text)
            .size(size)
            .family(bold())
            .color(color),
    )
}

pub fn body(ui: &mut Ui, text: &str, size: f32, color: Color32) -> Response {
    ui.label(RichText::new(text).size(size).color(color))
}

pub fn small_label(ui: &mut Ui, text: &str, palette: &Palette) {
    ui.label(
        RichText::new(text.to_uppercase())
            .size(9.5)
            .family(bold())
            .color(palette.muted),
    );
}

pub fn primary(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .size(13.0)
                .family(bold())
                .color(Color32::WHITE),
        )
        .fill(palette.accent)
        .rounding(9.0)
        .stroke(Stroke::NONE)
        .min_size(Vec2::new(0.0, 32.0)),
    )
}

pub fn primary_small(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .size(12.0)
                .family(bold())
                .color(Color32::WHITE),
        )
        .fill(palette.accent)
        .rounding(8.0)
        .stroke(Stroke::NONE)
        .min_size(Vec2::new(0.0, 27.0)),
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
        .rounding(9.0)
        .stroke(Stroke::new(1.0, palette.border))
        .min_size(Vec2::new(0.0, 32.0)),
    )
}

pub fn secondary_small(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(12.0).color(palette.text))
            .fill(palette.surface)
            .rounding(8.0)
            .stroke(Stroke::new(1.0, palette.border))
            .min_size(Vec2::new(0.0, 27.0)),
    )
}

pub fn ghost(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(12.5).color(palette.muted))
            .fill(Color32::TRANSPARENT)
            .rounding(8.0)
            .stroke(Stroke::NONE),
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
        .rounding(8.0)
        .stroke(Stroke::new(1.0, palette.danger.gamma_multiply(0.3)))
        .min_size(Vec2::new(0.0, 32.0)),
    )
}

pub fn chip(ui: &mut Ui, palette: &Palette, text: &str, active: bool) -> Response {
    let (fill, stroke, color) = if active {
        (palette.accent_soft, Stroke::new(1.0, palette.accent), palette.accent_dark)
    } else {
        (palette.surface, Stroke::new(1.0, palette.border), palette.muted)
    };
    ui.add(
        egui::Button::new(RichText::new(text).size(12.0).color(color))
            .fill(fill)
            .rounding(999.0)
            .stroke(stroke)
            .min_size(Vec2::new(0.0, 25.0)),
    )
}

pub fn status_pill(ui: &mut Ui, palette: &Palette, status: &str, label: &str) {
    let color = palette.status(status);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::new(9.5, bold()), color);
    let width = galley.size().x + 16.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 18.0), Sense::hover());
    ui.painter().rect_filled(rect, 9.0, palette.soft(color));
    ui.painter().galley(
        egui::pos2(
            rect.center().x - galley.size().x / 2.0,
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

pub const CARD_MARGIN: f32 = 18.0;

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
            .margin(Vec2::new(10.0, 7.0)),
    );
}

/// One row of labelled text fields with equal top alignment. Weights divide
/// the available width, so the fields always fit the container.
pub fn field_row(ui: &mut Ui, palette: &Palette, fields: &mut [(&str, &mut String, &str, f32)]) {
    if fields.is_empty() {
        return;
    }
    let gap = 10.0;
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
            .margin(Vec2::new(10.0, 7.0)),
    );
}

pub fn kv(ui: &mut Ui, palette: &Palette, key: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(key).size(11.5).color(palette.muted));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .size(12.0)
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

/// Simple, consistent line icons drawn with shapes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Dashboard,
    Prints,
    Import,
    Projects,
    Filament,
    Invoices,
    Settings,
}

pub fn draw_icon(painter: &egui::Painter, center: egui::Pos2, icon: Icon, color: Color32) {
    let stroke = Stroke::new(1.6, color);
    let r = 8.0;
    let s = 5.0;
    match icon {
        Icon::Dashboard => {
            for (dx, dy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let c = center + Vec2::new(dx * (s / 2.0 + 1.5), dy * (s / 2.0 + 1.5));
                painter.rect_stroke(
                    egui::Rect::from_center_size(c, Vec2::splat(s)),
                    2.0,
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
            let rect = egui::Rect::from_min_size(center + Vec2::new(-r, -5.0), Vec2::new(2.0 * r, 11.0));
            painter.rect_stroke(rect, 2.0, stroke);
            painter.line_segment(
                [center + Vec2::new(-r, -2.0), center + Vec2::new(-1.0, -2.0)],
                stroke,
            );
            painter.line_segment(
                [center + Vec2::new(-1.0, -2.0), center + Vec2::new(0.5, -5.0)],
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
            painter.rect_stroke(rect, 2.0, stroke);
            for offset in [-3.0f32, 0.5, 4.0] {
                painter.line_segment(
                    [
                        center + Vec2::new(-2.5, offset),
                        center + Vec2::new(2.5, offset),
                    ],
                    Stroke::new(1.3, color),
                );
            }
        }
        Icon::Settings => {
            for offset in [-4.5f32, 0.0, 4.5] {
                painter.line_segment(
                    [
                        center + Vec2::new(-r + 1.0, offset),
                        center + Vec2::new(r - 1.0, offset),
                    ],
                    Stroke::new(1.3, color),
                );
                let knob_x = match offset {
                    -4.5 => -2.0,
                    0.0 => 2.5,
                    _ => -0.5,
                };
                painter.circle_filled(center + Vec2::new(knob_x, offset), 1.8, color);
            }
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
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 40.0), Sense::click());
    let hovered = response.hovered();
    if active {
        ui.painter().rect_filled(rect, 10.0, palette.accent_soft);
    } else if hovered {
        ui.painter().rect_filled(rect, 10.0, palette.surface_alt);
    }
    let color = if active { palette.accent_dark } else { palette.muted };
    let icon_center = egui::pos2(rect.left() + 22.0, rect.center().y);
    draw_icon(ui.painter(), icon_center, icon, color);
    ui.painter().text(
        egui::pos2(rect.left() + 40.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::new(13.0, if active { bold() } else { FontFamily::Proportional }),
        if active { palette.accent_dark } else { palette.text },
    );
    if let Some(value) = badge.filter(|value| *value > 0) {
        let text = if value > 99 { "99+".to_string() } else { value.to_string() };
        let badge_rect = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 38.0, rect.center().y - 9.0),
            Vec2::new(26.0, 18.0),
        );
        ui.painter().rect_filled(badge_rect, 999.0, palette.soft(palette.accent));
        ui.painter().text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::new(10.5, bold()),
            palette.accent_dark,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn modal_frame(palette: &Palette) -> Frame {
    Frame::popup(&egui::Style::default()).fill(palette.surface).rounding(16.0).stroke(Stroke::new(1.0, palette.border)).inner_margin(Margin::same(22.0)).shadow(Shadow {
        offset: Vec2::new(0.0, 12.0),
        blur: 40.0,
        spread: 0.0,
        color: Color32::from_black_alpha(50),
    })
}

pub fn dim_background(ctx: &egui::Context) {
    // This layer covers the whole window and takes pointer input, so controls
    // behind a dialog (Reset database, Check for updates, settings fields)
    // cannot be clicked and cannot open a hidden second dialog.
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("printbill_dim"))
        .order(egui::Order::Middle)
        .fixed_pos(egui::Pos2::ZERO)
        .interactable(true)
        .show(ctx, |ui| {
            ui.set_min_size(screen.size());
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(rect, 0.0, Color32::from_black_alpha(60));
        });
}
