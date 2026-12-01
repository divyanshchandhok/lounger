//! The engine thread: reads controllers, picks the active profile, drives the
//! bindings and publishes a snapshot for the UI.

use std::sync::Arc;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender, TryRecvError};
use parking_lot::Mutex;

use crate::bindings::{Ctx, Event, RuntimeBindings};
use crate::config::{Paths, Settings, StoredProfile, load_app_profiles, load_profile, load_settings, save_settings};
use crate::input::{InputReader, PadInfo};
use crate::keyboard::VirtualKeyboard;
use crate::model::{Buttons, Input, Mods, PadState};
use crate::output::{self, NullOutput, Output};
use crate::overlay::{HelpFrame, KeyboardFrame, OverlayFrame, OverlayHost};
use crate::profile::{Binding, Profile, default_desktop_profile, default_keyboard_profile};
use crate::window::{SharedWindow, WindowInfo};

#[derive(Clone, Debug)]
pub enum Command {
    /// Re-read settings and profiles from disk.
    Reload,
    SetPaused(bool),
    ShowKeyboard(bool),
    Quit,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PauseReason {
    Manual,
    Fullscreen(String),
    DisabledApp(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Mode {
    Starting,
    NoController,
    Paused(PauseReason),
    Keyboard,
    App(String),
    Desktop,
}

impl Mode {
    pub fn is_active(&self) -> bool {
        matches!(self, Mode::Keyboard | Mode::App(_) | Mode::Desktop)
    }
}

/// What the UI sees.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub mode: Mode,
    pub pad: PadState,
    pub pads: Vec<PadInfo>,
    pub mods: Mods,
    pub window: Option<WindowInfo>,
    pub window_backend: Option<&'static str>,
    pub recent_apps: Vec<String>,
    pub output_backend: String,
    pub output_error: Option<String>,
    pub input_error: Option<String>,
    pub overlay_error: Option<String>,
    pub profile_errors: Vec<String>,
    pub keyboard_visible: bool,
    pub notice: Option<(String, Instant)>,
    pub tick_hz: f32,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            mode: Mode::Starting,
            pad: PadState::default(),
            pads: Vec::new(),
            mods: Mods::NONE,
            window: None,
            window_backend: None,
            recent_apps: Vec::new(),
            output_backend: String::new(),
            output_error: None,
            input_error: None,
            overlay_error: None,
            profile_errors: Vec::new(),
            keyboard_visible: false,
            notice: None,
            tick_hz: 0.0,
        }
    }
}

pub type SharedSnapshot = Arc<Mutex<Snapshot>>;

pub struct EngineHandle {
    pub commands: Sender<Command>,
    pub snapshot: SharedSnapshot,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl EngineHandle {
    pub fn send(&self, cmd: Command) {
        let _ = self.commands.send(cmd);
    }

    /// A handle with no engine thread behind it, for rendering the UI in tests.
    #[cfg(test)]
    pub fn detached(snapshot: Snapshot) -> EngineHandle {
        let (tx, _rx) = crossbeam_channel::unbounded();
        EngineHandle { commands: tx, snapshot: Arc::new(Mutex::new(snapshot)), thread: None }
    }

    pub fn shutdown(&mut self) {
        let _ = self.commands.send(Command::Quit);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for EngineHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

pub fn spawn(paths: Paths, window: SharedWindow) -> EngineHandle {
    let (tx, rx) = crossbeam_channel::unbounded();
    let snapshot: SharedSnapshot = Arc::new(Mutex::new(Snapshot::default()));
    let snap = snapshot.clone();
    let thread = std::thread::Builder::new()
        .name("engine".into())
        .spawn(move || {
            let mut engine = Engine::new(paths, window, snap);
            engine.run(rx);
        })
        .expect("spawn engine thread");
    EngineHandle { commands: tx, snapshot, thread: Some(thread) }
}

struct CompiledProfile {
    profile: Profile,
    runtime: RuntimeBindings,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Slot {
    None,
    Keyboard,
    App(usize),
    Desktop,
}

struct Engine {
    paths: Paths,
    settings: Settings,
    window: SharedWindow,
    snapshot: SharedSnapshot,
    input: InputReader,
    out: Box<dyn Output>,
    output_error: Option<String>,
    overlay: OverlayHost,

    desktop: CompiledProfile,
    keyboard_profile: CompiledProfile,
    apps: Vec<CompiledProfile>,
    profile_errors: Vec<String>,

    vkb: VirtualKeyboard,
    help_visible: bool,
    manual_pause: bool,
    /// App the user explicitly re-enabled with Start+Back this session.
    session_allowed: Option<String>,
    active: Slot,
    mods: Mods,
    mouse_scale: f32,
    notice: Option<(String, Instant)>,
    start: Instant,
}

fn compile(sp: &StoredProfile, settings: &Settings, defaults: &[Binding], errors: &mut Vec<String>) -> CompiledProfile {
    let bindings = Profile::merged_over(defaults, &sp.profile.bindings);
    let cfg = settings.build_config(Some(&sp.profile));
    let name = sp.profile.title.clone();
    let (runtime, errs) = RuntimeBindings::build(&name, &bindings, &cfg);
    let file = sp.path.file_name().and_then(|f| f.to_str()).unwrap_or("profile").to_string();
    errors.extend(sp.issues.iter().map(|e| format!("{file}: {e}")));
    errors.extend(errs.into_iter().map(|e| format!("{file}: {e}")));
    CompiledProfile { profile: sp.profile.clone(), runtime }
}

impl Engine {
    fn new(paths: Paths, window: SharedWindow, snapshot: SharedSnapshot) -> Self {
        let settings = load_settings(&paths);
        let (out, output_error): (Box<dyn Output>, Option<String>) = match output::open() {
            Ok(o) => (o, None),
            Err(e) => {
                log::error!("{e}");
                (Box::new(NullOutput), Some(e))
            }
        };
        let empty = || CompiledProfile { profile: Profile::default(), runtime: RuntimeBindings::build("", &[], &Default::default()).0 };
        let mut e = Engine {
            manual_pause: settings.behavior.start_paused,
            paths,
            settings,
            window,
            snapshot,
            input: InputReader::new(),
            out,
            output_error,
            overlay: OverlayHost::new(),
            desktop: empty(),
            keyboard_profile: empty(),
            apps: Vec::new(),
            profile_errors: Vec::new(),
            vkb: VirtualKeyboard::default(),
            help_visible: false,
            session_allowed: None,
            active: Slot::None,
            mods: Mods::NONE,
            mouse_scale: 1.0,
            notice: None,
            start: Instant::now(),
        };
        e.reload();
        e
    }

    fn reload(&mut self) {
        let mut ctx_now = self.start.elapsed().as_secs_f64();
        self.release_active(&mut ctx_now);
        self.settings = load_settings(&self.paths);
        let mut errors = Vec::new();
        let base = [Binding::new(Input::Back, "modifier back")];
        let desktop = load_profile(&self.paths.desktop_profile(), default_desktop_profile);
        self.desktop = compile(&desktop, &self.settings, &[], &mut errors);
        let kb = load_profile(&self.paths.keyboard_profile(), default_keyboard_profile);
        self.keyboard_profile = compile(&kb, &self.settings, &[], &mut errors);
        self.apps = load_app_profiles(&self.paths).iter().map(|sp| compile(sp, &self.settings, &base, &mut errors)).collect();
        self.profile_errors = errors;
        self.active = Slot::None;
        log::info!("loaded {} app profiles", self.apps.len());
    }

    fn notify(&mut self, msg: impl Into<String>) {
        self.notice = Some((msg.into(), Instant::now()));
    }

    fn run(&mut self, rx: Receiver<Command>) {
        let mut last = Instant::now();
        let mut ticks = 0u32;
        let mut hz_window = Instant::now();
        let mut tick_hz = 0.0;
        loop {
            loop {
                match rx.try_recv() {
                    Ok(Command::Quit) | Err(TryRecvError::Disconnected) => {
                        let mut now = self.start.elapsed().as_secs_f64();
                        self.release_active(&mut now);
                        self.overlay.shutdown();
                        return;
                    }
                    Ok(Command::Reload) => {
                        self.reload();
                        self.notify("Settings applied");
                    }
                    Ok(Command::SetPaused(p)) => {
                        self.manual_pause = p;
                        if !p {
                            self.session_allowed = self.window.lock().current.as_ref().map(|w| w.process.clone());
                        }
                    }
                    Ok(Command::ShowKeyboard(v)) => {
                        self.vkb.reset();
                        self.vkb.visible = v;
                    }
                    Err(TryRecvError::Empty) => break,
                }
            }

            let now_i = Instant::now();
            let dt = (now_i - last).as_secs_f64().min(0.1);
            last = now_i;
            let now = self.start.elapsed().as_secs_f64();

            let pad = self.input.poll(self.settings.controller.left_dead_zone, self.settings.controller.right_dead_zone);
            let (win, win_backend, recent) = {
                let w = self.window.lock();
                (w.current.clone(), w.backend, w.recent.clone())
            };

            let mode = self.step(&pad, win.as_ref(), now, dt);

            ticks += 1;
            if hz_window.elapsed() >= Duration::from_secs(1) {
                tick_hz = ticks as f32 / hz_window.elapsed().as_secs_f32();
                ticks = 0;
                hz_window = Instant::now();
            }

            self.update_overlay();
            {
                let mut s = self.snapshot.lock();
                s.mode = mode.clone();
                s.pad = pad;
                if ticks.is_multiple_of(30) || s.pads.is_empty() != !pad.connected {
                    s.pads = self.input.pads();
                }
                s.mods = self.mods;
                s.window = win;
                s.window_backend = win_backend;
                s.recent_apps = recent;
                s.output_backend = self.out.backend_name().to_string();
                s.output_error = self.output_error.clone();
                s.input_error = self.input.error.clone();
                s.overlay_error = self.overlay.error.clone();
                s.profile_errors = self.profile_errors.clone();
                s.keyboard_visible = self.vkb.visible;
                s.notice = self.notice.clone();
                s.tick_hz = tick_hz;
            }

            let sleep = match mode {
                Mode::NoController => 120,
                Mode::Paused(_) => 25,
                _ => 8,
            };
            std::thread::sleep(Duration::from_millis(sleep));
        }
    }

    /// One tick: choose the mode, run bindings, handle events.
    fn step(&mut self, pad: &PadState, win: Option<&WindowInfo>, now: f64, dt: f64) -> Mode {
        if !pad.connected {
            let mut n = now;
            self.release_active(&mut n);
            self.mods = Mods::NONE;
            return Mode::NoController;
        }

        // Start + Back toggles pausing (hold Back, then press Start).
        if self.input.chord_pressed(Buttons::START | Buttons::BACK, Buttons::START) {
            self.toggle_pause(win);
        }

        if let Some(reason) = self.pause_reason(win) {
            let mut n = now;
            self.release_active(&mut n);
            self.mods = Mods::NONE;
            self.vkb.visible = false;
            self.help_visible = false;
            return Mode::Paused(reason);
        }

        let (slot, mode) = if self.vkb.visible {
            (Slot::Keyboard, Mode::Keyboard)
        } else if let Some(i) = win.and_then(|w| self.apps.iter().position(|a| a.profile.processes.iter().any(|p| w.matches(p)))) {
            (Slot::App(i), Mode::App(self.apps[i].profile.title.clone()))
        } else {
            (Slot::Desktop, Mode::Desktop)
        };

        if slot != self.active {
            let mut n = now;
            self.release_active(&mut n);
            self.active = slot;
            if let Some(rt) = self.runtime_mut(slot) {
                rt.set_initial_buttons(pad.buttons);
            }
        }

        let mut next_mods = Mods::NONE;
        let mut events = Vec::new();
        let current_mods = self.mods;
        {
            let Engine { out, vkb, mouse_scale, desktop, keyboard_profile, apps, .. } = self;
            let rt = match slot {
                Slot::Keyboard => Some(&mut keyboard_profile.runtime),
                Slot::App(i) => apps.get_mut(i).map(|a| &mut a.runtime),
                Slot::Desktop => Some(&mut desktop.runtime),
                Slot::None => None,
            };
            if let Some(rt) = rt {
                let mut c = Ctx { out: out.as_mut(), now, dt, next_mods: &mut next_mods, mouse_scale, keyboard: vkb, events: &mut events };
                rt.update(pad, current_mods, &mut c);
            }
        }
        self.mods = next_mods;

        for ev in events {
            self.handle_event(ev);
        }
        mode
    }

    fn runtime_mut(&mut self, slot: Slot) -> Option<&mut RuntimeBindings> {
        match slot {
            Slot::Keyboard => Some(&mut self.keyboard_profile.runtime),
            Slot::App(i) => self.apps.get_mut(i).map(|a| &mut a.runtime),
            Slot::Desktop => Some(&mut self.desktop.runtime),
            Slot::None => None,
        }
    }

    fn release_active(&mut self, now: &mut f64) {
        let slot = std::mem::replace(&mut self.active, Slot::None);
        let mut next = Mods::NONE;
        let mut events = Vec::new();
        let Engine { out, vkb, mouse_scale, desktop, keyboard_profile, apps, .. } = self;
        let rt = match slot {
            Slot::Keyboard => Some(&mut keyboard_profile.runtime),
            Slot::App(i) => apps.get_mut(i).map(|a| &mut a.runtime),
            Slot::Desktop => Some(&mut desktop.runtime),
            Slot::None => None,
        };
        if let Some(rt) = rt {
            let mut c =
                Ctx { out: out.as_mut(), now: *now, dt: 0.0, next_mods: &mut next, mouse_scale, keyboard: vkb, events: &mut events };
            rt.release_all(&mut c);
        }
        self.mouse_scale = 1.0;
    }

    fn fullscreen_blocks(&self, w: &WindowInfo) -> bool {
        self.settings.behavior.pause_in_fullscreen
            && w.fullscreen
            && !self.settings.behavior.fullscreen_allowed.iter().any(|a| w.matches(a))
            && !self.apps.iter().any(|a| a.profile.processes.iter().any(|p| w.matches(p)))
    }

    fn pause_reason(&self, win: Option<&WindowInfo>) -> Option<PauseReason> {
        if self.manual_pause {
            return Some(PauseReason::Manual);
        }
        let w = win?;
        if self.session_allowed.as_deref() == Some(w.process.as_str()) {
            return None;
        }
        if self.settings.behavior.disabled_apps.iter().any(|a| w.matches(a)) {
            return Some(PauseReason::DisabledApp(w.process.clone()));
        }
        if self.fullscreen_blocks(w) {
            return Some(PauseReason::Fullscreen(w.process.clone()));
        }
        None
    }

    fn toggle_pause(&mut self, win: Option<&WindowInfo>) {
        match self.pause_reason(win) {
            Some(PauseReason::Manual) => {
                self.manual_pause = false;
                self.notify("Resumed");
            }
            Some(PauseReason::Fullscreen(app)) => {
                // Remember: this fullscreen app is fine to use with Lounger.
                self.settings.behavior.fullscreen_allowed.push(app.clone());
                if let Err(e) = save_settings(&self.paths, &self.settings) {
                    log::warn!("could not save settings: {e}");
                }
                self.notify(format!("Enabled in fullscreen {app}"));
            }
            Some(PauseReason::DisabledApp(app)) => {
                self.session_allowed = Some(app.clone());
                self.notify(format!("Temporarily enabled in {app}"));
            }
            None => {
                self.session_allowed = None;
                // If an allowed fullscreen app is focused, re-enable auto pause for it.
                if let Some(w) = win.filter(|w| w.fullscreen && self.settings.behavior.pause_in_fullscreen) {
                    let before = self.settings.behavior.fullscreen_allowed.len();
                    self.settings.behavior.fullscreen_allowed.retain(|a| !w.matches(a));
                    if self.settings.behavior.fullscreen_allowed.len() != before {
                        let _ = save_settings(&self.paths, &self.settings);
                        self.notify(format!("Paused in fullscreen {}", w.process));
                        return;
                    }
                }
                self.manual_pause = true;
                self.notify("Paused (Back + Start to resume)");
            }
        }
    }

    fn handle_event(&mut self, ev: Event) {
        match ev {
            Event::ShowKeyboard => {
                self.vkb.reset();
                self.vkb.visible = true;
            }
            Event::HideKeyboard => self.vkb.visible = false,
            Event::CycleKeyboardPage => self.vkb.cycle_page(),
            Event::ToggleHelp => self.help_visible = !self.help_visible,
            Event::TurnOffController => self.notify("Turning controllers off is not supported on this platform"),
            Event::Launch { program, args } => launch(&program, &args),
        }
    }

    fn update_overlay(&mut self) {
        if !self.settings.behavior.overlay_enabled {
            self.overlay.update(OverlayFrame::default());
            return;
        }
        let accent = crate::ui::theme::accent_rgb(self.settings.ui.accent);
        let keyboard = self.vkb.visible.then(|| KeyboardFrame {
            labels: self.vkb.slots().iter().map(|s| self.vkb.char_for(s).to_string()).collect(),
            rotation: self.vkb.rotation,
            selected: self.vkb.selected_index(),
            shift: self.vkb.shift,
            symbols: self.vkb.symbols,
            page: format!("{:?}", self.vkb.page),
            stick: [self.vkb.stick.x, self.vkb.stick.y],
        });
        let help = self.help_visible.then(|| self.help_frame());
        self.overlay.update(OverlayFrame { keyboard, help, accent });
    }

    fn help_frame(&self) -> HelpFrame {
        let compiled = match self.active {
            Slot::Keyboard => &self.keyboard_profile,
            Slot::App(i) => self.apps.get(i).unwrap_or(&self.desktop),
            _ => &self.desktop,
        };
        let mut rows: Vec<(String, String, String)> = compiled
            .profile
            .bindings
            .iter()
            .filter(|b| b.mods.is_none() || b.mods == Mods::BACK)
            .filter(|b| !b.command.trim().eq_ignore_ascii_case("null"))
            .map(|b| {
                let layer = if b.mods.is_none() { String::new() } else { "Back +".to_string() };
                (layer, b.input.label().to_string(), b.display())
            })
            .collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        HelpFrame { title: compiled.profile.title.clone(), rows }
    }
}

fn launch(program: &str, args: &[String]) {
    let result = if args.is_empty() && (program.contains("://") || program.starts_with("mailto:")) {
        open::that_detached(program).map_err(|e| e.to_string())
    } else {
        std::process::Command::new(program)
            .args(args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map(|mut child| {
                // Reap the child when it exits so launches don't leave zombies behind.
                let _ = std::thread::Builder::new().name("launch-reaper".into()).spawn(move || {
                    let _ = child.wait();
                });
            })
            .map_err(|e| e.to_string())
    };
    if let Err(e) = result {
        log::warn!("could not launch {program}: {e}");
    }
}
