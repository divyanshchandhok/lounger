//! Profile files.
//!
//! The format is line based and compatible with Controller Companion `.cfg`
//! profiles:
//!
//! ```text
//! title: My Game
//! process: game.exe "other game"
//! mouse speed: 900
//! a @ Left click: mouse left
//! back x: cmd keyCombo LWin M
//! left stick: mouse movement
//! ```
//!
//! Each binding line is `[layers] <input> [@ title]: <command>`.

use std::path::Path;

use crate::model::{Input, InputKind, Mods};

/// Split a string into whitespace separated tokens. Double quotes group,
/// `\"` and `\\` escape, and a bare `//` token starts a comment.
pub fn tokenize(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        let mut tok = String::new();
        if chars[i] == '"' {
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' && i + 1 < chars.len() && (chars[i + 1] == '"' || chars[i + 1] == '\\') {
                    i += 1;
                }
                tok.push(chars[i]);
                i += 1;
            }
            i += 1; // closing quote
            out.push(tok);
            continue;
        }
        let start = i;
        while i < chars.len() && !chars[i].is_whitespace() {
            i += 1;
        }
        let raw: String = chars[start..i].iter().collect();
        if raw == "//" {
            break;
        }
        out.push(raw.replace("\\\"", "\"").replace("\\\\", "\\"));
    }
    out
}

/// Quote a token if it contains whitespace or quotes.
pub fn quote(token: &str) -> String {
    if token.chars().any(|c| c.is_whitespace() || c == '"') || token.is_empty() {
        format!("\"{}\"", token.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        token.to_string()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Binding {
    pub input: Input,
    pub mods: Mods,
    pub title: String,
    pub command: String,
}

impl Binding {
    pub fn new(input: Input, command: &str) -> Self {
        Self { input, mods: Mods::NONE, title: String::new(), command: command.to_string() }
    }

    pub fn with_mods(mut self, mods: Mods) -> Self {
        self.mods = mods;
        self
    }

    pub fn to_line(&self) -> String {
        let mut directive = String::new();
        if !self.mods.is_none() {
            directive.push_str(&self.mods.to_names());
            directive.push(' ');
        }
        directive.push_str(self.input.directive());
        if self.title.trim().is_empty() {
            format!("{directive}: {}", self.command)
        } else {
            format!("{directive} @ {}: {}", self.title.trim(), self.command)
        }
    }

    /// Human readable description of the action.
    pub fn display(&self) -> String {
        if !self.title.trim().is_empty() {
            return self.title.clone();
        }
        preset_title(&self.command).map(str::to_string).unwrap_or_else(|| self.command.clone())
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profile {
    pub title: String,
    pub processes: Vec<String>,
    pub icon: Option<String>,
    pub mouse_speed: Option<f32>,
    pub mouse_acceleration: Option<f32>,
    pub mouse_wheel_speed: Option<f32>,
    pub bindings: Vec<Binding>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParseIssue {
    pub line: usize,
    pub message: String,
}

impl Profile {
    pub fn parse(text: &str) -> (Profile, Vec<ParseIssue>) {
        let mut profile = Profile::default();
        let mut issues = Vec::new();
        for (idx, raw) in text.lines().enumerate() {
            let line_no = idx + 1;
            let line = raw.trim();
            if line.is_empty() || line.starts_with("//") || line.starts_with('#') {
                continue;
            }
            let Some((head, command)) = line.split_once(':') else {
                issues.push(ParseIssue { line: line_no, message: "missing ':'".into() });
                continue;
            };
            let command = command.trim().to_string();
            let (directive, title) = match head.split_once('@') {
                Some((d, t)) => (d.trim(), t.trim().to_string()),
                None => (head.trim(), String::new()),
            };
            let directive = tokenize(directive).join(" ").to_ascii_lowercase();
            if directive.is_empty() {
                issues.push(ParseIssue { line: line_no, message: "missing words before ':'".into() });
                continue;
            }

            match directive.as_str() {
                "title" => {
                    if !command.is_empty() {
                        profile.title = command;
                    }
                    continue;
                }
                "process" => {
                    profile.processes = tokenize(&command);
                    continue;
                }
                "icon" => {
                    profile.icon = Some(command);
                    continue;
                }
                "mouse speed" | "mouse acceleration" | "mouse wheel speed" => {
                    match command.parse::<f32>() {
                        Ok(v) => match directive.as_str() {
                            "mouse speed" => profile.mouse_speed = Some(v),
                            "mouse acceleration" => profile.mouse_acceleration = Some(v),
                            _ => profile.mouse_wheel_speed = Some(v),
                        },
                        Err(_) => issues.push(ParseIssue { line: line_no, message: format!("'{command}' is not a number") }),
                    }
                    continue;
                }
                "workshop id" => continue,
                _ => {}
            }

            // Layer prefixes, then the input name.
            let mut mods = Mods::NONE;
            let mut words: &str = &directive;
            loop {
                let (first, rest) = words.split_once(' ').unwrap_or((words, ""));
                match Mods::from_name(first) {
                    Some(m) if !rest.is_empty() => {
                        mods |= m;
                        words = rest;
                    }
                    _ => break,
                }
            }
            match Input::from_directive(words) {
                Some(input) => profile.bindings.push(Binding { input, mods, title, command }),
                None => issues.push(ParseIssue { line: line_no, message: format!("unknown directive '{directive}'") }),
            }
        }
        (profile, issues)
    }

    pub fn to_text(&self) -> String {
        let mut lines = Vec::new();
        if !self.processes.is_empty() {
            lines.push(format!("process: {}", self.processes.iter().map(|p| quote(p)).collect::<Vec<_>>().join(" ")));
        }
        if !self.title.trim().is_empty() {
            lines.push(format!("title: {}", self.title.trim()));
        }
        if let Some(v) = self.mouse_speed {
            lines.push(format!("mouse speed: {v}"));
        }
        if let Some(v) = self.mouse_acceleration {
            lines.push(format!("mouse acceleration: {v}"));
        }
        if let Some(v) = self.mouse_wheel_speed {
            lines.push(format!("mouse wheel speed: {v}"));
        }
        for b in &self.bindings {
            lines.push(b.to_line());
        }
        if let Some(icon) = &self.icon {
            lines.push(format!("icon: {icon}"));
        }
        lines.push(String::new());
        lines.join("\n")
    }

    pub fn load(path: &Path) -> std::io::Result<(Profile, Vec<ParseIssue>)> {
        let text = std::fs::read_to_string(path)?;
        Ok(Profile::parse(&text))
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, self.to_text())
    }

    /// All commands bound to an input on a layer (several are allowed; later
    /// lines override earlier ones at runtime).
    pub fn get(&self, input: Input, mods: Mods) -> Option<&Binding> {
        self.bindings.iter().rev().find(|b| b.input == input && b.mods == mods)
    }

    pub fn set(&mut self, input: Input, mods: Mods, command: Option<(String, String)>) {
        self.bindings.retain(|b| !(b.input == input && b.mods == mods));
        if let Some((command, title)) = command {
            self.bindings.push(Binding { input, mods, title, command });
        }
        self.sort();
    }

    pub fn sort(&mut self) {
        self.bindings.sort_by_key(|b| (b.mods, b.input));
    }

    /// Overlay `other` on top of `self` (used to apply user files over defaults).
    pub fn merged_over(base: &[Binding], overrides: &[Binding]) -> Vec<Binding> {
        let mut out: Vec<Binding> =
            base.iter().filter(|b| !overrides.iter().any(|o| o.input == b.input && o.mods == b.mods)).cloned().collect();
        out.extend(overrides.iter().cloned());
        out
    }
}

/// The default "mouse mode" profile used on the desktop.
pub fn default_desktop_profile() -> Profile {
    use Input::*;
    let mut b = vec![
        Binding::new(A, "mouse left"),
        Binding::new(B, "key back"),
        Binding::new(X, "mouse right"),
        Binding::new(Y, "key MediaPlayPause norepeat"),
        Binding::new(DPadLeft, "key left"),
        Binding::new(DPadRight, "key right"),
        Binding::new(DPadUp, "key up"),
        Binding::new(DPadDown, "key down"),
        Binding::new(LeftShoulder, "key MediaPreviousTrack norepeat"),
        Binding::new(RightShoulder, "key MediaNextTrack norepeat"),
        Binding::new(LeftThumb, "virtualkeyboard show"),
        Binding::new(RightThumb, "mouse middle"),
        Binding::new(LeftTrigger, "key lcontrolkey norepeat"),
        Binding::new(RightTrigger, "key lshiftkey norepeat"),
        Binding::new(LeftStick, "mouse movement"),
        Binding::new(RightStick, "mouse scroll"),
        Binding::new(Start, "key enter norepeat"),
        Binding::new(Back, "modifier back"),
        Binding::new(Guide, "key LWin norepeat"),
        Binding::new(X, "cmd keyCombo LWin M").with_mods(Mods::BACK),
        Binding::new(RightShoulder, "cmd keyCombo LMenu Tab").with_mods(Mods::BACK),
        Binding::new(DPadUp, "key VolumeUp").with_mods(Mods::BACK),
        Binding::new(DPadDown, "key VolumeDown").with_mods(Mods::BACK),
        Binding::new(B, "key escape norepeat").with_mods(Mods::BACK),
        Binding::new(RightThumb, "cmd togglehelp").with_mods(Mods::BACK),
        Binding::new(LeftTrigger, "mouse scaler 0.25").with_mods(Mods::BACK),
    ];
    if cfg!(target_os = "windows") {
        b.push(Binding::new(A, "cmd process displayswitch.exe /external").with_mods(Mods::BACK));
        b.push(Binding::new(Y, "cmd process displayswitch.exe /internal").with_mods(Mods::BACK));
    } else {
        b.push(Binding::new(Y, "key VolumeMute norepeat").with_mods(Mods::BACK));
    }
    let mut p = Profile { title: "Desktop".into(), bindings: b, ..Default::default() };
    p.sort();
    p
}

/// Bindings used while the on-screen keyboard is open.
pub fn default_keyboard_profile() -> Profile {
    use Input::*;
    let b = vec![
        Binding::new(A, "virtualkeyboard select"),
        Binding::new(B, "key OemPeriod"),
        Binding::new(X, "key back"),
        Binding::new(Y, "key space"),
        Binding::new(DPadLeft, "key left"),
        Binding::new(DPadRight, "key right"),
        Binding::new(DPadUp, "key up"),
        Binding::new(DPadDown, "key down"),
        Binding::new(LeftShoulder, "key back"),
        Binding::new(RightShoulder, "key space"),
        Binding::new(LeftThumb, "virtualkeyboard hide"),
        Binding::new(RightThumb, "virtualkeyboard language"),
        Binding::new(LeftTrigger, "virtualkeyboard altgr"),
        Binding::new(RightTrigger, "virtualkeyboard shift"),
        Binding::new(Start, "key enter norepeat"),
        Binding::new(Back, "modifier back"),
        Binding::new(Guide, "virtualkeyboard hide"),
        Binding::new(LeftStick, "virtualkeyboard move"),
        Binding::new(RightStick, "mouse movement"),
        Binding::new(RightThumb, "cmd togglehelp").with_mods(Mods::BACK),
        Binding::new(B, "key escape norepeat").with_mods(Mods::BACK),
    ];
    let mut p = Profile { title: "On-screen keyboard".into(), bindings: b, ..Default::default() };
    p.sort();
    p
}

pub struct Preset {
    pub category: &'static str,
    pub title: &'static str,
    pub command: &'static str,
    pub kinds: &'static [InputKind],
}

const BT: &[InputKind] = &[InputKind::Button, InputKind::Trigger];
const ST: &[InputKind] = &[InputKind::Stick];
const TR: &[InputKind] = &[InputKind::Trigger, InputKind::Button];
const ANY: &[InputKind] = &[InputKind::Button, InputKind::Trigger, InputKind::Stick];

/// Actions offered in the binding editor.
pub const PRESETS: &[Preset] = &[
    Preset { category: "General", title: "Do nothing", command: "null", kinds: ANY },
    Preset { category: "Mouse", title: "Left click", command: "mouse left", kinds: BT },
    Preset { category: "Mouse", title: "Right click", command: "mouse right", kinds: BT },
    Preset { category: "Mouse", title: "Middle click", command: "mouse middle", kinds: BT },
    Preset { category: "Mouse", title: "Back button", command: "mouse xbutton1", kinds: BT },
    Preset { category: "Mouse", title: "Forward button", command: "mouse xbutton2", kinds: BT },
    Preset { category: "Mouse", title: "Scroll up", command: "mouse scroll up", kinds: BT },
    Preset { category: "Mouse", title: "Scroll down", command: "mouse scroll down", kinds: BT },
    Preset { category: "Mouse", title: "Precision mode (50%)", command: "mouse scaler 0.5", kinds: TR },
    Preset { category: "Mouse", title: "Precision mode (25%)", command: "mouse scaler 0.25", kinds: TR },
    Preset { category: "Mouse", title: "Turbo mode (200%)", command: "mouse scaler 2", kinds: TR },
    Preset { category: "Mouse", title: "Move cursor", command: "mouse movement", kinds: ST },
    Preset { category: "Mouse", title: "Move cursor (inverted Y)", command: "mouse movement inverted", kinds: ST },
    Preset { category: "Mouse", title: "Scroll wheel", command: "mouse scroll", kinds: ST },
    Preset { category: "Keys", title: "Enter", command: "key enter norepeat", kinds: BT },
    Preset { category: "Keys", title: "Escape", command: "key escape norepeat", kinds: BT },
    Preset { category: "Keys", title: "Backspace", command: "key back", kinds: BT },
    Preset { category: "Keys", title: "Space", command: "key space", kinds: BT },
    Preset { category: "Keys", title: "Tab", command: "key tab", kinds: BT },
    Preset { category: "Keys", title: "Delete", command: "key delete", kinds: BT },
    Preset { category: "Keys", title: "Arrow up", command: "key up", kinds: BT },
    Preset { category: "Keys", title: "Arrow down", command: "key down", kinds: BT },
    Preset { category: "Keys", title: "Arrow left", command: "key left", kinds: BT },
    Preset { category: "Keys", title: "Arrow right", command: "key right", kinds: BT },
    Preset { category: "Keys", title: "Page up", command: "key pageup", kinds: BT },
    Preset { category: "Keys", title: "Page down", command: "key pagedown", kinds: BT },
    Preset { category: "Keys", title: "Home", command: "key home norepeat", kinds: BT },
    Preset { category: "Keys", title: "End", command: "key end norepeat", kinds: BT },
    Preset { category: "Keys", title: "Ctrl", command: "key lcontrolkey norepeat", kinds: BT },
    Preset { category: "Keys", title: "Shift", command: "key lshiftkey norepeat", kinds: BT },
    Preset { category: "Keys", title: "Alt", command: "key lmenu norepeat", kinds: BT },
    Preset { category: "Keys", title: "Super / Windows / Cmd", command: "key LWin norepeat", kinds: BT },
    Preset { category: "Keys", title: "Context menu", command: "key apps norepeat", kinds: BT },
    Preset { category: "Keys", title: "Arrow keys", command: "key Up Down Left Right norepeat", kinds: ST },
    Preset { category: "Keys", title: "WASD keys", command: "key W S A D norepeat", kinds: ST },
    Preset { category: "Media", title: "Play / pause", command: "key MediaPlayPause norepeat", kinds: BT },
    Preset { category: "Media", title: "Next track", command: "key MediaNextTrack norepeat", kinds: BT },
    Preset { category: "Media", title: "Previous track", command: "key MediaPreviousTrack norepeat", kinds: BT },
    Preset { category: "Media", title: "Stop", command: "key MediaStop norepeat", kinds: BT },
    Preset { category: "Media", title: "Volume up", command: "key VolumeUp", kinds: BT },
    Preset { category: "Media", title: "Volume down", command: "key VolumeDown", kinds: BT },
    Preset { category: "Media", title: "Mute", command: "key VolumeMute norepeat", kinds: BT },
    Preset { category: "Browser", title: "Back", command: "key BrowserBack norepeat", kinds: BT },
    Preset { category: "Browser", title: "Forward", command: "key BrowserForward norepeat", kinds: BT },
    Preset { category: "Browser", title: "Refresh", command: "key BrowserRefresh norepeat", kinds: BT },
    Preset { category: "Browser", title: "New tab", command: "cmd keyCombo LControlKey T", kinds: BT },
    Preset { category: "Browser", title: "Close tab", command: "cmd keyCombo LControlKey W", kinds: BT },
    Preset { category: "Browser", title: "Zoom in", command: "cmd keyCombo LControlKey Oemplus", kinds: BT },
    Preset { category: "Browser", title: "Zoom out", command: "cmd keyCombo LControlKey OemMinus", kinds: BT },
    Preset { category: "System", title: "Switch windows", command: "cmd keyCombo LMenu Tab", kinds: BT },
    Preset { category: "System", title: "Show desktop", command: "cmd keyCombo LWin M", kinds: BT },
    Preset { category: "System", title: "Close window", command: "cmd keyCombo LMenu F4", kinds: BT },
    Preset { category: "System", title: "Copy", command: "cmd keyCombo LControlKey C", kinds: BT },
    Preset { category: "System", title: "Paste", command: "cmd keyCombo LControlKey V", kinds: BT },
    Preset { category: "System", title: "Undo", command: "cmd keyCombo LControlKey Z", kinds: BT },
    Preset { category: "System", title: "Steam Big Picture", command: "cmd process steam://open/bigpicture", kinds: BT },
    Preset { category: "System", title: "Open Steam", command: "cmd process steam://open/main", kinds: BT },
    Preset { category: "Lounger", title: "Show keyboard", command: "virtualkeyboard show", kinds: BT },
    Preset { category: "Lounger", title: "Hide keyboard", command: "virtualkeyboard hide", kinds: BT },
    Preset { category: "Lounger", title: "Keyboard: type key", command: "virtualkeyboard select", kinds: BT },
    Preset { category: "Lounger", title: "Keyboard: shift", command: "virtualkeyboard shift", kinds: BT },
    Preset { category: "Lounger", title: "Keyboard: symbols", command: "virtualkeyboard altgr", kinds: BT },
    Preset { category: "Lounger", title: "Keyboard: switch page", command: "virtualkeyboard language", kinds: BT },
    Preset { category: "Lounger", title: "Keyboard: pick key", command: "virtualkeyboard move", kinds: ST },
    Preset { category: "Lounger", title: "Toggle help overlay", command: "cmd togglehelp", kinds: BT },
    Preset { category: "Lounger", title: "Hold for Back layer", command: "modifier back", kinds: BT },
    Preset { category: "Lounger", title: "Hold for Alt 1 layer", command: "modifier alt1", kinds: BT },
    Preset { category: "Lounger", title: "Hold for Alt 2 layer", command: "modifier alt2", kinds: BT },
];

/// Look up a friendly name for a command, comparing token by token.
pub fn preset_title(command: &str) -> Option<&'static str> {
    let toks: Vec<String> = tokenize(command).into_iter().map(|t| t.to_ascii_lowercase()).collect();
    PRESETS
        .iter()
        .find(|p| {
            let pt: Vec<String> = tokenize(p.command).into_iter().map(|t| t.to_ascii_lowercase()).collect();
            pt == toks
        })
        .map(|p| p.title)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizer_handles_quotes_and_comments() {
        assert_eq!(tokenize(r#"cmd process "C:\Program Files\x.exe" -a // hi"#), vec!["cmd", "process", r"C:\Program Files\x.exe", "-a"]);
        assert_eq!(tokenize(r#"str "say \"hi\"""#), vec!["str", "say \"hi\""]);
    }

    #[test]
    fn parses_controller_companion_profile() {
        let text = "process: game.exe \"My Game.exe\"\ntitle: My Game\nmouse speed: 900\n\
                    a @ Jump: key space\nback x: cmd keyCombo LWin M\nalt1 back dpad up: key VolumeUp\n\
                    left stick: mouse movement\nnonsense: x\n";
        let (p, issues) = Profile::parse(text);
        assert_eq!(p.title, "My Game");
        assert_eq!(p.processes, vec!["game.exe", "My Game.exe"]);
        assert_eq!(p.mouse_speed, Some(900.0));
        assert_eq!(p.bindings.len(), 4);
        assert_eq!(p.bindings[0].title, "Jump");
        assert_eq!(p.bindings[1].mods, Mods::BACK);
        assert_eq!(p.bindings[2].mods, Mods::ALT1 | Mods::BACK);
        assert_eq!(issues.len(), 1);
    }

    #[test]
    fn round_trips_text() {
        let p = default_desktop_profile();
        let (q, issues) = Profile::parse(&p.to_text());
        assert!(issues.is_empty(), "{issues:?}");
        assert_eq!(p.bindings, q.bindings);
    }

    #[test]
    fn backbutton_is_input_not_layer() {
        let (p, _) = Profile::parse("backbutton: modifier back\nback backbutton: null\n");
        assert_eq!(p.bindings[0].input, Input::Back);
        assert_eq!(p.bindings[0].mods, Mods::NONE);
        assert_eq!(p.bindings[1].mods, Mods::BACK);
    }
}
