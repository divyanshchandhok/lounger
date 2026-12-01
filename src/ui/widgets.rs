use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, RichText, Role, Sense, Stroke, StrokeKind, Vec2, WidgetInfo,
};

use super::icons::{self, Icon};
use super::theme::{self, BORDER, CARD_HI, HOVER, INSET, TEXT, TEXT_DIM, TEXT_FAINT};
use crate::model::{Input, Mods, PadState};

/// Page title with an optional row of actions on the right.
pub fn page_header(ui: &mut egui::Ui, title: &str, subtitle: &str, actions: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(RichText::new(title).font(theme::bold(24.0)).color(TEXT));
            if !subtitle.is_empty() {
                ui.label(RichText::new(subtitle).color(TEXT_DIM));
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), actions);
    });
    ui.add_space(18.0);
}

pub fn card_title(ui: &mut egui::Ui, title: &str) {
    ui.label(RichText::new(title).font(theme::bold(15.0)).color(TEXT));
    ui.add_space(4.0);
}

/// Card title with a one-line explanation under it.
pub fn card_heading(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.spacing_mut().item_spacing.y = 3.0;
    ui.label(RichText::new(title).font(theme::bold(15.0)).color(TEXT));
    ui.label(RichText::new(subtitle).color(TEXT_FAINT).size(12.5));
    ui.spacing_mut().item_spacing.y = 8.0;
    ui.add_space(10.0);
}

/// Small uppercase label used to group rows inside a card.
pub fn group_label(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text.to_uppercase()).font(theme::bold(10.5)).color(TEXT_FAINT).extra_letter_spacing(0.6));
}

/// A rounded pill with a dot, e.g. status badges.
pub fn pill(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
    let font = theme::bold(11.5);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, color);
    let size = Vec2::new(galley.size().x + 26.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(11), color.gamma_multiply(0.15));
    p.circle_filled(Pos2::new(rect.left() + 10.5, rect.center().y), 3.0, color);
    p.galley(Pos2::new(rect.left() + 18.0, rect.center().y - galley.size().y / 2.0), galley, color);
    resp
}

/// A plain rounded tag without a dot (counts, kinds).
pub fn tag(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), theme::bold(11.0), color);
    let size = Vec2::new(galley.size().x + 14.0, 20.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(6), color.gamma_multiply(0.14));
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
    resp
}

/// Small key-cap style label (for chords like "Back + Start").
pub fn keycap(ui: &mut egui::Ui, text: &str) {
    let font = theme::bold(11.5);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, TEXT);
    let size = Vec2::new((galley.size().x + 14.0).max(24.0), 22.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect.translate(Vec2::new(0.0, 1.5)), CornerRadius::same(6), INSET);
    p.rect_filled(rect, CornerRadius::same(6), CARD_HI);
    p.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, BORDER), StrokeKind::Inside);
    p.galley(rect.center() - galley.size() / 2.0, galley, TEXT);
}

/// A chord like `Back + Start` drawn as keycaps.
pub fn chord(ui: &mut egui::Ui, keys: &[&str]) {
    ui.spacing_mut().item_spacing.x = 5.0;
    for (i, k) in keys.iter().enumerate() {
        if i > 0 {
            ui.label(RichText::new("+").color(TEXT_FAINT).size(12.0));
        }
        keycap(ui, k);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

/// The app's button. Disabled buttons are drawn flat so they never look clickable.
pub fn button(ui: &mut egui::Ui, kind: Kind, icon: Option<Icon>, text: &str, enabled: bool) -> egui::Response {
    button_with_width(ui, kind, icon, text, enabled, 0.0)
}

/// Like [`button`], at least `min_width` wide with the content centered.
pub fn button_with_width(ui: &mut egui::Ui, kind: Kind, icon: Option<Icon>, text: &str, enabled: bool, min_width: f32) -> egui::Response {
    let accent = ui.visuals().selection.stroke.color;
    let font = if kind == Kind::Primary || kind == Kind::Danger { theme::bold(13.5) } else { FontId::proportional(13.5) };
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, TEXT);
    let icon_w = if icon.is_some() { 15.0 + if text.is_empty() { 0.0 } else { 8.0 } } else { 0.0 };
    let pad = if text.is_empty() { 9.0 } else { 14.0 };
    let content_w = galley.size().x + icon_w;
    let size = Vec2::new((content_w + pad * 2.0).max(min_width), 34.0);
    let (rect, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, text));
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();
    let (fill, stroke, fg) = match (kind, enabled) {
        (_, false) => (if kind == Kind::Ghost { Color32::TRANSPARENT } else { CARD_HI }, Stroke::NONE, TEXT_FAINT),
        (Kind::Primary, true) => {
            let f = if pressed {
                accent.gamma_multiply(0.85)
            } else if hovered {
                theme::lighten(accent, 0.12)
            } else {
                accent
            };
            (f, Stroke::NONE, theme::on_color(accent))
        }
        (Kind::Danger, true) => {
            let f = if hovered { theme::lighten(theme::BAD, 0.1) } else { theme::BAD };
            (f, Stroke::NONE, Color32::WHITE)
        }
        (Kind::Secondary, true) => {
            (if hovered { HOVER } else { CARD_HI }, Stroke::new(1.0, if hovered { theme::lighten(BORDER, 0.08) } else { BORDER }), TEXT)
        }
        (Kind::Ghost, true) => (
            if hovered { Color32::from_white_alpha(10) } else { Color32::TRANSPARENT },
            Stroke::NONE,
            if hovered { TEXT } else { TEXT_DIM },
        ),
    };
    let p = ui.painter();
    p.rect(rect, CornerRadius::same(8), fill, stroke, StrokeKind::Inside);
    let mut x = rect.center().x - content_w / 2.0;
    if let Some(i) = icon {
        icons::paint(p, Rect::from_center_size(Pos2::new(x + 7.5, rect.center().y), Vec2::splat(15.0)), i, fg);
        x += icon_w;
    }
    p.galley_with_override_text_color(Pos2::new(x, rect.center().y - galley.size().y / 2.0), galley, fg);
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub fn primary_button(ui: &mut egui::Ui, icon: Option<Icon>, text: &str) -> egui::Response {
    button(ui, Kind::Primary, icon, text, true)
}

pub fn ghost_button(ui: &mut egui::Ui, icon: Option<Icon>, text: &str) -> egui::Response {
    button(ui, Kind::Secondary, icon, text, true)
}

/// Square icon-only button with a tooltip.
pub fn icon_button(ui: &mut egui::Ui, icon: Icon, tooltip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, tooltip));
    let hovered = resp.hovered();
    if hovered {
        ui.painter().rect_filled(rect, CornerRadius::same(8), Color32::from_white_alpha(12));
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(15.0)), icon, if hovered { TEXT } else { TEXT_DIM });
    resp.on_hover_text(tooltip)
}

/// iOS-style switch.
pub fn toggle(ui: &mut egui::Ui, on: &mut bool, label: &str) -> egui::Response {
    let size = Vec2::new(38.0, 22.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    resp.widget_info(|| WidgetInfo::selected(Role::Switch, true, *on, label));
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let accent = ui.visuals().selection.stroke.color;
    let off = if resp.hovered() { theme::lighten(CARD_HI, 0.06) } else { HOVER };
    let fill = lerp_color(off, accent, t);
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(11), fill);
    let x = egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, t);
    p.circle_filled(Pos2::new(x, rect.center().y), 8.0, Color32::WHITE);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

/// A settings row: label and hint on the left, control on the right.
/// The control gets the label's id so it can name itself for screen readers.
pub fn setting_row<R>(ui: &mut egui::Ui, label: &str, hint: &str, control: impl FnOnce(&mut egui::Ui, egui::Id) -> R) -> R {
    let mut out = None;
    ui.horizontal(|ui| {
        ui.set_min_height(40.0);
        let label_w = (ui.available_width() - 340.0).max(180.0);
        let mut label_id = egui::Id::NULL;
        ui.vertical(|ui| {
            ui.set_width(label_w);
            ui.spacing_mut().item_spacing.y = 2.0;
            label_id = ui.label(RichText::new(label).color(TEXT)).id;
            if !hint.is_empty() {
                ui.label(RichText::new(hint).color(TEXT_FAINT).size(12.0));
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| out = Some(control(ui, label_id)));
    });
    out.expect("row control ran")
}

/// Chip with an × that removes it when clicked.
pub fn removable_chip(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(12.5), TEXT);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(galley.size().x + 38.0, 26.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Remove {text}")));
    let hovered = resp.hovered();
    let p = ui.painter();
    p.rect(
        rect,
        CornerRadius::same(13),
        if hovered { HOVER } else { CARD_HI },
        Stroke::new(1.0, if hovered { theme::BAD.gamma_multiply(0.5) } else { BORDER }),
        egui::StrokeKind::Inside,
    );
    p.galley_with_override_text_color(Pos2::new(rect.left() + 12.0, rect.center().y - galley.size().y / 2.0), galley, TEXT);
    let x = Rect::from_center_size(Pos2::new(rect.right() - 14.0, rect.center().y), Vec2::splat(10.0));
    icons::paint(p, x, Icon::Close, if hovered { theme::BAD } else { TEXT_FAINT });
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text("Remove")
}

pub fn divider(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 9.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, BORDER));
}

/// Segmented control. Returns the clicked index.
pub fn segmented(ui: &mut egui::Ui, items: &[(String, Option<usize>)], selected: usize) -> Option<usize> {
    let mut clicked = None;
    let accent = ui.visuals().selection.stroke.color;
    egui::Frame::new()
        .fill(INSET)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(3))
        .stroke(Stroke::new(1.0, BORDER))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.horizontal(|ui| {
                for (i, (label, count)) in items.iter().enumerate() {
                    let sel = i == selected;
                    let font = if sel { theme::bold(13.0) } else { FontId::proportional(13.0) };
                    let galley = ui.painter().layout_no_wrap(label.clone(), font, TEXT);
                    let count_galley =
                        count.filter(|c| *c > 0).map(|c| ui.painter().layout_no_wrap(c.to_string(), theme::bold(10.5), TEXT));
                    let extra = count_galley.as_ref().map_or(0.0, |g| g.size().x + 14.0);
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(galley.size().x + 24.0 + extra, 28.0), Sense::click());
                    resp.widget_info(|| WidgetInfo::selected(Role::Tab, true, sel, label));
                    let p = ui.painter();
                    if sel {
                        p.rect_filled(rect, CornerRadius::same(7), CARD_HI);
                        p.rect_stroke(rect, CornerRadius::same(7), Stroke::new(1.0, BORDER), StrokeKind::Inside);
                    } else if resp.hovered() {
                        p.rect_filled(rect, CornerRadius::same(7), Color32::from_white_alpha(6));
                    }
                    let fg = if sel { TEXT } else { TEXT_DIM };
                    let gx = rect.left() + 12.0;
                    p.galley_with_override_text_color(Pos2::new(gx, rect.center().y - galley.size().y / 2.0), galley.clone(), fg);
                    if let Some(cg) = count_galley {
                        let b = Rect::from_min_size(
                            Pos2::new(gx + galley.size().x + 6.0, rect.center().y - 8.0),
                            Vec2::new(cg.size().x + 8.0, 16.0),
                        );
                        p.rect_filled(
                            b,
                            CornerRadius::same(8),
                            if sel { theme::accent_soft_c(accent, 60) } else { Color32::from_white_alpha(10) },
                        );
                        p.galley_with_override_text_color(b.center() - cg.size() / 2.0, cg, if sel { TEXT } else { TEXT_DIM });
                    }
                    if resp.clicked() {
                        clicked = Some(i);
                    }
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                }
            });
        });
    clicked
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// Inline banner for problems and hints.
pub fn alert(ui: &mut egui::Ui, severity: Severity, title: &str, detail: &[String]) {
    let (color, icon) = match severity {
        Severity::Error => (theme::BAD, Icon::Error),
        Severity::Warning => (theme::WARN, Icon::Warning),
    };
    egui::Frame::new()
        .fill(color.gamma_multiply(0.08))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.35)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                icons::show(ui, icon, 17.0, color);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(RichText::new(title).font(theme::bold(14.0)).color(TEXT));
                    for d in detail {
                        ui.label(RichText::new(d).color(TEXT_DIM).size(12.5));
                    }
                });
            });
        });
    ui.add_space(10.0);
}

/// Text input with consistent styling.
pub fn text_field<'a>(text: &'a mut String, hint: &str, width: f32) -> egui::TextEdit<'a> {
    egui::TextEdit::singleline(text)
        .hint_text(RichText::new(hint).color(TEXT_FAINT))
        .desired_width(width)
        .margin(Margin::symmetric(10, 8))
        .background_color(INSET)
}

/// Live controller drawing. `selected` outlines an input (used by the editor).
/// `describe` supplies the hover text for each control. Returns the clicked control.
pub fn gamepad(
    ui: &mut egui::Ui,
    pad: &PadState,
    mods: Mods,
    selected: Option<Input>,
    width: f32,
    describe: &dyn Fn(Input) -> String,
) -> Option<Input> {
    let accent = ui.visuals().selection.stroke.color;
    let size = Vec2::new(width, width * 0.58);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Image, true, "Controller"));
    let p = ui.painter_at(rect.expand(4.0));
    let s = width / 520.0;
    let at = |x: f32, y: f32| Pos2::new(rect.left() + x * s, rect.top() + y * s);
    let font = |px: f32| theme::bold((px * s).max(9.0));

    let body = Color32::from_rgb(0x22, 0x27, 0x32);
    let body_edge = Color32::from_rgb(0x30, 0x37, 0x46);
    let shadow = Color32::from_rgb(0x10, 0x12, 0x17);
    let idle = Color32::from_rgb(0x2d, 0x33, 0x41);
    let well = Color32::from_rgb(0x16, 0x1a, 0x22);
    let dim = if pad.connected { 1.0 } else { 0.55 };
    let label_c = TEXT.gamma_multiply(dim);

    let pointer = resp.hover_pos();
    let mut hits: Vec<(Input, Rect, bool)> = Vec::new();
    let ring = |input: Input| if selected == Some(input) { Stroke::new(2.0, accent) } else { Stroke::NONE };

    // Shoulders sit behind the body.
    for (input, x, value) in [(Input::LeftTrigger, 112.0, pad.left_trigger), (Input::RightTrigger, 318.0, pad.right_trigger)] {
        let r = Rect::from_min_max(at(x, 6.0), at(x + 90.0, 30.0));
        let cr = CornerRadius::same((10.0 * s) as u8);
        p.rect_filled(r, cr, idle);
        let mut f = r;
        f.set_width(r.width() * value.clamp(0.0, 1.0));
        if f.width() > 1.0 {
            p.rect_filled(f, cr, accent);
        }
        p.rect_stroke(r, cr, ring(input), StrokeKind::Outside);
        p.text(r.center(), Align2::CENTER_CENTER, input.short(), font(11.0), label_c);
        hits.push((input, r, false));
    }
    for (input, x) in [(Input::LeftShoulder, 100.0), (Input::RightShoulder, 305.0)] {
        let r = Rect::from_min_max(at(x, 38.0), at(x + 115.0, 84.0));
        let cr = CornerRadius::same((14.0 * s) as u8);
        p.rect_filled(r.expand(1.0), cr, body_edge);
        p.rect_filled(r, cr, if pad.is_pressed(input) { accent } else { idle });
        p.text(Pos2::new(r.center().x, at(0.0, 51.0).y), Align2::CENTER_CENTER, input.short(), font(11.0), label_c);
        let visible = Rect::from_min_max(r.min, Pos2::new(r.max.x, at(0.0, 64.0).y));
        if selected == Some(input) {
            p.rect_stroke(visible, cr, ring(input), StrokeKind::Outside);
        }
        hits.push((input, visible, false));
    }

    // Body: union of a rounded top and two tapered grips. Drawn as shadow, outline, then fill
    // so the overlapping pieces read as one shape.
    let grips = [((148.0, 140.0, 72.0), (116.0, 252.0, 42.0)), ((372.0, 140.0, 72.0), (404.0, 252.0, 42.0))];
    let body_shape = |grow: f32, off: Vec2, color: Color32| {
        let top = Rect::from_min_max(at(92.0, 62.0), at(428.0, 192.0)).expand(grow).translate(off);
        p.rect_filled(top, CornerRadius::same(((66.0 * s) + grow) as u8), color);
        for ((x0, y0, r0), (x1, y1, r1)) in grips {
            for i in 0..=24 {
                let t = i as f32 / 24.0;
                let c = at(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t) + off;
                p.circle_filled(c, (r0 + (r1 - r0) * t) * s + grow, color);
            }
        }
    };
    body_shape(0.0, Vec2::new(0.0, 6.0 * s), shadow);
    body_shape(1.2, Vec2::ZERO, body_edge);
    body_shape(0.0, Vec2::ZERO, body);

    // Sticks.
    for (input, click, cx, cy, v) in [
        (Input::LeftStick, Input::LeftThumb, 160.0, 128.0, pad.left_stick),
        (Input::RightStick, Input::RightThumb, 308.0, 200.0, pad.right_stick),
    ] {
        let c = at(cx, cy);
        let outer = 34.0 * s;
        p.circle_filled(c, outer, well);
        p.circle_stroke(c, outer, Stroke::new(1.0, body_edge));
        let knob = c + Vec2::new(v.x, -v.y) * outer * 0.5;
        let clicked = pad.is_pressed(click);
        if !v.is_zero() {
            p.line_segment([c, knob], Stroke::new(2.0 * s.max(0.8), theme::accent_soft_c(accent, 150)));
        }
        p.circle_filled(knob + Vec2::new(0.0, 2.0 * s), 22.0 * s, shadow);
        p.circle_filled(knob, 22.0 * s, if clicked { accent } else { idle });
        p.circle_stroke(knob, 15.0 * s, Stroke::new(1.0, Color32::from_white_alpha(14)));
        let sel = selected == Some(input) || selected == Some(click);
        if sel {
            p.circle_stroke(c, outer + 2.0, Stroke::new(2.0, accent));
        }
        hits.push((input, Rect::from_center_size(c, Vec2::splat(outer * 2.0)), true));
        hits.push((click, Rect::from_center_size(knob, Vec2::splat(26.0 * s)), true));
    }

    // D-pad: a plus shape with arrow marks.
    let dc = at(212.0, 200.0);
    let arm = 14.0 * s;
    p.circle_filled(dc, arm * 2.6, well);
    let cross = |grow: f32, color: Color32| {
        p.rect_filled(
            Rect::from_center_size(dc, Vec2::new(arm * 3.4, arm * 1.25)).expand(grow),
            CornerRadius::same((4.0 * s) as u8),
            color,
        );
        p.rect_filled(
            Rect::from_center_size(dc, Vec2::new(arm * 1.25, arm * 3.4)).expand(grow),
            CornerRadius::same((4.0 * s) as u8),
            color,
        );
    };
    cross(1.0, body_edge);
    cross(0.0, idle);
    for (input, dir) in [
        (Input::DPadUp, Vec2::new(0.0, -1.0)),
        (Input::DPadDown, Vec2::new(0.0, 1.0)),
        (Input::DPadLeft, Vec2::new(-1.0, 0.0)),
        (Input::DPadRight, Vec2::new(1.0, 0.0)),
    ] {
        let r = Rect::from_center_size(dc + dir * arm * 1.1, Vec2::splat(arm * 1.25));
        if pad.is_pressed(input) {
            p.rect_filled(r, CornerRadius::same((4.0 * s) as u8), accent);
        }
        if selected == Some(input) {
            p.rect_stroke(r, CornerRadius::same((4.0 * s) as u8), Stroke::new(2.0, accent), StrokeKind::Outside);
        }
        let tip = r.center() + dir * 3.2 * s;
        let side = Vec2::new(-dir.y, dir.x) * 3.2 * s;
        let base = r.center() - dir * 1.8 * s;
        p.add(egui::Shape::convex_polygon(vec![tip, base + side, base - side], label_c.gamma_multiply(0.7), Stroke::NONE));
        hits.push((input, r, false));
    }

    // Face buttons.
    let fc = at(362.0, 128.0);
    let gap = 25.0 * s;
    for (input, off, col) in [
        (Input::Y, Vec2::new(0.0, -1.0), Color32::from_rgb(0xf5, 0xc8, 0x4a)),
        (Input::A, Vec2::new(0.0, 1.0), Color32::from_rgb(0x5c, 0xd6, 0x7c)),
        (Input::X, Vec2::new(-1.0, 0.0), Color32::from_rgb(0x5a, 0x9b, 0xff)),
        (Input::B, Vec2::new(1.0, 0.0), Color32::from_rgb(0xf2, 0x6d, 0x6d)),
    ] {
        let c = fc + off * gap;
        let r = 14.0 * s;
        let pressed = pad.is_pressed(input);
        p.circle_filled(c + Vec2::new(0.0, 2.0 * s), r, shadow);
        p.circle_filled(c, r, if pressed { col } else { idle });
        p.circle_stroke(
            c,
            r,
            if selected == Some(input) { Stroke::new(2.0, accent) } else { Stroke::new(1.0, col.gamma_multiply(0.45 * dim)) },
        );
        p.text(
            c,
            Align2::CENTER_CENTER,
            input.short(),
            font(13.0),
            if pressed { Color32::from_rgb(0x10, 0x12, 0x16) } else { col.gamma_multiply(dim) },
        );
        hits.push((input, Rect::from_center_size(c, Vec2::splat(r * 2.0)), true));
    }

    // Center buttons, with drawn glyphs instead of symbol characters.
    for (input, x, y, r) in [(Input::Back, 226.0, 118.0, 10.0), (Input::Start, 294.0, 118.0, 10.0), (Input::Guide, 260.0, 88.0, 15.0)] {
        let c = at(x, y);
        let pressed = pad.is_pressed(input);
        p.circle_filled(c, r * s, if pressed { accent } else { idle });
        p.circle_stroke(c, r * s, if selected == Some(input) { Stroke::new(2.0, accent) } else { Stroke::new(1.0, body_edge) });
        let g = label_c.gamma_multiply(0.8);
        let u = s;
        match input {
            Input::Back => {
                p.rect_stroke(
                    Rect::from_center_size(c + Vec2::new(-1.5, -1.5) * u, Vec2::splat(6.0 * u)),
                    CornerRadius::same(1),
                    Stroke::new(1.0, g),
                    StrokeKind::Middle,
                );
                p.rect_filled(Rect::from_center_size(c + Vec2::new(1.5, 1.5) * u, Vec2::splat(6.0 * u)), CornerRadius::same(1), g);
            }
            Input::Start => {
                for dy in [-2.6, 0.0, 2.6] {
                    p.line_segment([c + Vec2::new(-3.5, dy) * u, c + Vec2::new(3.5, dy) * u], Stroke::new(1.2, g));
                }
            }
            _ => {
                p.circle_stroke(c, 7.5 * u, Stroke::new(1.5, g));
                p.line_segment([c + Vec2::new(-4.0, -4.0) * u, c + Vec2::new(4.0, 4.0) * u], Stroke::new(1.5, g));
                p.line_segment([c + Vec2::new(4.0, -4.0) * u, c + Vec2::new(-4.0, 4.0) * u], Stroke::new(1.5, g));
            }
        }
        hits.push((input, Rect::from_center_size(c, Vec2::splat(r * 2.2 * s)), true));
    }

    // Status line under the controller.
    let status_pos = at(260.0, 290.0);
    if !mods.is_none() {
        p.text(status_pos, Align2::CENTER_CENTER, format!("{} layer active", mods.label()), theme::bold(12.0), accent);
    } else if !pad.connected {
        p.text(status_pos, Align2::CENTER_CENTER, "No controller connected", FontId::proportional(12.0), TEXT_FAINT);
    }

    // Hover: outline the control under the pointer and describe it.
    let hovered = pointer.and_then(|pp| hits.iter().rev().find(|(_, r, _)| r.contains(pp)).copied());
    if let Some((input, r, round)) = hovered {
        let st = Stroke::new(1.5, Color32::from_white_alpha(120));
        if round {
            p.circle_stroke(r.center(), r.width() / 2.0 + 2.0, st);
        } else {
            p.rect_stroke(r.expand(2.0), CornerRadius::same(6), st, StrokeKind::Middle);
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        resp.clone().on_hover_ui_at_pointer(|ui| {
            ui.label(RichText::new(input.label()).font(theme::bold(13.0)).color(TEXT));
            ui.label(RichText::new(describe(input)).color(TEXT_DIM).size(12.5));
        });
    }
    if resp.clicked() { hovered.map(|h| h.0) } else { None }
}

/// Fill + border used for inset areas (code, readouts).
pub fn inset_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(INSET)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 10))
}

pub fn card_hi_frame() -> egui::Frame {
    egui::Frame::new().fill(CARD_HI).corner_radius(CornerRadius::same(10)).inner_margin(Margin::same(12))
}
