use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, Visuals,
};

use crate::config::Accent;

pub const BG: Color32 = Color32::from_rgb(0x0e, 0x10, 0x15);
pub const SIDEBAR: Color32 = Color32::from_rgb(0x12, 0x14, 0x1a);
pub const CARD: Color32 = Color32::from_rgb(0x17, 0x1a, 0x21);
pub const CARD_HI: Color32 = Color32::from_rgb(0x1e, 0x22, 0x2b);
pub const HOVER: Color32 = Color32::from_rgb(0x25, 0x2a, 0x35);
pub const BORDER: Color32 = Color32::from_rgb(0x27, 0x2c, 0x37);
pub const INSET: Color32 = Color32::from_rgb(0x0b, 0x0d, 0x11);
pub const TEXT: Color32 = Color32::from_rgb(0xe8, 0xea, 0xf0);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x9a, 0xa1, 0xb2);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(0x6b, 0x73, 0x86);
pub const GOOD: Color32 = Color32::from_rgb(0x3d, 0xd6, 0x8c);
pub const WARN: Color32 = Color32::from_rgb(0xf5, 0xb7, 0x4a);
pub const BAD: Color32 = Color32::from_rgb(0xf2, 0x6d, 0x6d);

/// Font family for headings and emphasis (Inter SemiBold).
pub fn bold_family() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, bold_family())
}

/// Bundled Inter, so the app looks the same everywhere and has a real bold weight.
/// egui's built-in fonts stay behind it as fallbacks.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("Inter".into(), Arc::new(FontData::from_static(include_bytes!("../../assets/fonts/Inter-Regular.ttf"))));
    fonts
        .font_data
        .insert("Inter-SemiBold".into(), Arc::new(FontData::from_static(include_bytes!("../../assets/fonts/Inter-SemiBold.ttf"))));
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.insert(0, "Inter".into());
    let mut bold = proportional.clone();
    bold[0] = "Inter-SemiBold".into();
    fonts.families.insert(bold_family(), bold);
    ctx.set_fonts(fonts);
}

pub fn accent_rgb(a: Accent) -> [u8; 3] {
    match a {
        Accent::Violet => [0x8b, 0x6c, 0xff],
        Accent::Teal => [0x2e, 0xc4, 0xb6],
        Accent::Amber => [0xf5, 0xa5, 0x24],
        Accent::Rose => [0xf0, 0x5d, 0x8c],
        Accent::Blue => [0x4c, 0x8d, 0xff],
    }
}

pub fn accent(a: Accent) -> Color32 {
    let [r, g, b] = accent_rgb(a);
    Color32::from_rgb(r, g, b)
}

pub fn accent_soft(a: Accent, alpha: u8) -> Color32 {
    let [r, g, b] = accent_rgb(a);
    Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

pub fn accent_soft_c(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

/// Text color that reads well on top of `bg` (dark text on light accents like amber).
pub fn on_color(bg: Color32) -> Color32 {
    let l = 0.299 * bg.r() as f32 + 0.587 * bg.g() as f32 + 0.114 * bg.b() as f32;
    if l > 165.0 { Color32::from_rgb(0x14, 0x12, 0x0c) } else { Color32::WHITE }
}

/// Blend `c` toward white by `t` (0..1). Used for hover states on solid fills.
pub fn lighten(c: Color32, t: f32) -> Color32 {
    let m = |v: u8| (v as f32 + (255.0 - v as f32) * t) as u8;
    Color32::from_rgb(m(c.r()), m(c.g()), m(c.b()))
}

pub fn apply(ctx: &egui::Context, a: Accent, scale: f32) {
    let acc = accent(a);
    let mut v = Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = CARD;
    v.extreme_bg_color = INSET;
    v.faint_bg_color = CARD_HI;
    v.code_bg_color = INSET;
    v.window_stroke = Stroke::new(1.0, BORDER);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(10);
    v.window_shadow = Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(110) };
    v.popup_shadow = Shadow { offset: [0, 8], blur: 20, spread: 0, color: Color32::from_black_alpha(140) };
    v.hyperlink_color = acc;
    v.selection.bg_fill = accent_soft(a, 90);
    v.selection.stroke = Stroke::new(1.0, acc);
    v.warn_fg_color = WARN;
    v.error_fg_color = BAD;
    v.slider_trailing_fill = true;
    v.striped = false;
    v.text_cursor.stroke = Stroke::new(2.0, acc);
    v.disabled_alpha = 0.45;

    let r = CornerRadius::same(8);
    v.widgets.noninteractive.bg_fill = CARD;
    v.widgets.noninteractive.weak_bg_fill = CARD;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.noninteractive.corner_radius = r;

    v.widgets.inactive.bg_fill = CARD_HI;
    v.widgets.inactive.weak_bg_fill = CARD_HI;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.inactive.corner_radius = r;

    v.widgets.hovered.bg_fill = HOVER;
    v.widgets.hovered.weak_bg_fill = HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, accent_soft(a, 140));
    v.widgets.hovered.fg_stroke = Stroke::new(1.5, TEXT);
    v.widgets.hovered.corner_radius = r;
    v.widgets.hovered.expansion = 0.0;

    v.widgets.active.bg_fill = accent_soft(a, 70);
    v.widgets.active.weak_bg_fill = accent_soft(a, 70);
    v.widgets.active.bg_stroke = Stroke::new(1.0, acc);
    v.widgets.active.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    v.widgets.active.corner_radius = r;
    v.widgets.active.expansion = 0.0;

    v.widgets.open = v.widgets.active;
    v.widgets.open.bg_fill = HOVER;
    v.widgets.open.weak_bg_fill = HOVER;

    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.text_styles = [
            (TextStyle::Heading, bold(24.0)),
            (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
        ]
        .into();
        s.spacing.item_spacing = egui::vec2(10.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.interact_size.y = 32.0;
        s.spacing.slider_width = 240.0;
        s.spacing.slider_rail_height = 6.0;
        s.spacing.combo_width = 220.0;
        s.spacing.window_margin = Margin::same(16);
        s.spacing.menu_margin = Margin::same(6);
        s.spacing.scroll = egui::style::ScrollStyle::floating();
        s.spacing.scroll.floating_allocated_width = 0.0;
        s.interaction.selectable_labels = false;
    });
    ctx.set_zoom_factor(scale.clamp(0.75, 2.0));
}

/// Standard card container.
pub fn card() -> egui::Frame {
    egui::Frame::new().fill(CARD).stroke(Stroke::new(1.0, BORDER)).corner_radius(CornerRadius::same(12)).inner_margin(Margin::same(18))
}
