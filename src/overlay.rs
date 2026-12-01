//! The on-screen keyboard / help overlay runs as a separate process
//! (`lounger --overlay`).
//!
//! Why a process: the overlay must keep animating while the main window is
//! minimized or on another workspace, and on Wayland a normal window cannot
//! ask to stay on top or to never take focus. A dedicated process gets its
//! own window (app id `lounger-overlay`, see [`overlay_app_id`]) that we can target with compositor
//! window rules, and it renders independently of the main UI.
//!
//! The engine streams [`OverlayFrame`]s as JSON lines over the child's stdin.

use std::io::Write;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// Window app id of the overlay (`<app id>-overlay`), used by compositor rules.
pub fn overlay_app_id() -> String {
    format!("{}-overlay", std::env::var("LOUNGER_APP_ID").unwrap_or_else(|_| "lounger".into()))
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct KeyboardFrame {
    pub labels: Vec<String>,
    pub rotation: f32,
    pub selected: usize,
    pub shift: bool,
    pub symbols: bool,
    pub page: String,
    pub stick: [f32; 2],
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HelpFrame {
    pub title: String,
    pub rows: Vec<(String, String, String)>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OverlayFrame {
    pub keyboard: Option<KeyboardFrame>,
    pub help: Option<HelpFrame>,
    pub accent: [u8; 3],
}

impl OverlayFrame {
    pub fn is_empty(&self) -> bool {
        self.keyboard.is_none() && self.help.is_none()
    }
}

/// Owns the overlay child process.
pub struct OverlayHost {
    child: Option<(Child, ChildStdin)>,
    last_sent: Option<OverlayFrame>,
    last_spawn: Option<Instant>,
    rules_applied: bool,
    pub error: Option<String>,
}

impl OverlayHost {
    pub fn new() -> Self {
        Self { child: None, last_sent: None, last_spawn: None, rules_applied: false, error: None }
    }

    fn alive(&mut self) -> bool {
        match &mut self.child {
            Some((c, _)) => match c.try_wait() {
                Ok(None) => true,
                _ => {
                    self.child = None;
                    false
                }
            },
            None => false,
        }
    }

    fn spawn(&mut self) {
        if self.last_spawn.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) {
            return;
        }
        self.last_spawn = Some(Instant::now());
        if !self.rules_applied {
            apply_compositor_rules();
            self.rules_applied = true;
        }
        let exe = match std::env::current_exe() {
            Ok(e) => e,
            Err(e) => {
                self.error = Some(format!("cannot locate executable: {e}"));
                return;
            }
        };
        match Command::new(exe).arg("--overlay").stdin(Stdio::piped()).stdout(Stdio::null()).spawn() {
            Ok(mut child) => {
                let stdin = child.stdin.take().expect("piped stdin");
                self.child = Some((child, stdin));
                self.last_sent = None;
                self.error = None;
            }
            Err(e) => self.error = Some(format!("could not start overlay: {e}")),
        }
    }

    /// Push the desired overlay state. Spawns or retires the child as needed.
    pub fn update(&mut self, frame: OverlayFrame) {
        let alive = self.alive();
        if frame.is_empty() {
            if alive && self.last_sent.as_ref().is_some_and(|f| !f.is_empty()) {
                self.send(&frame); // child fades out and exits
            }
            return;
        }
        if !alive {
            self.spawn();
        }
        if self.last_sent.as_ref() != Some(&frame) {
            self.send(&frame);
        }
    }

    fn send(&mut self, frame: &OverlayFrame) {
        let Some((_, stdin)) = &mut self.child else { return };
        let Ok(mut line) = serde_json::to_string(frame) else { return };
        line.push('\n');
        if stdin.write_all(line.as_bytes()).and_then(|_| stdin.flush()).is_err() {
            self.child = None;
            return;
        }
        self.last_sent = Some(frame.clone());
    }

    pub fn shutdown(&mut self) {
        if let Some((mut c, stdin)) = self.child.take() {
            drop(stdin);
            let deadline = Instant::now() + Duration::from_millis(500);
            while Instant::now() < deadline {
                if let Ok(Some(_)) = c.try_wait() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            let _ = c.kill();
        }
    }
}

impl Drop for OverlayHost {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Tell tiling Wayland compositors to float, pin and never focus the
/// overlay window, so keystrokes keep going to the app underneath.
pub fn apply_compositor_rules() {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
            hyprland_rules();
        } else if std::env::var_os("SWAYSOCK").is_some() {
            let id = overlay_app_id();
            let rule = format!("for_window [app_id=\"^{id}$\"] floating enable, sticky enable, border none; no_focus [app_id=\"^{id}$\"]");
            let _ = Command::new("swaymsg").arg(rule).output();
        }
    }
}

#[cfg(target_os = "linux")]
fn hyprland_rules() {
    let class = format!("^{}$", overlay_app_id());
    // Hyprland >= 0.55 (Lua config).
    let lua = format!(
        "hl.window_rule({{ match = {{ class = \"{class}\" }}, float = true, pin = true, no_focus = true, \
         decorate = false, no_shadow = true, no_blur = true, no_anim = true, center = true, \
         border_size = 0, opacity = 1.0, tag = \"-default-opacity\" }})"
    );
    if let Some(r) = crate::window::hyprland_request(&format!("eval {lua}")) {
        if r.trim() == "ok" {
            return;
        }
        log::debug!("hyprland lua rule rejected: {r}");
    }
    // Hyprland 0.48 - 0.54 (hyprlang, new rule syntax).
    let new_syntax =
        format!("keyword windowrule match:class {class}, float on, pin on, no_focus on, decorate off, no_shadow on, no_blur on, center on");
    if crate::window::hyprland_request(&new_syntax).is_some_and(|r| r.trim() == "ok") {
        return;
    }
    // Older Hyprland (windowrulev2).
    for rule in ["float", "pin", "nofocus", "noborder", "noshadow", "noblur", "center"] {
        let _ = crate::window::hyprland_request(&format!("keyword windowrulev2 {rule},class:{class}"));
    }
}
