//! Controller input through gilrs (XInput/WGI on Windows, IOKit on macOS,
//! evdev on Linux). All connected pads are merged into one state.

use gilrs::{Axis, Button, GamepadId, Gilrs};
use serde::{Deserialize, Serialize};

use crate::model::{Buttons, PadState, Vec2, apply_radial_dead_zone};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PadInfo {
    pub name: String,
    pub battery: Option<u8>,
}

pub struct InputReader {
    gilrs: Option<Gilrs>,
    pub error: Option<String>,
    /// Per-pad button state this tick and last tick, for edge detection.
    per_pad: Vec<(GamepadId, Buttons, Buttons)>,
}

const BUTTON_MAP: [(Button, Buttons); 15] = [
    (Button::South, Buttons::A),
    (Button::East, Buttons::B),
    (Button::West, Buttons::X),
    (Button::North, Buttons::Y),
    (Button::DPadUp, Buttons::DPAD_UP),
    (Button::DPadDown, Buttons::DPAD_DOWN),
    (Button::DPadLeft, Buttons::DPAD_LEFT),
    (Button::DPadRight, Buttons::DPAD_RIGHT),
    (Button::LeftTrigger, Buttons::LEFT_SHOULDER),
    (Button::RightTrigger, Buttons::RIGHT_SHOULDER),
    (Button::LeftThumb, Buttons::LEFT_THUMB),
    (Button::RightThumb, Buttons::RIGHT_THUMB),
    (Button::Start, Buttons::START),
    (Button::Select, Buttons::BACK),
    (Button::Mode, Buttons::GUIDE),
];

impl InputReader {
    pub fn new() -> Self {
        match Gilrs::new() {
            Ok(g) => Self { gilrs: Some(g), error: None, per_pad: Vec::new() },
            Err(gilrs::Error::NotImplemented(g)) => {
                Self { gilrs: Some(g), error: Some("Controller input is not supported on this platform".into()), per_pad: Vec::new() }
            }
            Err(e) => Self { gilrs: None, error: Some(format!("Could not initialize controller input: {e}")), per_pad: Vec::new() },
        }
    }

    /// Drain pending events and return the merged state.
    pub fn poll(&mut self, left_dz: f32, right_dz: f32) -> PadState {
        let Some(g) = &mut self.gilrs else { return PadState::default() };
        while g.next_event().is_some() {}

        let mut merged = PadState::default();
        let mut seen = Vec::new();
        for (id, pad) in g.gamepads() {
            if !pad.is_connected() {
                continue;
            }
            let mut s = PadState { connected: true, ..Default::default() };
            for (b, mask) in BUTTON_MAP {
                if pad.is_pressed(b) {
                    s.buttons.insert(mask);
                }
            }
            // Some drivers report the d-pad as a hat axis.
            let (hx, hy) = (pad.value(Axis::DPadX), pad.value(Axis::DPadY));
            if hx < -0.5 {
                s.buttons.insert(Buttons::DPAD_LEFT);
            } else if hx > 0.5 {
                s.buttons.insert(Buttons::DPAD_RIGHT);
            }
            if hy > 0.5 {
                s.buttons.insert(Buttons::DPAD_UP);
            } else if hy < -0.5 {
                s.buttons.insert(Buttons::DPAD_DOWN);
            }
            s.raw_left_stick = Vec2::new(pad.value(Axis::LeftStickX), pad.value(Axis::LeftStickY));
            s.raw_right_stick = Vec2::new(pad.value(Axis::RightStickX), pad.value(Axis::RightStickY));
            s.left_stick = apply_radial_dead_zone(s.raw_left_stick, left_dz);
            s.right_stick = apply_radial_dead_zone(s.raw_right_stick, right_dz);
            s.left_trigger = trigger(&pad, Button::LeftTrigger2, Axis::LeftZ);
            s.right_trigger = trigger(&pad, Button::RightTrigger2, Axis::RightZ);

            if merged.connected {
                merged.add(&s);
            } else {
                merged = s;
            }
            seen.push((id, s.buttons));
        }

        // Track previous buttons per pad.
        let mut next = Vec::with_capacity(seen.len());
        for (id, now) in seen {
            let prev = self.per_pad.iter().find(|(i, _, _)| *i == id).map(|(_, n, _)| *n).unwrap_or(now);
            next.push((id, now, prev));
        }
        self.per_pad = next;

        sanitize(&mut merged);
        merged
    }

    /// True when, on any single pad, all of `now_mask` are held this tick and
    /// none of `not_before` were held last tick.
    pub fn chord_pressed(&self, now_mask: Buttons, not_before: Buttons) -> bool {
        self.per_pad.iter().any(|(_, now, prev)| now.contains(now_mask) && !prev.intersects(not_before))
    }

    pub fn pads(&self) -> Vec<PadInfo> {
        let Some(g) = &self.gilrs else { return Vec::new() };
        g.gamepads()
            .filter(|(_, p)| p.is_connected())
            .map(|(_, p)| PadInfo {
                name: p.name().to_string(),
                battery: match p.power_info() {
                    gilrs::PowerInfo::Discharging(l) | gilrs::PowerInfo::Charging(l) => Some(l),
                    gilrs::PowerInfo::Charged => Some(100),
                    _ => None,
                },
            })
            .collect()
    }
}

fn trigger(pad: &gilrs::Gamepad<'_>, button: Button, axis: Axis) -> f32 {
    let mut v = pad.button_data(button).map(|d| d.value()).unwrap_or(0.0);
    if v == 0.0 && pad.is_pressed(button) {
        v = 1.0;
    }
    // A few mappings expose analog triggers as Z axes ranging -1..1.
    if let Some(a) = pad.axis_data(axis) {
        let z = a.value();
        if z > v {
            v = z;
        }
    }
    v.clamp(0.0, 1.0)
}

fn sanitize(s: &mut PadState) {
    let fix = |v: &mut f32| {
        if !v.is_finite() {
            *v = 0.0
        }
    };
    fix(&mut s.left_stick.x);
    fix(&mut s.left_stick.y);
    fix(&mut s.right_stick.x);
    fix(&mut s.right_stick.y);
    fix(&mut s.left_trigger);
    fix(&mut s.right_trigger);
}
