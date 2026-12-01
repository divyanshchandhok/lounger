use eframe::egui::{self, Color32, CornerRadius, Rect, RichText, Stroke, Vec2};

use super::icons::{self, Icon};
use super::theme::{self, BORDER, INSET, TEXT, TEXT_DIM, TEXT_FAINT};
use super::widgets::{self, Kind};
use super::{App, SaveAction};
use crate::config::{Accent, Settings};
use crate::model;

#[derive(Default)]
pub struct SettingsState {
    new_disabled: String,
    new_allowed: String,
}

fn slider(
    ui: &mut egui::Ui,
    label: egui::Id,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    suffix: &str,
    decimals: usize,
) -> bool {
    // Fixed-width number box on the right so every row lines up.
    let size = Vec2::new(ui.spacing().slider_width + 108.0, 32.0);
    ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let number = ui
            .add_sized(
                [100.0, 30.0],
                egui::DragValue::new(value)
                    .range(range.clone())
                    .suffix(suffix)
                    .fixed_decimals(decimals)
                    .speed((range.end() - range.start()) / 300.0)
                    .clamp_existing_to_range(false),
            )
            .labelled_by(label);
        let slide = ui
            .add(
                egui::Slider::new(value, range)
                    .show_value(false)
                    // Only clamp/round what the user edits; never rewrite values loaded from disk.
                    .clamping(egui::SliderClamping::Edits)
                    .fixed_decimals(decimals),
            )
            .labelled_by(label);
        number.changed() || slide.changed()
    })
    .inner
}

fn slider_row(
    ui: &mut egui::Ui,
    label: &str,
    hint: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    suffix: &str,
    decimals: usize,
) -> bool {
    widgets::setting_row(ui, label, hint, |ui, id| slider(ui, id, value, range, suffix, decimals))
}

fn toggle_row(ui: &mut egui::Ui, label: &str, hint: &str, value: &mut bool) -> bool {
    widgets::setting_row(ui, label, hint, |ui, _| widgets::toggle(ui, value, label).changed())
}

fn list_editor(ui: &mut egui::Ui, id: &str, items: &mut Vec<String>, draft: &mut String, hint: &str) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        let mut remove = None;
        for (i, item) in items.iter().enumerate() {
            if widgets::removable_chip(ui, item).clicked() {
                remove = Some(i);
            }
        }
        if let Some(i) = remove {
            items.remove(i);
            changed = true;
        }
        if items.is_empty() {
            ui.label(RichText::new("None").color(TEXT_FAINT).size(12.5));
        }
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let resp = ui.add(widgets::text_field(draft, hint, 220.0).id_salt(id));
        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let can_add = !draft.trim().is_empty();
        if (widgets::button(ui, Kind::Secondary, Some(Icon::Plus), "Add", can_add).clicked() || enter) && can_add {
            let v = draft.trim().to_string();
            if !items.iter().any(|x| x.eq_ignore_ascii_case(&v)) {
                items.push(v);
                changed = true;
            }
            draft.clear();
            if enter {
                resp.request_focus();
            }
        }
    });
    changed
}

/// Stick position against the configured dead zone.
fn stick_view(ui: &mut egui::Ui, label: &str, raw: model::Vec2, dead_zone: f32, connected: bool) {
    let accent = ui.visuals().selection.stroke.color;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(112.0), egui::Sense::hover());
        let p = ui.painter();
        let c = rect.center();
        let r = rect.width() / 2.0 - 2.0;
        p.circle_filled(c, r, INSET);
        p.circle_stroke(c, r, Stroke::new(1.0, BORDER));
        p.circle_filled(c, r * dead_zone.clamp(0.0, 1.0), theme::accent_soft_c(accent, 34));
        p.circle_stroke(c, r * dead_zone.clamp(0.0, 1.0), Stroke::new(1.0, theme::accent_soft_c(accent, 120)));
        p.hline(c.x - r..=c.x + r, c.y, Stroke::new(1.0, Color32::from_white_alpha(8)));
        p.vline(c.x, c.y - r..=c.y + r, Stroke::new(1.0, Color32::from_white_alpha(8)));
        if connected {
            let pos = c + Vec2::new(raw.x, -raw.y) * r;
            let inside = (raw.x * raw.x + raw.y * raw.y).sqrt() < dead_zone;
            p.circle_filled(pos, 5.5, if inside { TEXT_FAINT } else { accent });
            p.circle_stroke(pos, 5.5, Stroke::new(1.5, Color32::from_black_alpha(120)));
        }
        ui.label(RichText::new(label).size(12.0).color(TEXT_DIM));
    });
}

/// Trigger pull with the "pressed" threshold marked.
fn trigger_view(ui: &mut egui::Ui, label: &str, value: f32, threshold: f32) {
    let accent = ui.visuals().selection.stroke.color;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(12.0).color(TEXT_DIM));
        let (rect, _) = ui.allocate_exact_size(Vec2::new(150.0, 10.0), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(5), INSET);
        let mut f = rect;
        f.set_width(rect.width() * value.clamp(0.0, 1.0));
        if f.width() > 0.5 {
            p.rect_filled(f, CornerRadius::same(5), if value >= threshold { accent } else { TEXT_FAINT });
        }
        let x = rect.left() + rect.width() * threshold;
        p.vline(x, rect.top() - 3.0..=rect.bottom() + 3.0, Stroke::new(2.0, TEXT));
    });
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let saved = app.saved_settings.clone();
    let dirty = saved != app.settings;

    widgets::page_header(ui, "Settings", "Tune how the controller feels. App profiles can override mouse speed.", |ui| {
        if widgets::button(
            ui,
            Kind::Ghost,
            Some(Icon::Undo),
            "Restore defaults",
            app.settings != Settings { ui: app.settings.ui.clone(), ..Settings::default() },
        )
        .on_hover_text("Reset everything except appearance. Nothing is saved until you press Save.")
        .clicked()
        {
            let ui_settings = app.settings.ui.clone();
            app.settings = Settings::default();
            app.settings.ui = ui_settings;
        }
    });

    let pad = app.snapshot.pad;
    let s = &mut app.settings;
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::card_heading(ui, "Mouse", "How the cursor and scroll wheel respond to the sticks.");
        slider_row(ui, "Cursor speed", "Pixels per second at full tilt", &mut s.mouse.speed, 100.0..=3000.0, " px/s", 0);
        widgets::divider(ui);
        slider_row(
            ui,
            "Acceleration",
            "Extra speed when the stick is pushed all the way",
            &mut s.mouse.acceleration,
            0.0..=6000.0,
            " px/s²",
            0,
        );
        widgets::divider(ui);
        slider_row(
            ui,
            "Acceleration threshold",
            "How far to push before accelerating",
            &mut s.mouse.acceleration_threshold,
            0.5..=1.0,
            "",
            2,
        );
        widgets::divider(ui);
        slider_row(ui, "Scroll speed", "Wheel speed for the scroll stick", &mut s.mouse.wheel_speed, 500.0..=15000.0, "", 0);
    });
    ui.add_space(14.0);
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::card_heading(ui, "Controller", "Dead zones ignore small movements so worn sticks don't drift.");
        ui.horizontal_top(|ui| {
            let controls_w = (ui.available_width() - 290.0).max(320.0);
            ui.vertical(|ui| {
                ui.set_width(controls_w);
                slider_row(ui, "Left stick dead zone", "", &mut s.controller.left_dead_zone, 0.0..=0.6, "", 2);
                widgets::divider(ui);
                slider_row(ui, "Right stick dead zone", "", &mut s.controller.right_dead_zone, 0.0..=0.6, "", 2);
                widgets::divider(ui);
                slider_row(
                    ui,
                    "Trigger threshold",
                    "How far to pull before it counts",
                    &mut s.controller.trigger_threshold,
                    0.05..=0.95,
                    "",
                    2,
                );
            });
            ui.add_space(12.0);
            widgets::card_hi_frame().show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        stick_view(ui, "Left stick", pad.raw_left_stick, s.controller.left_dead_zone, pad.connected);
                        stick_view(ui, "Right stick", pad.raw_right_stick, s.controller.right_dead_zone, pad.connected);
                    });
                    ui.add_space(4.0);
                    trigger_view(ui, "LT", pad.left_trigger, s.controller.trigger_threshold);
                    trigger_view(ui, "RT", pad.right_trigger, s.controller.trigger_threshold);
                    if !pad.connected {
                        ui.label(RichText::new("Connect a controller to see live input").size(11.5).color(TEXT_FAINT));
                    }
                });
            });
        });
    });
    ui.add_space(14.0);
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::card_heading(ui, "Key repeat", "For bindings that hold a key, like the arrow keys on the D-pad.");
        slider_row(ui, "Repeat delay", "Before a held key starts repeating", &mut s.keyboard.repeat_delay, 0.1..=1.5, " s", 2);
        widgets::divider(ui);
        slider_row(ui, "Repeat rate", "Repeats per second once it starts", &mut s.keyboard.repeat_rate, 2.0..=60.0, " /s", 0);
    });
    ui.add_space(14.0);
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::card_heading(ui, "Behavior", "When Lounger should step aside.");
        toggle_row(ui, "Start paused", "Wait for Back + Start before taking over", &mut s.behavior.start_paused);
        widgets::divider(ui);
        toggle_row(ui, "Pause in fullscreen apps", "Games keep the controller to themselves", &mut s.behavior.pause_in_fullscreen);
        widgets::divider(ui);
        toggle_row(ui, "On-screen overlay", "Show the spiral keyboard and the help sheet", &mut s.behavior.overlay_enabled);
        widgets::divider(ui);
        ui.add_space(4.0);
        ui.label(RichText::new("Fullscreen apps that stay enabled").color(TEXT));
        ui.label(
            RichText::new("Video players and browsers. Tip: press Back + Start in a paused fullscreen app to add it here.")
                .color(TEXT_FAINT)
                .size(12.0),
        );
        ui.add_space(4.0);
        list_editor(ui, "allowed", &mut s.behavior.fullscreen_allowed, &mut app.settings_page.new_allowed, "Process name");
        ui.add_space(6.0);
        widgets::divider(ui);
        ui.add_space(4.0);
        ui.label(RichText::new("Always paused in these apps").color(TEXT));
        ui.label(RichText::new("Lounger does nothing while one of these is focused.").color(TEXT_FAINT).size(12.0));
        ui.add_space(4.0);
        list_editor(ui, "disabled", &mut s.behavior.disabled_apps, &mut app.settings_page.new_disabled, "Process name");
    });
    ui.add_space(14.0);
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::card_heading(ui, "Appearance", "Previewed live. Saved with the rest of your settings.");
        widgets::setting_row(ui, "Accent color", "", |ui, _| {
            for a in [Accent::Rose, Accent::Amber, Accent::Teal, Accent::Blue, Accent::Violet] {
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, s.ui.accent == a, format!("{a:?}")));
                let c = theme::accent(a);
                let p = ui.painter();
                if s.ui.accent == a {
                    p.circle_stroke(rect.center(), 13.0, Stroke::new(2.0, c));
                    p.circle_filled(rect.center(), 9.5, c);
                    icons::paint(p, Rect::from_center_size(rect.center(), Vec2::splat(11.0)), Icon::Check, theme::on_color(c));
                } else {
                    p.circle_filled(rect.center(), if resp.hovered() { 11.0 } else { 10.0 }, c);
                }
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    s.ui.accent = a;
                }
                resp.on_hover_text(format!("{a:?}"));
            }
        });
        widgets::divider(ui);
        slider_row(ui, "Interface scale", "Make everything larger or smaller", &mut s.ui.scale, 0.8..=1.6, "×", 2);
    });

    if dirty {
        ui.add_space(70.0);
        match app.save_bar(ui.ctx(), "You have unsaved settings") {
            Some(SaveAction::Save) => {
                app.apply_settings();
            }
            Some(SaveAction::Discard) => app.settings = saved,
            None => {}
        }
    }
}
