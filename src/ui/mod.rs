mod dashboard;
mod editor;
pub mod icons;
pub mod overlay_app;
#[cfg(test)]
mod preview;
mod profiles;
mod settings;
pub mod theme;
pub mod widgets;

use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};

use crate::config::{self, Paths, Settings};
use crate::engine::{Command, EngineHandle, Mode, PauseReason, Snapshot};
use crate::window::SharedWindow;
use icons::Icon;
use theme::{BORDER, SIDEBAR, TEXT, TEXT_DIM, TEXT_FAINT};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Dashboard,
    Bindings,
    Profiles,
    Settings,
    About,
}

pub struct App {
    paths: Paths,
    settings: Settings,
    /// What `settings.toml` held when last read or written by the UI.
    saved_settings: Settings,
    settings_mtime: Option<std::time::SystemTime>,
    last_settings_check: Instant,
    engine: EngineHandle,
    _window: SharedWindow,
    page: Page,
    editor: editor::EditorState,
    profiles: profiles::ProfilesState,
    settings_page: settings::SettingsState,
    toast: Option<(String, Instant, Color32)>,
    snapshot: Snapshot,
    last_theme: Option<(config::Accent, f32)>,
    content_rect: egui::Rect,
}

impl Page {
    pub fn from_name(name: &str) -> Option<Page> {
        Some(match name.to_ascii_lowercase().as_str() {
            "dashboard" => Page::Dashboard,
            "bindings" => Page::Bindings,
            "profiles" => Page::Profiles,
            "settings" => Page::Settings,
            "about" => Page::About,
            _ => return None,
        })
    }
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, paths: Paths, engine: EngineHandle, window: SharedWindow, page: Page) -> Self {
        let settings = config::load_settings(&paths);
        theme::install_fonts(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx, settings.ui.accent, settings.ui.scale);
        Self {
            saved_settings: settings.clone(),
            settings_mtime: settings_mtime(&paths),
            last_settings_check: Instant::now(),
            editor: editor::EditorState::new(&paths),
            profiles: profiles::ProfilesState::default(),
            settings_page: settings::SettingsState::default(),
            paths,
            settings,
            engine,
            _window: window,
            page,
            toast: None,
            snapshot: Snapshot::default(),
            last_theme: None,
            content_rect: egui::Rect::NOTHING,
        }
    }

    pub fn accent(&self) -> Color32 {
        theme::accent(self.settings.ui.accent)
    }

    pub fn toast(&mut self, text: impl Into<String>, color: Color32) {
        self.toast = Some((text.into(), Instant::now(), color));
    }

    /// Persist settings and ask the engine to reload everything.
    pub fn apply_settings(&mut self) -> bool {
        match config::save_settings(&self.paths, &self.settings) {
            Ok(()) => {
                self.saved_settings = self.settings.clone();
                self.settings_mtime = settings_mtime(&self.paths);
                self.engine.send(Command::Reload);
                self.toast("Settings saved", theme::GOOD);
                true
            }
            Err(e) => {
                self.toast(format!("Could not save settings: {e}"), theme::BAD);
                false
            }
        }
    }

    pub fn reload_engine(&self) {
        self.engine.send(Command::Reload);
    }

    pub fn open_editor(&mut self, target: editor::Target) {
        self.page = Page::Bindings;
        if self.editor.dirty() && !self.editor.is_open(&target) {
            self.toast("Save or discard your binding changes before opening another profile", theme::WARN);
            return;
        }
        self.editor.open(&self.paths, target);
    }

    /// Pick up changes the engine (or the user, by hand) made to `settings.toml`.
    /// Unsaved edits in the Settings page are kept.
    fn sync_settings_from_disk(&mut self) {
        if self.last_settings_check.elapsed() < Duration::from_millis(500) {
            return;
        }
        self.last_settings_check = Instant::now();
        let mtime = settings_mtime(&self.paths);
        if mtime == self.settings_mtime {
            return;
        }
        self.settings_mtime = mtime;
        let disk = config::load_settings(&self.paths);
        if self.settings == self.saved_settings {
            self.settings = disk.clone();
        }
        self.saved_settings = disk;
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let accent = self.accent();
        ui.add_space(20.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), egui::Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::same(10), accent);
            icons::paint(p, rect.shrink(8.0), Icon::Gamepad, theme::on_color(accent));
            ui.add_space(2.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add_space(1.0);
                ui.label(RichText::new("Lounger").font(theme::bold(16.0)).color(TEXT));
                ui.label(RichText::new("Controller as mouse & keys").size(11.5).color(TEXT_FAINT));
            });
        });
        ui.add_space(24.0);

        for (page, icon, label) in [
            (Page::Dashboard, Icon::Home, "Dashboard"),
            (Page::Bindings, Icon::Gamepad, "Bindings"),
            (Page::Profiles, Icon::Layers, "App profiles"),
            (Page::Settings, Icon::Sliders, "Settings"),
            (Page::About, Icon::Info, "About"),
        ] {
            let selected = self.page == page;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.0), egui::Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, selected, label));
            let p = ui.painter();
            if selected {
                p.rect_filled(rect, CornerRadius::same(8), theme::accent_soft(self.settings.ui.accent, 30));
            } else if resp.hovered() {
                p.rect_filled(rect, CornerRadius::same(8), Color32::from_white_alpha(7));
            }
            let fg = if selected {
                TEXT
            } else if resp.hovered() {
                theme::lighten(TEXT_DIM, 0.3)
            } else {
                TEXT_DIM
            };
            icons::paint(p, icons::left_box(rect, 12.0, 16.0), icon, if selected { accent } else { fg });
            let font = if selected { theme::bold(13.5) } else { egui::FontId::proportional(13.5) };
            p.text(rect.left_center() + Vec2::new(40.0, 0.0), egui::Align2::LEFT_CENTER, label, font, fg);
            if resp.clicked() {
                self.page = page;
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            ui.add_space(2.0);
        }

        // Status block pinned to the bottom.
        let remaining = ui.available_height();
        ui.add_space((remaining - 132.0).max(10.0));
        egui::Frame::new()
            .fill(theme::CARD)
            .stroke(Stroke::new(1.0, BORDER))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 4.0;
                let (text, color) = mode_label(&self.snapshot.mode);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 4.0, color);
                    ui.add(egui::Label::new(RichText::new(text).font(theme::bold(13.0)).color(TEXT)).truncate());
                });
                let pad_line = match self.snapshot.pads.first() {
                    Some(p) => match p.battery {
                        Some(b) => format!("{} · {b}%", p.name),
                        None => p.name.clone(),
                    },
                    None => "Plug in a controller to start".to_string(),
                };
                ui.add(egui::Label::new(RichText::new(pad_line).size(12.0).color(TEXT_FAINT)).truncate());
                ui.add_space(6.0);
                let paused = matches!(self.snapshot.mode, Mode::Paused(PauseReason::Manual));
                let (icon, label) = if paused { (Icon::Play, "Resume") } else { (Icon::Pause, "Pause") };
                let kind = if paused { widgets::Kind::Primary } else { widgets::Kind::Secondary };
                if widgets::button_with_width(ui, kind, Some(icon), label, true, ui.available_width()).clicked() {
                    self.engine.send(Command::SetPaused(!paused));
                }
            });
        ui.add_space(14.0);
    }

    /// Floating bar shown at the bottom of the page while there are unsaved changes.
    fn save_bar(&self, ctx: &egui::Context, text: &str) -> Option<SaveAction> {
        let mut action = None;
        let accent = self.accent();
        let rect = self.content_rect;
        egui::Area::new(egui::Id::unique("save-bar"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(rect.center().x, rect.bottom() - 20.0))
            .pivot(egui::Align2::CENTER_BOTTOM)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(theme::CARD_HI)
                    .stroke(Stroke::new(1.0, theme::accent_soft_c(accent, 90)))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin { left: 16, right: 8, top: 8, bottom: 8 })
                    .shadow(egui::Shadow { offset: [0, 10], blur: 28, spread: 0, color: Color32::from_black_alpha(150) })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            icons::show(ui, Icon::Edit, 15.0, theme::WARN);
                            ui.label(RichText::new(text).color(TEXT));
                            ui.add_space(18.0);
                            if widgets::button(ui, widgets::Kind::Ghost, None, "Discard", true).clicked() {
                                action = Some(SaveAction::Discard);
                            }
                            if widgets::button(ui, widgets::Kind::Primary, Some(Icon::Check), "Save changes", true).clicked() {
                                action = Some(SaveAction::Save);
                            }
                        });
                    });
            });
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::S)) {
            action = Some(SaveAction::Save);
        }
        action
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SaveAction {
    Save,
    Discard,
}

pub fn mode_label(mode: &Mode) -> (String, Color32) {
    match mode {
        Mode::Starting => ("Starting…".into(), TEXT_DIM),
        Mode::NoController => ("No controller".into(), theme::WARN),
        Mode::Paused(PauseReason::Manual) => ("Paused".into(), theme::WARN),
        Mode::Paused(PauseReason::Fullscreen(a)) => (format!("Paused · fullscreen {a}"), theme::WARN),
        Mode::Paused(PauseReason::DisabledApp(a)) => (format!("Paused in {a}"), theme::WARN),
        Mode::Keyboard => ("Typing".into(), theme::GOOD),
        Mode::App(name) => (format!("Active · {name}"), theme::GOOD),
        Mode::Desktop => ("Active · Desktop".into(), theme::GOOD),
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let theme_key = (self.settings.ui.accent, self.settings.ui.scale);
        if self.last_theme != Some(theme_key) {
            theme::apply(&ctx, theme_key.0, theme_key.1);
            self.last_theme = Some(theme_key);
        }
        self.sync_settings_from_disk();
        self.snapshot = self.engine.snapshot.lock().clone();
        if let Some((msg, at)) = &self.snapshot.notice
            && at.elapsed() < Duration::from_millis(200)
            && self.toast.as_ref().is_none_or(|t| &t.0 != msg)
        {
            let m = msg.clone();
            self.toast(m, self.accent());
        }

        egui::Panel::left("sidebar")
            .exact_size(224.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(SIDEBAR).inner_margin(Margin::symmetric(12, 0)))
            .show(ui, |ui| {
                let r = ui.max_rect();
                ui.painter().vline(r.right() + 12.0, r.y_range(), Stroke::new(1.0, BORDER));
                self.sidebar(ui)
            });

        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BG)).show(ui, |ui| {
            self.content_rect = ui.max_rect();
            if self.page == Page::Bindings {
                // The editor manages its own scrolling columns.
                egui::Frame::new().inner_margin(Margin { left: 32, right: 32, top: 26, bottom: 0 }).show(ui, |ui| editor::show(self, ui));
                return;
            }
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                egui::Frame::new().inner_margin(Margin { left: 32, right: 32, top: 26, bottom: 32 }).show(ui, |ui| {
                    ui.set_max_width(ui.available_width().min(MAX_CONTENT_WIDTH));
                    match self.page {
                        Page::Dashboard => dashboard::show(self, ui),
                        Page::Profiles => profiles::show(self, ui),
                        Page::Settings => settings::show(self, ui),
                        Page::About => about(self, ui),
                        Page::Bindings => {}
                    }
                });
            });
        });

        self.show_toast(&ctx);

        let interval = if self.page == Page::Dashboard || self.page == Page::Bindings || self.page == Page::Settings { 33 } else { 150 };
        ctx.request_repaint_after(Duration::from_millis(interval));
    }

    fn on_exit(&mut self) {
        self.engine.shutdown();
    }
}

/// Pages stop growing past this so lines and rows stay readable on wide windows.
pub const MAX_CONTENT_WIDTH: f32 = 1080.0;

impl App {
    fn show_toast(&mut self, ctx: &egui::Context) {
        let Some((msg, at, color)) = self.toast.clone() else { return };
        let age = at.elapsed().as_secs_f32();
        if age > 3.0 {
            self.toast = None;
            return;
        }
        let fade_in = (age / 0.15).clamp(0.0, 1.0);
        let fade_out = 1.0 - ((age - 2.6) / 0.4).clamp(0.0, 1.0);
        let alpha = fade_in.min(fade_out);
        let rise = (1.0 - fade_in) * 10.0;
        let rect = self.content_rect;
        let icon = if color == theme::BAD {
            Icon::Error
        } else if color == theme::WARN {
            Icon::Warning
        } else if color == theme::GOOD {
            Icon::Check
        } else {
            Icon::Info
        };
        egui::Area::new(egui::Id::unique("toast"))
            .order(egui::Order::Tooltip)
            .fixed_pos(egui::pos2(rect.center().x, rect.top() + 20.0 - rise))
            .pivot(egui::Align2::CENTER_TOP)
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_opacity(alpha);
                egui::Frame::new()
                    .fill(theme::CARD_HI)
                    .stroke(Stroke::new(1.0, BORDER))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin { left: 12, right: 16, top: 9, bottom: 9 })
                    .shadow(egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(140) })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::hover());
                            ui.painter().circle_filled(r.center(), 10.0, color.gamma_multiply(0.18));
                            icons::paint(ui.painter(), r.shrink(5.0), icon, color);
                            ui.label(RichText::new(msg).color(TEXT));
                        });
                    });
            });
        ctx.request_repaint();
    }
}

fn about(app: &mut App, ui: &mut egui::Ui) {
    let accent = app.accent();
    widgets::page_header(ui, "About", "An open-source, cross-platform take on Controller Companion.", |_| {});
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(52.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::same(14), accent);
            icons::paint(ui.painter(), rect.shrink(13.0), Icon::Gamepad, theme::on_color(accent));
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(RichText::new("Lounger").font(theme::bold(20.0)).color(TEXT));
                ui.label(RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION"))).color(TEXT_FAINT));
            });
        });
        ui.add_space(12.0);
        ui.label(
            RichText::new("Lounger turns any game controller into a mouse and keyboard so you can drive your desktop from the couch.")
                .color(TEXT_DIM),
        );
        ui.add_space(10.0);
        for (icon, line) in [
            (Icon::Gamepad, "Left stick moves the cursor with acceleration; right stick scrolls."),
            (Icon::Layers, "Hold Back for a second layer of shortcuts: volume, task switcher, Escape."),
            (Icon::Pause, "Hold Back and press Start to pause or resume at any time."),
            (Icon::Keyboard, "Click the left stick for the on-screen spiral keyboard."),
            (Icon::Window, "App profiles switch bindings automatically when a program is focused."),
            (Icon::Import, "Controller Companion .cfg profiles import as-is."),
        ] {
            ui.horizontal(|ui| {
                icons::show(ui, icon, 15.0, accent);
                ui.label(RichText::new(line).color(TEXT));
            });
        }
    });
    ui.add_space(14.0);
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::card_heading(ui, "System", "What Lounger is using on this computer.");
        let s = &app.snapshot;
        row(
            ui,
            "Mouse & keyboard output",
            if s.output_backend.is_empty() { "unavailable" } else { &s.output_backend },
            s.output_error.is_none(),
        );
        widgets::divider(ui);
        row(ui, "Active window detection", s.window_backend.unwrap_or("unavailable"), s.window_backend.is_some());
        widgets::divider(ui);
        row(ui, "Controller input", if s.input_error.is_some() { "unavailable" } else { "gilrs" }, s.input_error.is_none());
        widgets::divider(ui);
        row(ui, "Engine rate", &format!("{:.0} Hz", s.tick_hz), true);
    });
    ui.add_space(14.0);
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::card_heading(ui, "Configuration", "Settings and profiles are plain files you can back up or edit.");
        widgets::inset_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(app.paths.root.display().to_string()).monospace().color(TEXT_DIM));
        });
        ui.add_space(8.0);
        if widgets::ghost_button(ui, Some(Icon::Folder), "Open config folder").clicked() {
            let _ = open::that_detached(&app.paths.root);
        }
    });
}

fn row(ui: &mut egui::Ui, name: &str, value: &str, ok: bool) {
    ui.horizontal(|ui| {
        ui.set_min_height(28.0);
        ui.label(RichText::new(name).color(TEXT));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            widgets::pill(ui, value, if ok { theme::GOOD } else { theme::WARN });
        });
    });
}

fn settings_mtime(paths: &Paths) -> Option<std::time::SystemTime> {
    std::fs::metadata(paths.settings()).and_then(|m| m.modified()).ok()
}

pub fn file_label(path: &std::path::Path) -> String {
    path.file_name().and_then(|f| f.to_str()).unwrap_or("").to_string()
}
