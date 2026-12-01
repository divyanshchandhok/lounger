use std::path::PathBuf;

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Sense, Stroke, Vec2};

use super::icons::{self, Icon};
use super::theme::{self, CARD_HI, TEXT, TEXT_DIM, TEXT_FAINT};
use super::widgets::{self, Kind};
use super::{App, SaveAction};
use crate::bindings::validate;
use crate::config::{self, Paths};
use crate::model::{Input, InputKind, Mods};
use crate::profile::{PRESETS, Profile, default_desktop_profile, default_keyboard_profile, preset_title};

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Desktop,
    Keyboard,
    App(PathBuf),
}

pub struct EditorState {
    target: Target,
    path: PathBuf,
    profile: Profile,
    saved: Profile,
    layer: Mods,
    selected: Option<Input>,
    draft_for: Option<(Input, Mods)>,
    draft_cmd: String,
    draft_title: String,
    draft_program: String,
}

const LAYERS: [Mods; 5] = [Mods::NONE, Mods::BACK, Mods::ALT1, Mods::ALT2, Mods::ALT3];

const GROUPS: [(&str, &[Input]); 5] = [
    ("Face buttons", &[Input::A, Input::B, Input::X, Input::Y]),
    ("D-pad", &[Input::DPadUp, Input::DPadDown, Input::DPadLeft, Input::DPadRight]),
    ("Shoulders & triggers", &[Input::LeftShoulder, Input::RightShoulder, Input::LeftTrigger, Input::RightTrigger]),
    ("Sticks", &[Input::LeftStick, Input::RightStick, Input::LeftThumb, Input::RightThumb]),
    ("Center", &[Input::Back, Input::Start, Input::Guide]),
];

impl EditorState {
    pub fn new(paths: &Paths) -> Self {
        let mut s = Self {
            target: Target::Desktop,
            path: paths.desktop_profile(),
            profile: Profile::default(),
            saved: Profile::default(),
            layer: Mods::NONE,
            selected: Some(Input::A),
            draft_for: None,
            draft_cmd: String::new(),
            draft_title: String::new(),
            draft_program: String::new(),
        };
        s.open(paths, Target::Desktop);
        s
    }

    pub fn open(&mut self, paths: &Paths, target: Target) {
        let (path, fallback): (PathBuf, fn() -> Profile) = match &target {
            Target::Desktop => (paths.desktop_profile(), default_desktop_profile),
            Target::Keyboard => (paths.keyboard_profile(), default_keyboard_profile),
            Target::App(p) => (p.clone(), Profile::default),
        };
        let sp = config::load_profile(&path, fallback);
        self.profile = sp.profile.clone();
        self.saved = sp.profile;
        self.path = path;
        self.target = target;
        self.draft_for = None;
    }

    pub fn select(&mut self, input: Input) {
        self.selected = Some(input);
        self.draft_for = None;
    }

    /// What `input` does on `layer` of the Desktop profile, if the editor has it open.
    pub fn describe(&self, input: Input, layer: Mods) -> Option<String> {
        if self.target != Target::Desktop {
            return None;
        }
        self.profile.get(input, layer).map(|b| b.display())
    }

    /// True when `target` is the profile currently being edited.
    pub fn is_open(&self, target: &Target) -> bool {
        &self.target == target
    }

    pub fn dirty(&self) -> bool {
        // Order in the file doesn't matter, only the bindings themselves.
        let sorted = |p: &Profile| {
            let mut p = p.clone();
            p.sort();
            p
        };
        sorted(&self.profile) != sorted(&self.saved)
    }

    fn target_label(&self) -> String {
        match &self.target {
            Target::Desktop => "Desktop (default)".into(),
            Target::Keyboard => "On-screen keyboard".into(),
            Target::App(_) => {
                if self.profile.title.is_empty() {
                    "Untitled app".into()
                } else {
                    self.profile.title.clone()
                }
            }
        }
    }

    fn save(&mut self) -> Result<(), String> {
        self.profile.sort();
        self.profile.save(&self.path).map_err(|e| e.to_string())?;
        self.saved = self.profile.clone();
        Ok(())
    }

    fn revert(&mut self) {
        self.profile = self.saved.clone();
        self.draft_for = None;
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let dirty = app.editor.dirty();
    let reset_target = !matches!(app.editor.target, Target::App(_));
    widgets::page_header(ui, "Bindings", "Choose what every button, stick and trigger does.", |ui| {
        if reset_target
            && widgets::button(ui, Kind::Ghost, Some(Icon::Undo), "Reset to defaults", true)
                .on_hover_text("Replace this profile with the built-in defaults. Nothing is saved until you press Save.")
                .clicked()
        {
            let fresh = if app.editor.target == Target::Keyboard { default_keyboard_profile() } else { default_desktop_profile() };
            app.editor.profile.bindings = fresh.bindings;
            app.editor.draft_for = None;
        }
    });

    // Toolbar: profile picker and layer tabs (on two rows when narrow).
    let narrow = ui.available_width() < 720.0;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Profile").color(TEXT_DIM));
        let mut switch_to: Option<Target> = None;
        let combo = egui::ComboBox::from_id_salt("profile-picker")
            .width(230.0)
            .height(400.0)
            .selected_text(RichText::new(app.editor.target_label()).color(TEXT))
            .show_ui(ui, |ui| {
                ui.set_min_width(230.0);
                if ui.selectable_label(app.editor.target == Target::Desktop, "Desktop (default)").clicked() {
                    switch_to = Some(Target::Desktop);
                }
                if ui.selectable_label(app.editor.target == Target::Keyboard, "On-screen keyboard").clicked() {
                    switch_to = Some(Target::Keyboard);
                }
                let apps = config::load_app_profiles(&app.paths);
                if !apps.is_empty() {
                    ui.separator();
                    widgets::group_label(ui, "App profiles");
                }
                for sp in apps {
                    let t = Target::App(sp.path.clone());
                    if ui.selectable_label(app.editor.target == t, &sp.profile.title).clicked() {
                        switch_to = Some(t);
                    }
                }
            });
        combo.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Profile"));
        if let Some(t) = switch_to {
            if dirty && t != app.editor.target {
                app.toast("Save or discard your changes before switching profiles", theme::WARN);
            } else {
                app.editor.open(&app.paths, t);
            }
        }

        if !narrow {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| layer_tabs(app, ui));
        }
    });
    if narrow {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.set_min_height(36.0);
            ui.label(RichText::new("Layer").color(TEXT_DIM));
            let items: Vec<(String, Option<usize>)> =
                LAYERS.iter().map(|l| (l.label(), Some(app.editor.profile.bindings.iter().filter(|b| b.mods == *l).count()))).collect();
            let selected = LAYERS.iter().position(|l| *l == app.editor.layer).unwrap_or(0);
            if let Some(i) = widgets::segmented(ui, &items, selected) {
                app.editor.layer = LAYERS[i];
                app.editor.draft_for = None;
            }
        });
    }
    if matches!(app.editor.target, Target::App(_)) {
        ui.add_space(6.0);
        programs_row(app, ui);
    }
    if !app.editor.layer.is_none() {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            icons::show(ui, Icon::Info, 13.0, TEXT_FAINT);
            ui.label(
                RichText::new(format!(
                    "These bindings apply while {} is held. Empty slots fall back to the Base layer.",
                    app.editor.layer.label()
                ))
                .size(12.0)
                .color(TEXT_FAINT),
            );
        });
    }
    ui.add_space(14.0);

    let height = ui.available_height();
    let bottom_pad = if dirty { 84.0 } else { 26.0 };
    if narrow {
        // One scrolling column: controller, editor, then the list.
        egui::ScrollArea::vertical().id_salt("editor-single").auto_shrink([false, false]).show(ui, |ui| {
            let w = ui.available_width();
            controller_card(app, ui, w);
            ui.add_space(14.0);
            edit_panel(app, ui, w);
            ui.add_space(14.0);
            bindings_list(app, ui, w);
            ui.add_space(bottom_pad);
        });
    } else {
        // Two independently scrolling columns.
        let total = ui.available_width();
        let gap = 14.0;
        let left_w = (total * 0.48).clamp(340.0, 520.0);
        let right_w = total - left_w - gap;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.allocate_ui_with_layout(Vec2::new(left_w, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::ScrollArea::vertical().id_salt("editor-left").auto_shrink([false, false]).show(ui, |ui| {
                    controller_card(app, ui, left_w);
                    ui.add_space(14.0);
                    edit_panel(app, ui, left_w);
                    ui.add_space(bottom_pad);
                });
            });
            ui.allocate_ui_with_layout(Vec2::new(right_w, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::ScrollArea::vertical().id_salt("editor-right").auto_shrink([false, false]).show(ui, |ui| {
                    bindings_list(app, ui, right_w);
                    ui.add_space(bottom_pad);
                });
            });
        });
    }

    if dirty {
        let text = format!("Unsaved changes to {}", app.editor.target_label());
        match app.save_bar(ui.ctx(), &text) {
            Some(SaveAction::Save) => match app.editor.save() {
                Ok(()) => {
                    app.reload_engine();
                    app.toast("Profile saved", theme::GOOD);
                }
                Err(e) => app.toast(format!("Could not save: {e}"), theme::BAD),
            },
            Some(SaveAction::Discard) => app.editor.revert(),
            None => {}
        }
    }
}

fn controller_card(app: &mut App, ui: &mut egui::Ui, width: f32) {
    theme::card().show(ui, |ui| {
        let w = width - 38.0;
        ui.set_width(w);
        let pad = app.snapshot.pad;
        let mods = app.snapshot.mods;
        let editor = &app.editor;
        let layer = editor.layer;
        let describe = |i: Input| editor.profile.get(i, layer).map(|b| b.display()).unwrap_or_else(|| "Not bound".into());
        let clicked = ui.vertical_centered(|ui| widgets::gamepad(ui, &pad, mods, app.editor.selected, w.min(460.0), &describe)).inner;
        if let Some(i) = clicked {
            app.editor.select(i);
        }
    });
}

fn bindings_list(app: &mut App, ui: &mut egui::Ui, width: f32) {
    theme::card().inner_margin(Margin::symmetric(10, 14)).show(ui, |ui| {
        ui.set_width(width - 22.0);
        for (gi, (name, inputs)) in GROUPS.iter().enumerate() {
            if gi > 0 {
                ui.add_space(8.0);
            }
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                widgets::group_label(ui, name);
            });
            ui.add_space(2.0);
            for input in inputs.iter() {
                binding_row(app, ui, *input);
            }
        }
    });
}

/// The programs an app profile switches on for, editable in place.
fn programs_row(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        ui.set_min_height(30.0);
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(RichText::new("Programs").color(TEXT_DIM));
        ui.add_space(4.0);
        let mut remove = None;
        for (i, p) in app.editor.profile.processes.iter().enumerate() {
            if widgets::removable_chip(ui, p).clicked() {
                remove = Some(i);
            }
        }
        if let Some(i) = remove {
            app.editor.profile.processes.remove(i);
        }
        if app.editor.profile.processes.is_empty() {
            ui.label(RichText::new("None yet, so this profile never switches on").color(theme::WARN).size(12.5));
        }
        let resp = ui.add(
            widgets::text_field(&mut app.editor.draft_program, "Add a program", 150.0)
                .margin(Margin::symmetric(8, 4))
                .id_salt("add-program"),
        );
        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let name = app.editor.draft_program.trim().to_string();
        if (widgets::icon_button(ui, Icon::Plus, "Add program").clicked() || enter) && !name.is_empty() {
            if !app.editor.profile.processes.iter().any(|x| x.eq_ignore_ascii_case(&name)) {
                app.editor.profile.processes.push(name);
            }
            app.editor.draft_program.clear();
            if enter {
                resp.request_focus();
            }
        }
    });
}

/// Layer tabs for a right-to-left toolbar, so they are added in reverse.
fn layer_tabs(app: &mut App, ui: &mut egui::Ui) {
    let items: Vec<(String, Option<usize>)> =
        LAYERS.iter().map(|l| (l.label(), Some(app.editor.profile.bindings.iter().filter(|b| b.mods == *l).count()))).rev().collect();
    let selected = LAYERS.len() - 1 - LAYERS.iter().position(|l| *l == app.editor.layer).unwrap_or(0);
    if let Some(i) = widgets::segmented(ui, &items, selected) {
        app.editor.layer = LAYERS[LAYERS.len() - 1 - i];
        app.editor.draft_for = None;
    }
    ui.label(RichText::new("Layer").color(TEXT_DIM));
}

fn binding_row(app: &mut App, ui: &mut egui::Ui, input: Input) {
    let accent = app.accent();
    let layer = app.editor.layer;
    let binding = app.editor.profile.get(input, layer).cloned();
    let selected = app.editor.selected == Some(input);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, input.label()));
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, CornerRadius::same(8), theme::accent_soft_c(accent, 30));
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(8), Color32::from_white_alpha(6));
    }
    let short = input.short();
    let badge_font = theme::bold(11.0);
    let badge_w = (p.layout_no_wrap(short.to_string(), badge_font.clone(), TEXT).size().x + 12.0).max(30.0);
    let badge = egui::Rect::from_min_size(rect.left_center() + Vec2::new(8.0, -11.0), Vec2::new(badge_w, 22.0));
    p.rect_filled(badge, CornerRadius::same(6), if selected { theme::accent_soft_c(accent, 60) } else { CARD_HI });
    p.text(badge.center(), egui::Align2::CENTER_CENTER, short, badge_font, if selected { TEXT } else { TEXT_DIM });
    let label_x = rect.left() + 8.0 + 46.0;
    p.text(egui::pos2(label_x, rect.center().y), egui::Align2::LEFT_CENTER, input.label(), egui::FontId::proportional(13.5), TEXT);
    let (action, color, font) = match &binding {
        Some(b) => (b.display(), TEXT_DIM, egui::FontId::proportional(13.0)),
        None if layer.is_none() => ("Not bound".to_string(), TEXT_FAINT, egui::FontId::proportional(13.0)),
        None => ("Base layer".to_string(), TEXT_FAINT, egui::FontId::proportional(13.0)),
    };
    // Keep the action from running into the input name.
    let label_w = p.layout_no_wrap(input.label().to_string(), egui::FontId::proportional(13.5), TEXT).size().x;
    let max_w = (rect.right() - 12.0) - (label_x + label_w + 16.0);
    let galley = one_line(ui, action, font, color, max_w.max(24.0));
    let p = ui.painter();
    p.galley(egui::pos2(rect.right() - 12.0 - galley.size().x, rect.center().y - galley.size().y / 2.0), galley, color);
    if resp.clicked() {
        app.editor.select(input);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

/// Lay out `text` on one line, ending in "…" if it doesn't fit in `max_w`.
fn one_line(ui: &egui::Ui, text: String, font: egui::FontId, color: Color32, max_w: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text, font, color);
    job.wrap = egui::text::TextWrapping { max_width: max_w, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    ui.painter().layout_job(job)
}

fn edit_panel(app: &mut App, ui: &mut egui::Ui, width: f32) {
    let Some(input) = app.editor.selected else { return };
    let layer = app.editor.layer;
    let kind = input.kind();
    if app.editor.draft_for != Some((input, layer)) {
        let b = app.editor.profile.get(input, layer);
        app.editor.draft_cmd = b.map(|b| b.command.clone()).unwrap_or_default();
        app.editor.draft_title = b.map(|b| b.title.clone()).unwrap_or_default();
        app.editor.draft_for = Some((input, layer));
    }
    let field_w = width - 38.0;

    theme::card().show(ui, |ui| {
        ui.set_width(field_w);
        ui.horizontal(|ui| {
            ui.label(RichText::new(input.label()).font(theme::bold(17.0)).color(TEXT));
            let k = match kind {
                InputKind::Button => "Button",
                InputKind::Stick => "Stick",
                InputKind::Trigger => "Trigger",
            };
            widgets::tag(ui, k, TEXT_DIM);
            if !layer.is_none() {
                widgets::tag(ui, &format!("{} layer", layer.label()), app.accent());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let bound = app.editor.profile.get(input, layer).is_some();
                if widgets::button(ui, Kind::Ghost, Some(Icon::Trash), "Clear", bound).on_hover_text("Remove this binding").clicked() {
                    app.editor.profile.set(input, layer, None);
                    app.editor.draft_for = None;
                }
            });
        });
        ui.add_space(10.0);

        // Preset picker.
        let current_title = preset_title(&app.editor.draft_cmd).unwrap_or(if app.editor.draft_cmd.is_empty() {
            "Choose an action…"
        } else {
            "Custom command"
        });
        field_label(ui, "Action");
        let mut picked: Option<&'static str> = None;
        let combo = egui::ComboBox::from_id_salt(("preset", input, layer.0))
            .width(field_w)
            .selected_text(RichText::new(current_title).color(TEXT))
            .height(420.0)
            .show_ui(ui, |ui| {
                ui.set_min_width(field_w - 12.0);
                let mut category = "";
                for preset in PRESETS.iter().filter(|p| p.kinds.contains(&kind)) {
                    if preset.category != category {
                        if !category.is_empty() {
                            ui.add_space(4.0);
                        }
                        category = preset.category;
                        widgets::group_label(ui, category);
                    }
                    if ui.selectable_label(current_title == preset.title, preset.title).clicked() {
                        picked = Some(preset.command);
                    }
                }
            });
        combo.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Action"));
        if let Some(cmd) = picked {
            app.editor.draft_cmd = cmd.to_string();
            app.editor.draft_title.clear();
            app.editor.profile.set(input, layer, Some((cmd.to_string(), String::new())));
        }
        ui.add_space(8.0);

        field_label(ui, "Command");
        let cmd_resp = ui.add(
            widgets::text_field(&mut app.editor.draft_cmd, "e.g. key LControlKey+C", field_w)
                .font(egui::TextStyle::Monospace)
                .id_salt("cmd-field"),
        );
        let validation = if app.editor.draft_cmd.trim().is_empty() { None } else { Some(validate(kind, &app.editor.draft_cmd)) };
        match &validation {
            Some(Err(e)) => {
                ui.horizontal(|ui| {
                    icons::show(ui, Icon::Error, 13.0, theme::BAD);
                    ui.label(RichText::new(e).color(theme::BAD).size(12.0));
                });
            }
            Some(Ok(())) if preset_title(&app.editor.draft_cmd).is_none() => {
                ui.horizontal(|ui| {
                    icons::show(ui, Icon::Check, 13.0, theme::GOOD);
                    ui.label(RichText::new("Valid command").color(theme::GOOD).size(12.0));
                });
            }
            _ => {}
        }
        ui.add_space(4.0);
        field_label(ui, "Label (optional)");
        let title_resp =
            ui.add(widgets::text_field(&mut app.editor.draft_title, "Shown in the help overlay", field_w).id_salt("title-field"));

        // Typed edits apply as soon as they are valid.
        if (cmd_resp.changed() || title_resp.changed()) && matches!(validation, Some(Ok(()))) {
            let cmd = app.editor.draft_cmd.trim().to_string();
            let title = app.editor.draft_title.trim().to_string();
            let current = app.editor.profile.get(input, layer).map(|b| (b.command.clone(), b.title.clone()));
            if current.as_ref() != Some(&(cmd.clone(), title.clone())) {
                app.editor.profile.set(input, layer, Some((cmd, title)));
            }
        }

        ui.add_space(10.0);
        command_reference(ui, app.accent());
    });
}

fn field_label(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(12.5).color(TEXT_DIM));
}

fn command_reference(ui: &mut egui::Ui, accent: Color32) {
    let id = ui.make_persistent_id("cmdref");
    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
    let open = state.is_open();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::DisclosureTriangle, true, "Command reference"));
    if resp.clicked() {
        state.toggle(ui);
    }
    let c = if resp.hovered() { TEXT } else { TEXT_DIM };
    let chevron = egui::Rect::from_center_size(rect.left_center() + Vec2::new(7.0, 0.0), Vec2::splat(13.0));
    if open {
        // Rotate the chevron by drawing it pointing down.
        let pts = [
            chevron.left_top() + Vec2::new(2.0, 4.0),
            chevron.center_bottom() - Vec2::new(0.0, 3.0),
            chevron.right_top() + Vec2::new(-2.0, 4.0),
        ];
        ui.painter().line(pts.to_vec(), Stroke::new(1.5, c));
    } else {
        icons::paint(ui.painter(), chevron, Icon::ChevronRight, c);
    }
    ui.painter().text(
        rect.left_center() + Vec2::new(22.0, 0.0),
        egui::Align2::LEFT_CENTER,
        "Command reference",
        egui::FontId::proportional(13.0),
        c,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    state.show_body_unindented(ui, |ui| {
        widgets::inset_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (cmd, what) in [
                ("key <Key>[+<Key>…] [norepeat]", "Hold keys; repeats while held unless norepeat"),
                ("key <Up> <Down> <Left> <Right>", "Stick → four keys (optional threshold, norepeat)"),
                ("str \"text\"", "Type text"),
                ("mouse left|right|middle|xbutton1|xbutton2", "Mouse buttons"),
                ("mouse scroll up|down", "Wheel steps"),
                ("mouse movement [inverted] | mouse scroll", "Stick → cursor / wheel"),
                ("mouse scaler <factor>", "Trigger → slow/fast cursor"),
                ("modifier back|alt1…alt7", "Hold to activate a layer"),
                ("cmd keyCombo <Key> <Key>…", "Tap a shortcut once"),
                ("cmd process <program|url> [args]", "Launch something"),
                ("virtualkeyboard show|hide|select|shift|altgr|language|move", "On-screen keyboard"),
                ("cmd togglehelp", "Show the binding cheat sheet"),
                ("null", "Do nothing"),
            ] {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(RichText::new(cmd).monospace().size(12.0).color(accent));
                ui.label(RichText::new(what).color(TEXT_DIM).size(12.0));
                ui.add_space(5.0);
            }
            ui.add_space(2.0);
            ui.label(
                RichText::new(
                    "Key names: A–Z, D0–D9, F1–F24, Enter, Escape, Back, Tab, Space, Up/Down/Left/Right, Home, End, PageUp, PageDown, Insert, \
                     Delete, LControlKey, LShiftKey, LMenu (Alt), RMenu (AltGr), LWin, Apps, OemPeriod, OemMinus, Oemplus, MediaPlayPause, \
                     VolumeUp… Friendly aliases like ctrl, alt, shift and super also work.",
                )
                .color(TEXT_FAINT)
                .size(11.5),
            );
        });
    });
}
