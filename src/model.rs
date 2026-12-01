//! Core controller data types shared by the engine and the UI.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Vec2 = Vec2 { x: 0.0, y: 0.0 };

    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    pub fn is_zero(self) -> bool {
        self.x == 0.0 && self.y == 0.0
    }
}

/// Button bit set. Bit values follow the XInput layout so profiles and
/// state snapshots stay easy to reason about.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Buttons(pub u16);

impl Buttons {
    pub const NONE: Buttons = Buttons(0);
    pub const DPAD_UP: Buttons = Buttons(0x0001);
    pub const DPAD_DOWN: Buttons = Buttons(0x0002);
    pub const DPAD_LEFT: Buttons = Buttons(0x0004);
    pub const DPAD_RIGHT: Buttons = Buttons(0x0008);
    pub const START: Buttons = Buttons(0x0010);
    pub const BACK: Buttons = Buttons(0x0020);
    pub const LEFT_THUMB: Buttons = Buttons(0x0040);
    pub const RIGHT_THUMB: Buttons = Buttons(0x0080);
    pub const LEFT_SHOULDER: Buttons = Buttons(0x0100);
    pub const RIGHT_SHOULDER: Buttons = Buttons(0x0200);
    pub const GUIDE: Buttons = Buttons(0x0400);
    pub const A: Buttons = Buttons(0x1000);
    pub const B: Buttons = Buttons(0x2000);
    pub const X: Buttons = Buttons(0x4000);
    pub const Y: Buttons = Buttons(0x8000);

    pub fn contains(self, other: Buttons) -> bool {
        self.0 & other.0 == other.0
    }

    pub fn intersects(self, other: Buttons) -> bool {
        self.0 & other.0 != 0
    }

    pub fn insert(&mut self, other: Buttons) {
        self.0 |= other.0;
    }
}

impl std::ops::BitOr for Buttons {
    type Output = Buttons;
    fn bitor(self, rhs: Buttons) -> Buttons {
        Buttons(self.0 | rhs.0)
    }
}

/// Binding layers. A layer is active while its modifier binding is held.
/// Higher bits win when several layers bind the same input, matching the
/// original precedence (alt1 > alt2 > ... > alt7 > back).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Mods(pub u16);

impl Mods {
    pub const NONE: Mods = Mods(0);
    pub const BACK: Mods = Mods(0x01);
    pub const ALT7: Mods = Mods(0x02);
    pub const ALT6: Mods = Mods(0x04);
    pub const ALT5: Mods = Mods(0x08);
    pub const ALT4: Mods = Mods(0x10);
    pub const ALT3: Mods = Mods(0x20);
    pub const ALT2: Mods = Mods(0x40);
    pub const ALT1: Mods = Mods(0x80);

    /// Layers in the order they are written in profile files.
    pub const NAMED: [(Mods, &'static str); 8] = [
        (Mods::ALT1, "alt1"),
        (Mods::ALT2, "alt2"),
        (Mods::ALT3, "alt3"),
        (Mods::ALT4, "alt4"),
        (Mods::ALT5, "alt5"),
        (Mods::ALT6, "alt6"),
        (Mods::ALT7, "alt7"),
        (Mods::BACK, "back"),
    ];

    pub fn is_none(self) -> bool {
        self.0 == 0
    }

    pub fn intersects(self, other: Mods) -> bool {
        self.0 & other.0 != 0
    }

    pub fn from_name(name: &str) -> Option<Mods> {
        Mods::NAMED.iter().find(|(_, n)| n.eq_ignore_ascii_case(name)).map(|(m, _)| *m)
    }

    /// Space separated names, e.g. `"alt1 back"`.
    pub fn to_names(self) -> String {
        Mods::NAMED.iter().filter(|(m, _)| self.0 & m.0 != 0).map(|(_, n)| *n).collect::<Vec<_>>().join(" ")
    }

    pub fn label(self) -> String {
        if self.is_none() {
            return "Base".to_string();
        }
        Mods::NAMED
            .iter()
            .filter(|(m, _)| self.0 & m.0 != 0)
            .map(|(_, n)| match *n {
                "back" => "Back".to_string(),
                other => format!("Alt {}", &other[3..]),
            })
            .collect::<Vec<_>>()
            .join(" + ")
    }
}

impl std::ops::BitOr for Mods {
    type Output = Mods;
    fn bitor(self, rhs: Mods) -> Mods {
        Mods(self.0 | rhs.0)
    }
}

impl std::ops::BitOrAssign for Mods {
    fn bitor_assign(&mut self, rhs: Mods) {
        self.0 |= rhs.0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputKind {
    Button,
    Stick,
    Trigger,
}

/// Every bindable controller input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Input {
    A,
    B,
    X,
    Y,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
    LeftShoulder,
    RightShoulder,
    LeftTrigger,
    RightTrigger,
    LeftThumb,
    RightThumb,
    LeftStick,
    RightStick,
    Start,
    Back,
    Guide,
}

impl Input {
    pub const ALL: [Input; 19] = [
        Input::A,
        Input::B,
        Input::X,
        Input::Y,
        Input::DPadUp,
        Input::DPadDown,
        Input::DPadLeft,
        Input::DPadRight,
        Input::LeftShoulder,
        Input::RightShoulder,
        Input::LeftTrigger,
        Input::RightTrigger,
        Input::LeftThumb,
        Input::RightThumb,
        Input::LeftStick,
        Input::RightStick,
        Input::Start,
        Input::Back,
        Input::Guide,
    ];

    /// Name used in profile files (compatible with Controller Companion `.cfg` files).
    pub fn directive(self) -> &'static str {
        match self {
            Input::A => "a",
            Input::B => "b",
            Input::X => "x",
            Input::Y => "y",
            Input::DPadUp => "dpad up",
            Input::DPadDown => "dpad down",
            Input::DPadLeft => "dpad left",
            Input::DPadRight => "dpad right",
            Input::LeftShoulder => "left shoulder",
            Input::RightShoulder => "right shoulder",
            Input::LeftTrigger => "left trigger",
            Input::RightTrigger => "right trigger",
            Input::LeftThumb => "left thumb",
            Input::RightThumb => "right thumb",
            Input::LeftStick => "left stick",
            Input::RightStick => "right stick",
            Input::Start => "start",
            Input::Back => "backbutton",
            Input::Guide => "guide",
        }
    }

    pub fn from_directive(s: &str) -> Option<Input> {
        Input::ALL.iter().copied().find(|i| i.directive() == s)
    }

    pub fn label(self) -> &'static str {
        match self {
            Input::A => "A",
            Input::B => "B",
            Input::X => "X",
            Input::Y => "Y",
            Input::DPadUp => "D-pad Up",
            Input::DPadDown => "D-pad Down",
            Input::DPadLeft => "D-pad Left",
            Input::DPadRight => "D-pad Right",
            Input::LeftShoulder => "Left Bumper",
            Input::RightShoulder => "Right Bumper",
            Input::LeftTrigger => "Left Trigger",
            Input::RightTrigger => "Right Trigger",
            Input::LeftThumb => "Left Stick Click",
            Input::RightThumb => "Right Stick Click",
            Input::LeftStick => "Left Stick",
            Input::RightStick => "Right Stick",
            Input::Start => "Start / Menu",
            Input::Back => "Back / View",
            Input::Guide => "Guide / Home",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Input::A => "A",
            Input::B => "B",
            Input::X => "X",
            Input::Y => "Y",
            Input::DPadUp => "↑",
            Input::DPadDown => "↓",
            Input::DPadLeft => "←",
            Input::DPadRight => "→",
            Input::LeftShoulder => "LB",
            Input::RightShoulder => "RB",
            Input::LeftTrigger => "LT",
            Input::RightTrigger => "RT",
            Input::LeftThumb => "LS",
            Input::RightThumb => "RS",
            Input::LeftStick => "L",
            Input::RightStick => "R",
            Input::Start => "Start",
            Input::Back => "Back",
            Input::Guide => "Guide",
        }
    }

    pub fn kind(self) -> InputKind {
        match self {
            Input::LeftStick | Input::RightStick => InputKind::Stick,
            Input::LeftTrigger | Input::RightTrigger => InputKind::Trigger,
            _ => InputKind::Button,
        }
    }

    pub fn button(self) -> Option<Buttons> {
        Some(match self {
            Input::A => Buttons::A,
            Input::B => Buttons::B,
            Input::X => Buttons::X,
            Input::Y => Buttons::Y,
            Input::DPadUp => Buttons::DPAD_UP,
            Input::DPadDown => Buttons::DPAD_DOWN,
            Input::DPadLeft => Buttons::DPAD_LEFT,
            Input::DPadRight => Buttons::DPAD_RIGHT,
            Input::LeftShoulder => Buttons::LEFT_SHOULDER,
            Input::RightShoulder => Buttons::RIGHT_SHOULDER,
            Input::LeftThumb => Buttons::LEFT_THUMB,
            Input::RightThumb => Buttons::RIGHT_THUMB,
            Input::Start => Buttons::START,
            Input::Back => Buttons::BACK,
            Input::Guide => Buttons::GUIDE,
            _ => return None,
        })
    }
}

/// Aggregated, dead-zone-filtered state of all connected controllers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PadState {
    pub connected: bool,
    pub buttons: Buttons,
    pub left_stick: Vec2,
    pub right_stick: Vec2,
    pub left_trigger: f32,
    pub right_trigger: f32,
    /// Stick positions before the dead zone, for tuning it in Settings.
    #[serde(default)]
    pub raw_left_stick: Vec2,
    #[serde(default)]
    pub raw_right_stick: Vec2,
}

impl PadState {
    /// Combine another controller into this one: axes add and clamp, buttons OR.
    pub fn add(&mut self, other: &PadState) {
        let c = |v: f32| v.clamp(-1.0, 1.0);
        self.left_stick = Vec2::new(c(self.left_stick.x + other.left_stick.x), c(self.left_stick.y + other.left_stick.y));
        self.right_stick = Vec2::new(c(self.right_stick.x + other.right_stick.x), c(self.right_stick.y + other.right_stick.y));
        self.raw_left_stick =
            Vec2::new(c(self.raw_left_stick.x + other.raw_left_stick.x), c(self.raw_left_stick.y + other.raw_left_stick.y));
        self.raw_right_stick =
            Vec2::new(c(self.raw_right_stick.x + other.raw_right_stick.x), c(self.raw_right_stick.y + other.raw_right_stick.y));
        self.left_trigger = (self.left_trigger + other.left_trigger).clamp(0.0, 1.0);
        self.right_trigger = (self.right_trigger + other.right_trigger).clamp(0.0, 1.0);
        self.buttons.insert(other.buttons);
    }

    pub fn is_pressed(&self, input: Input) -> bool {
        match input {
            Input::LeftTrigger => self.left_trigger > 0.2,
            Input::RightTrigger => self.right_trigger > 0.2,
            Input::LeftStick => !self.left_stick.is_zero(),
            Input::RightStick => !self.right_stick.is_zero(),
            other => other.button().is_some_and(|b| self.buttons.contains(b)),
        }
    }
}

/// Radial dead zone with rescaling: values inside `dead_zone` become zero and
/// the remaining range is stretched back to 0..1.
pub fn apply_radial_dead_zone(raw: Vec2, dead_zone: f32) -> Vec2 {
    let mag = raw.length();
    if mag <= dead_zone || mag == 0.0 || !mag.is_finite() {
        return Vec2::ZERO;
    }
    let scaled = ((mag.min(1.0) - dead_zone) / (1.0 - dead_zone)).clamp(0.0, 1.0);
    Vec2::new(raw.x / mag * scaled, raw.y / mag * scaled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dead_zone_zeroes_small_input() {
        assert_eq!(apply_radial_dead_zone(Vec2::new(0.1, 0.1), 0.24), Vec2::ZERO);
    }

    #[test]
    fn dead_zone_rescales_to_full_range() {
        let v = apply_radial_dead_zone(Vec2::new(1.0, 0.0), 0.24);
        assert!((v.x - 1.0).abs() < 1e-6);
    }

    #[test]
    fn mods_round_trip_names() {
        let m = Mods::ALT1 | Mods::BACK;
        assert_eq!(m.to_names(), "alt1 back");
        assert_eq!(Mods::from_name("BACK"), Some(Mods::BACK));
    }
}
