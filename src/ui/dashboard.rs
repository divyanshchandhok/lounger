use eframe::egui::{self, CornerRadius, RichText, Stroke, Vec2};

use super::icons::{self, Icon};
use super::theme::{self, TEXT, TEXT_DIM, TEXT_FAINT};
use super::widgets::{self, Kind, Severity};
use super::{App, Page, mode_label};
use crate::engine::{Command, Mode, PauseReason};
use crate::model::{Input, Mods};

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let s = app.snapshot.clone();
    widgets::page_header(ui, "Dashboard", "Live controller state and what Lounger is doing right now.", |_| {});

    // Problems first: they explain why nothing happens.
    if let Some(err) = &s.output_error {
        widgets::alert(ui, Severity::Error, "Mouse and keyboard output is unavailable", std::slice::from_ref(err));
    }
    if let Some(err) = &s.input_error {
        widgets::alert(ui, Severity::Error, "Controller input is unavailable", std::slice::from_ref(err));
    }
    if let Some(err) = &s.overlay_error {
        widgets::alert(ui, Severity::Warning, "The on-screen keyboard overlay could not start", std::slice::from_ref(err));
    }
    if !s.profile_errors.is_empty() {
        let n = s.profile_errors.len();
        let mut lines: Vec<String> = s.profile_errors.iter().take(6).cloned().collect();
        if n > 6 {
            lines.push(format!("…and {} more", n - 6));
        }
        let title = if n == 1 { "1 profile line was skipped".to_string() } else { format!("{n} profile lines were skipped") };
        widgets::alert(ui, Severity::Warning, &title, &lines);
    }

    status_card(app, ui);
    ui.add_space(14.0);

    let total = ui.available_width();
    let wide = total > 780.0;
    let gap = 14.0;
    let side_width = if wide { (total * 0.36).clamp(300.0, 380.0) } else { total };
    let pad_width = if wide { total - side_width - gap } else { total };

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.vertical(|ui| {
            ui.set_width(pad_width);
            controller_card(app, ui, pad_width);
        });
        if wide {
            ui.vertical(|ui| {
                ui.set_width(side_width);
                side_cards(app, ui);
            });
        }
    });
    if !wide {
        ui.add_space(14.0);
        side_cards(app, ui);
    }
}

fn status_card(app: &mut App, ui: &mut egui::Ui) {
    let s = app.snapshot.clone();
    let (text, color) = mode_label(&s.mode);
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(48.0), egui::Sense::hover());
            let t = ui.input(|i| i.time) as f32;
            let pulse = if s.mode.is_active() { 0.5 + 0.5 * (t * 2.0).sin() } else { 0.0 };
            let p = ui.painter();
            p.circle_filled(rect.center(), 24.0, color.gamma_multiply(0.10 + 0.06 * pulse));
            p.circle_filled(rect.center(), 15.0, color.gamma_multiply(0.22));
            let icon = match &s.mode {
                Mode::NoController => Icon::Gamepad,
                Mode::Paused(_) => Icon::Pause,
                Mode::Keyboard => Icon::Keyboard,
                Mode::Starting => Icon::Bolt,
                _ => Icon::Check,
            };
            icons::paint(p, egui::Rect::from_center_size(rect.center(), Vec2::splat(15.0)), icon, color);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let paused = matches!(s.mode, Mode::Paused(PauseReason::Manual));
                let (icon, label) = if paused { (Icon::Play, "Resume") } else { (Icon::Pause, "Pause") };
                if widgets::primary_button(ui, Some(icon), label).clicked() {
                    app.engine.send(Command::SetPaused(!paused));
                }
                let kb = if s.keyboard_visible { "Hide keyboard" } else { "Show keyboard" };
                if widgets::button(ui, Kind::Secondary, Some(Icon::Keyboard), kb, true).clicked() {
                    app.engine.send(Command::ShowKeyboard(!s.keyboard_visible));
                }
                ui.add_space(4.0);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.add_space(3.0);
                    ui.label(RichText::new(text).font(theme::bold(18.0)).color(TEXT));
                    let detail = match &s.mode {
                        Mode::NoController => {
                            "Plug in or pair a controller. Xbox, PlayStation, Switch Pro and most generic pads work.".to_string()
                        }
                        Mode::Paused(PauseReason::Manual) => "Hold Back and press Start on the controller, or press Resume.".to_string(),
                        Mode::Paused(PauseReason::Fullscreen(_)) => {
                            "A fullscreen app is focused. Press Back + Start to keep Lounger on in it.".to_string()
                        }
                        Mode::Paused(PauseReason::DisabledApp(_)) => "This app is on your always-paused list in Settings.".to_string(),
                        Mode::Keyboard => "Circle the left stick to pick a key, then press A to type it.".to_string(),
                        Mode::App(_) | Mode::Desktop => {
                            let pads: Vec<String> = s
                                .pads
                                .iter()
                                .map(|p| match p.battery {
                                    Some(b) => format!("{} · {b}% battery", p.name),
                                    None => p.name.clone(),
                                })
                                .collect();
                            pads.join("   ")
                        }
                        Mode::Starting => "Looking for controllers…".to_string(),
                    };
                    ui.add(egui::Label::new(RichText::new(detail).color(TEXT_DIM)).wrap());
                });
            });
        });
    });
}

fn controller_card(app: &mut App, ui: &mut egui::Ui, width: f32) {
    let s = app.snapshot.clone();
    theme::card().show(ui, |ui| {
        let inner = width - 38.0;
        ui.set_width(inner);
        ui.horizontal(|ui| {
            widgets::card_title(ui, "Controller");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if s.pad.connected {
                    widgets::pill(ui, "connected", theme::GOOD);
                } else {
                    widgets::pill(ui, "not connected", TEXT_FAINT);
                }
            });
        });
        ui.add_space(8.0);
        let pad_w = inner.min(560.0);
        let editor = &app.editor;
        let describe = |i: Input| match editor.describe(i, Mods::NONE) {
            Some(action) => format!("{action}\nClick to change"),
            None => "Click to change".to_string(),
        };
        let clicked = ui.vertical_centered(|ui| widgets::gamepad(ui, &s.pad, s.mods, None, pad_w, &describe)).inner;
        if let Some(input) = clicked {
            app.editor.select(input);
            app.page = Page::Bindings;
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            icons::show(ui, Icon::Info, 13.0, TEXT_FAINT);
            ui.label(RichText::new("Click any control to change what it does.").size(12.0).color(TEXT_FAINT));
        });
    });
}

fn side_cards(app: &mut App, ui: &mut egui::Ui) {
    let s = app.snapshot.clone();
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::card_title(ui, "Focused app");
        ui.add_space(4.0);
        match &s.window {
            Some(w) => {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, CornerRadius::same(9), theme::CARD_HI);
                    ui.painter().rect_stroke(rect, CornerRadius::same(9), Stroke::new(1.0, theme::BORDER), egui::StrokeKind::Inside);
                    icons::paint(ui.painter(), rect.shrink(10.0), Icon::Window, TEXT_DIM);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.add(egui::Label::new(RichText::new(w.display_name()).font(theme::bold(14.5)).color(TEXT)).truncate());
                        if !w.title.is_empty() {
                            ui.add(egui::Label::new(RichText::new(&w.title).color(TEXT_FAINT).size(12.0)).truncate());
                        }
                    });
                });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    let profile = match &s.mode {
                        Mode::App(name) => name.clone(),
                        _ => "Desktop".into(),
                    };
                    widgets::pill(ui, &format!("Profile: {profile}"), app.accent());
                    if w.fullscreen {
                        widgets::pill(ui, "Fullscreen", theme::WARN);
                    }
                });
                if !matches!(s.mode, Mode::App(_)) {
                    ui.add_space(6.0);
                    if widgets::button(ui, Kind::Secondary, Some(Icon::Plus), "Create profile for this app", true).clicked() {
                        app.profiles.prefill(&w.process);
                        app.page = Page::Profiles;
                    }
                }
            }
            None => {
                let why = if s.window_backend.is_none() {
                    "Your desktop does not report the focused window, so app profiles are off. \
                     Supported: Windows, macOS, Hyprland, Sway, KDE (with kdotool) and X11."
                } else {
                    "No window is focused."
                };
                ui.label(RichText::new(why).color(TEXT_DIM));
            }
        }
    });
    ui.add_space(14.0);
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::card_title(ui, "Shortcuts");
        ui.add_space(2.0);
        let items: [(&[&str], &str); 6] = [
            (&["Back", "Start"], "Pause / resume"),
            (&["LS"], "On-screen keyboard"),
            (&["Back", "RS"], "Help overlay"),
            (&["Back", "B"], "Escape"),
            (&["Back", "RB"], "Switch windows"),
            (&["Back", "LT"], "Precision cursor"),
        ];
        for (i, (keys, what)) in items.iter().enumerate() {
            if i > 0 {
                ui.add_space(2.0);
            }
            ui.horizontal(|ui| {
                ui.set_min_height(26.0);
                ui.label(RichText::new(*what).color(TEXT_DIM));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Right-to-left, so lay the chord out reversed.
                    let rev: Vec<&str> = keys.iter().rev().copied().collect();
                    widgets::chord(ui, &rev);
                });
            });
        }
    });
}
