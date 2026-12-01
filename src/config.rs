//! Settings (TOML) and profile storage.
//!
//! Layout under the platform config directory
//! (`~/.config/lounger` on Linux, `%APPDATA%\lounger\lounger\config` on
//! Windows, `~/Library/Application Support/dev.lounger.lounger` on macOS):
//!
//! ```text
//! settings.toml
//! profiles/desktop.cfg     mouse-mode bindings used everywhere
//! profiles/keyboard.cfg    bindings while the on-screen keyboard is open
//! profiles/apps/*.cfg      per-application profiles (`process:` lines)
//! ```

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::bindings::{BuildConfig, MouseConfig};
use crate::profile::{Profile, default_desktop_profile, default_keyboard_profile};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MouseSettings {
    pub speed: f32,
    pub acceleration: f32,
    pub acceleration_threshold: f32,
    pub wheel_speed: f32,
}

impl Default for MouseSettings {
    fn default() -> Self {
        let d = MouseConfig::default();
        Self { speed: d.speed, acceleration: d.acceleration, acceleration_threshold: d.acceleration_threshold, wheel_speed: d.wheel_speed }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ControllerSettings {
    /// Radial dead zone, 0..1 of full deflection.
    pub left_dead_zone: f32,
    pub right_dead_zone: f32,
    pub trigger_threshold: f32,
}

impl Default for ControllerSettings {
    fn default() -> Self {
        // XInput's recommended dead zones (7849 / 8689 of 32767).
        Self { left_dead_zone: 0.24, right_dead_zone: 0.265, trigger_threshold: 0.2 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyboardSettings {
    /// Seconds before a held key starts repeating.
    pub repeat_delay: f32,
    /// Repeats per second.
    pub repeat_rate: f32,
}

impl Default for KeyboardSettings {
    fn default() -> Self {
        Self { repeat_delay: 0.5, repeat_rate: 30.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BehaviorSettings {
    pub start_paused: bool,
    /// Pause automatically while a fullscreen app (usually a game) is focused.
    pub pause_in_fullscreen: bool,
    /// Fullscreen apps that should NOT auto-pause (videos, browsers...).
    pub fullscreen_allowed: Vec<String>,
    /// Apps in which Lounger is always paused.
    pub disabled_apps: Vec<String>,
    /// Show the on-screen keyboard / help overlay as a separate window.
    pub overlay_enabled: bool,
}

impl Default for BehaviorSettings {
    fn default() -> Self {
        Self {
            start_paused: false,
            pause_in_fullscreen: true,
            fullscreen_allowed: [
                "vlc",
                "mpv",
                "celluloid",
                "totem",
                "wmplayer",
                "firefox",
                "chrome",
                "chromium",
                "msedge",
                "microsoft-edge",
                "opera",
                "brave",
                "kodi",
                "steam",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
            disabled_apps: Vec::new(),
            overlay_enabled: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Accent {
    #[default]
    Violet,
    Teal,
    Amber,
    Rose,
    Blue,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiSettings {
    pub accent: Accent,
    pub scale: f32,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self { accent: Accent::Violet, scale: 1.0 }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub mouse: MouseSettings,
    pub controller: ControllerSettings,
    pub keyboard: KeyboardSettings,
    pub behavior: BehaviorSettings,
    pub ui: UiSettings,
}

impl Settings {
    pub fn build_config(&self, profile: Option<&Profile>) -> BuildConfig {
        let mut mouse = MouseConfig {
            speed: self.mouse.speed,
            acceleration: self.mouse.acceleration,
            acceleration_threshold: self.mouse.acceleration_threshold,
            wheel_speed: self.mouse.wheel_speed,
        };
        if let Some(p) = profile {
            if let Some(v) = p.mouse_speed {
                mouse.speed = v;
            }
            if let Some(v) = p.mouse_acceleration {
                mouse.acceleration = v;
            }
            if let Some(v) = p.mouse_wheel_speed {
                mouse.wheel_speed = v;
            }
        }
        BuildConfig {
            mouse,
            repeat_delay: self.keyboard.repeat_delay.max(0.05) as f64,
            repeat_interval: 1.0 / self.keyboard.repeat_rate.clamp(1.0, 100.0) as f64,
            trigger_threshold: self.controller.trigger_threshold.clamp(0.01, 1.0),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Paths {
    pub root: PathBuf,
}

impl Paths {
    pub fn discover() -> Paths {
        let root = std::env::var_os("LOUNGER_CONFIG_DIR")
            .map(PathBuf::from)
            .or_else(|| directories::ProjectDirs::from("dev", "lounger", "lounger").map(|d| d.config_dir().to_path_buf()))
            .unwrap_or_else(|| PathBuf::from(".lounger"));
        Paths { root }
    }

    pub fn settings(&self) -> PathBuf {
        self.root.join("settings.toml")
    }
    pub fn profiles_dir(&self) -> PathBuf {
        self.root.join("profiles")
    }
    pub fn desktop_profile(&self) -> PathBuf {
        self.profiles_dir().join("desktop.cfg")
    }
    pub fn keyboard_profile(&self) -> PathBuf {
        self.profiles_dir().join("keyboard.cfg")
    }
    pub fn apps_dir(&self) -> PathBuf {
        self.profiles_dir().join("apps")
    }

    /// Create the directory tree and default files on first run.
    pub fn ensure(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(self.apps_dir())?;
        if !self.desktop_profile().exists() {
            default_desktop_profile().save(&self.desktop_profile())?;
        }
        if !self.keyboard_profile().exists() {
            default_keyboard_profile().save(&self.keyboard_profile())?;
        }
        if !self.settings().exists() {
            save_settings(self, &Settings::default())?;
        }
        Ok(())
    }

    /// A safe file name for an app profile.
    pub fn app_profile_path(&self, title: &str) -> PathBuf {
        let mut name: String =
            title.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c.to_ascii_lowercase() } else { '-' }).collect();
        name = name.trim_matches('-').to_string();
        if name.is_empty() {
            name = "profile".into();
        }
        let mut path = self.apps_dir().join(format!("{name}.cfg"));
        let mut n = 2;
        while path.exists() {
            path = self.apps_dir().join(format!("{name}-{n}.cfg"));
            n += 1;
        }
        path
    }
}

pub fn load_settings(paths: &Paths) -> Settings {
    match std::fs::read_to_string(paths.settings()) {
        Ok(text) => toml::from_str(&text).unwrap_or_else(|e| {
            log::warn!("settings.toml is invalid ({e}); using defaults");
            Settings::default()
        }),
        Err(_) => Settings::default(),
    }
}

pub fn save_settings(paths: &Paths, settings: &Settings) -> std::io::Result<()> {
    std::fs::create_dir_all(&paths.root)?;
    let text = toml::to_string_pretty(settings).map_err(std::io::Error::other)?;
    std::fs::write(paths.settings(), text)
}

#[derive(Clone, Debug)]
pub struct StoredProfile {
    pub path: PathBuf,
    pub profile: Profile,
    pub issues: Vec<String>,
}

pub fn load_profile(path: &Path, fallback: impl FnOnce() -> Profile) -> StoredProfile {
    match Profile::load(path) {
        Ok((profile, issues)) => StoredProfile {
            path: path.to_path_buf(),
            profile,
            issues: issues.into_iter().map(|i| format!("line {}: {}", i.line, i.message)).collect(),
        },
        Err(e) => StoredProfile { path: path.to_path_buf(), profile: fallback(), issues: vec![format!("could not read file: {e}")] },
    }
}

pub fn load_app_profiles(paths: &Paths) -> Vec<StoredProfile> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(paths.apps_dir()) {
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()).is_some_and(|x| x.eq_ignore_ascii_case("cfg")) {
                let mut sp = load_profile(&p, Profile::default);
                if sp.profile.title.trim().is_empty() {
                    sp.profile.title = p.file_stem().and_then(|s| s.to_str()).unwrap_or("Profile").to_string();
                }
                out.push(sp);
            }
        }
    }
    out.sort_by_key(|a| a.profile.title.to_lowercase());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip() {
        let s = Settings::default();
        let text = toml::to_string_pretty(&s).unwrap();
        let back: Settings = toml::from_str(&text).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn partial_settings_fill_defaults() {
        let s: Settings = toml::from_str("[mouse]\nspeed = 900\n").unwrap();
        assert_eq!(s.mouse.speed, 900.0);
        assert_eq!(s.mouse.wheel_speed, MouseSettings::default().wheel_speed);
    }
}
