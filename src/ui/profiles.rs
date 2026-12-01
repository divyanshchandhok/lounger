use std::path::PathBuf;

use eframe::egui::{self, CornerRadius, RichText, Stroke, Vec2};

use super::editor::Target;
use super::icons::{self, Icon};
use super::theme::{self, TEXT, TEXT_DIM, TEXT_FAINT};
use super::widgets::{self, Kind};
use super::{App, file_label};
use crate::config;
use crate::model::{Input, Mods};
use crate::profile::{Binding, Profile, default_desktop_profile};

pub struct ProfilesState {
    name: String,
    processes: String,
    copy_desktop: bool,
    import_path: String,
    confirm_delete: Option<PathBuf>,
}

impl Default for ProfilesState {
    fn default() -> Self {
        Self { name: String::new(), processes: String::new(), copy_desktop: true, import_path: String::new(), confirm_delete: None }
    }
}

impl ProfilesState {
    pub fn prefill(&mut self, process: &str) {
        self.processes = process.to_string();
        if self.name.is_empty() {
            let mut c = process.chars();
            self.name = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
        }
    }
}

fn split_processes(s: &str) -> Vec<String> {
    s.split([',', ' ', ';']).map(str::trim).filter(|p| !p.is_empty()).map(str::to_string).collect()
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    widgets::page_header(ui, "App profiles", "Bindings that switch on automatically when a matching program is focused.", |ui| {
        if widgets::button(ui, Kind::Ghost, Some(Icon::Folder), "Open folder", true).clicked() {
            let _ = open::that_detached(app.paths.profiles_dir());
        }
    });

    let profiles = config::load_app_profiles(&app.paths);
    let current_process = app.snapshot.window.as_ref().map(|w| w.process.clone());

    if profiles.is_empty() {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(6.0);
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(44.0), egui::Sense::hover());
                ui.painter().circle_filled(rect.center(), 22.0, theme::CARD_HI);
                icons::paint(ui.painter(), rect.shrink(13.0), Icon::Layers, TEXT_DIM);
                ui.add_space(4.0);
                ui.label(RichText::new("No app profiles yet").font(theme::bold(15.0)).color(TEXT));
                ui.label(
                    RichText::new("The Desktop profile is used everywhere. Create one below to change bindings for a single app.")
                        .color(TEXT_DIM),
                );
                ui.add_space(4.0);
            });
        });
        ui.add_space(14.0);
    }

    for sp in &profiles {
        let active = current_process.as_ref().is_some_and(|p| {
            sp.profile.processes.iter().any(|x| crate::window::WindowInfo { process: p.clone(), ..Default::default() }.matches(x))
        });
        let frame = theme::card().inner_margin(egui::Margin::symmetric(16, 14));
        let frame = if active { frame.stroke(Stroke::new(1.0, theme::GOOD.gamma_multiply(0.45))) } else { frame };
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, CornerRadius::same(10), theme::accent_soft_c(app.accent(), 40));
                let initial = sp.profile.title.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, initial, theme::bold(17.0), app.accent());
                ui.add_space(2.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&sp.profile.title).font(theme::bold(15.0)).color(TEXT));
                        if active {
                            widgets::pill(ui, "Focused now", theme::GOOD);
                        }
                        if !sp.issues.is_empty() {
                            let n = sp.issues.len();
                            widgets::pill(ui, &if n == 1 { "1 issue".to_string() } else { format!("{n} issues") }, theme::WARN)
                                .on_hover_text(sp.issues.iter().take(8).cloned().collect::<Vec<_>>().join("\n"));
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        if sp.profile.processes.is_empty() {
                            ui.label(RichText::new("No programs. This profile never activates.").color(theme::WARN).size(12.0));
                        }
                        for p in &sp.profile.processes {
                            widgets::keycap(ui, p);
                        }
                        ui.add_space(4.0);
                        let n = sp.profile.bindings.len();
                        ui.label(
                            RichText::new(format!("{n} binding{}  ·  {}", if n == 1 { "" } else { "s" }, file_label(&sp.path)))
                                .color(TEXT_FAINT)
                                .size(12.0),
                        );
                    });
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if app.profiles.confirm_delete.as_ref() == Some(&sp.path) {
                        if widgets::button(ui, Kind::Danger, Some(Icon::Trash), "Delete", true).clicked() {
                            match std::fs::remove_file(&sp.path) {
                                Ok(()) => {
                                    app.reload_engine();
                                    app.toast(format!("Deleted {}", sp.profile.title), theme::GOOD);
                                }
                                Err(e) => app.toast(format!("Could not delete: {e}"), theme::BAD),
                            }
                            app.profiles.confirm_delete = None;
                        }
                        if widgets::button(ui, Kind::Ghost, None, "Cancel", true).clicked() {
                            app.profiles.confirm_delete = None;
                        }
                        ui.label(RichText::new("Delete this profile?").color(TEXT_DIM));
                    } else {
                        if widgets::icon_button(ui, Icon::Trash, "Delete profile").clicked() {
                            app.profiles.confirm_delete = Some(sp.path.clone());
                        }
                        if widgets::icon_button(ui, Icon::File, "Open the .cfg file").clicked() {
                            let _ = open::that_detached(&sp.path);
                        }
                        if widgets::button(ui, Kind::Secondary, Some(Icon::Edit), "Edit bindings", true).clicked() {
                            app.open_editor(Target::App(sp.path.clone()));
                        }
                    }
                });
            });
        });
        ui.add_space(10.0);
    }
    ui.add_space(8.0);

    new_profile_card(app, ui);
    ui.add_space(14.0);
    import_card(app, ui);
}

fn new_profile_card(app: &mut App, ui: &mut egui::Ui) {
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::card_heading(ui, "New profile", "Pick the programs it should switch on for.");
        let full = ui.available_width();
        let col = ((full - 14.0) / 2.0).max(200.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            ui.vertical(|ui| {
                ui.set_width(col);
                ui.label(RichText::new("Name").size(12.5).color(TEXT_DIM));
                ui.add(widgets::text_field(&mut app.profiles.name, "e.g. Kodi", col).id_salt("new-name"));
            });
            ui.vertical(|ui| {
                ui.set_width(col);
                ui.label(RichText::new("Programs").size(12.5).color(TEXT_DIM));
                ui.add(widgets::text_field(&mut app.profiles.processes, "Process names, comma separated", col).id_salt("new-procs"));
            });
        });

        let recent: Vec<String> = app.snapshot.recent_apps.iter().take(14).cloned().collect();
        if !recent.is_empty() {
            ui.add_space(8.0);
            ui.label(RichText::new("Recently focused").size(12.0).color(TEXT_FAINT));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                let list = split_processes(&app.profiles.processes);
                for p in &recent {
                    let added = list.iter().any(|x| x.eq_ignore_ascii_case(p));
                    if chip(ui, p, added).clicked() {
                        let mut list = list.clone();
                        if added {
                            list.retain(|x| !x.eq_ignore_ascii_case(p));
                        } else {
                            list.push(p.clone());
                        }
                        app.profiles.processes = list.join(", ");
                        if app.profiles.name.is_empty() {
                            app.profiles.prefill(p);
                        }
                    }
                }
            });
        }

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.set_min_height(36.0);
            ui.label(RichText::new("Start from").size(12.5).color(TEXT_DIM));
            let items = vec![("Desktop bindings".to_string(), None), ("Empty".to_string(), None)];
            if let Some(i) = widgets::segmented(ui, &items, if app.profiles.copy_desktop { 0 } else { 1 }) {
                app.profiles.copy_desktop = i == 0;
            }
        });
        ui.add_space(12.0);
        let procs = split_processes(&app.profiles.processes);
        let ok = !app.profiles.name.trim().is_empty() && !procs.is_empty();
        if widgets::button(ui, Kind::Primary, Some(Icon::Plus), "Create profile", ok).clicked() {
            let bindings = if app.profiles.copy_desktop {
                config::load_profile(&app.paths.desktop_profile(), default_desktop_profile).profile.bindings
            } else {
                vec![Binding::new(Input::Back, "modifier back"), Binding::new(Input::RightThumb, "cmd togglehelp").with_mods(Mods::BACK)]
            };
            let profile = Profile { title: app.profiles.name.trim().to_string(), processes: procs, bindings, ..Default::default() };
            let path = app.paths.app_profile_path(&profile.title);
            match profile.save(&path) {
                Ok(()) => {
                    app.profiles.name.clear();
                    app.profiles.processes.clear();
                    app.reload_engine();
                    app.toast("Profile created", theme::GOOD);
                    app.open_editor(Target::App(path));
                }
                Err(e) => app.toast(format!("Could not create profile: {e}"), theme::BAD),
            }
        }
    });
}

/// Toggleable process chip.
fn chip(ui: &mut egui::Ui, text: &str, on: bool) -> egui::Response {
    let accent = app_accent(ui);
    let galley = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(12.5), TEXT);
    let icon_w = 16.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(galley.size().x + icon_w + 20.0, 26.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, text));
    let p = ui.painter();
    let (fill, stroke, fg) = if on {
        (theme::accent_soft_c(accent, 40), Stroke::new(1.0, theme::accent_soft_c(accent, 140)), TEXT)
    } else if resp.hovered() {
        (theme::HOVER, Stroke::new(1.0, theme::BORDER), TEXT)
    } else {
        (theme::CARD_HI, Stroke::new(1.0, theme::BORDER), TEXT_DIM)
    };
    p.rect(rect, CornerRadius::same(13), fill, stroke, egui::StrokeKind::Inside);
    icons::paint(p, icons::left_box(rect, 8.0, 11.0), if on { Icon::Check } else { Icon::Plus }, if on { accent } else { fg });
    p.galley_with_override_text_color(egui::pos2(rect.left() + 8.0 + icon_w, rect.center().y - galley.size().y / 2.0), galley, fg);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn app_accent(ui: &egui::Ui) -> egui::Color32 {
    ui.visuals().selection.stroke.color
}

fn import_card(app: &mut App, ui: &mut egui::Ui) {
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::card_heading(
            ui,
            "Import from Controller Companion",
            "Use an existing .cfg file, such as MouseModeBindings.cfg or a per-game profile.",
        );
        let path = PathBuf::from(app.profiles.import_path.trim());
        let valid = path.is_file();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::button(ui, Kind::Ghost, None, "Replace desktop", valid)
                .on_hover_text("Overwrite the Desktop profile with this file")
                .clicked()
            {
                import(app, &path, true);
            }
            if widgets::button(ui, Kind::Secondary, Some(Icon::Import), "Import as app profile", valid).clicked() {
                import(app, &path, false);
            }
            let w = ui.available_width();
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(widgets::text_field(&mut app.profiles.import_path, "/path/to/profile.cfg", w).id_salt("import-path"));
            });
        });
        if !app.profiles.import_path.trim().is_empty() && !valid {
            ui.horizontal(|ui| {
                icons::show(ui, Icon::Warning, 13.0, theme::WARN);
                ui.label(RichText::new("No file at that path").color(theme::WARN).size(12.0));
            });
        }
    });
}

fn import(app: &mut App, path: &std::path::Path, as_desktop: bool) {
    match Profile::load(path) {
        Ok((mut profile, issues)) => {
            if profile.title.trim().is_empty() {
                profile.title = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Imported").to_string();
            }
            let dest = if as_desktop { app.paths.desktop_profile() } else { app.paths.app_profile_path(&profile.title) };
            match profile.save(&dest) {
                Ok(()) => {
                    app.reload_engine();
                    let msg = if !as_desktop && profile.processes.is_empty() {
                        "Imported. Add the programs it should switch on for.".to_string()
                    } else if issues.is_empty() {
                        "Imported".to_string()
                    } else {
                        format!("Imported with {} skipped line(s)", issues.len())
                    };
                    app.toast(msg, if issues.is_empty() { theme::GOOD } else { theme::WARN });
                    app.profiles.import_path.clear();
                    app.open_editor(if as_desktop { Target::Desktop } else { Target::App(dest) });
                }
                Err(e) => app.toast(format!("Import failed: {e}"), theme::BAD),
            }
        }
        Err(e) => app.toast(format!("Could not read file: {e}"), theme::BAD),
    }
}
