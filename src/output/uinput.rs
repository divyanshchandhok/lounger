use evdev::uinput::VirtualDevice;
use evdev::{AttributeSet, EventType, InputEvent, KeyCode, RelativeAxisCode};

use super::{MouseButton, Output, WHEEL_NOTCH};
use crate::keys::Key;

const BTN_LEFT: u16 = 0x110;
const BTN_RIGHT: u16 = 0x111;
const BTN_MIDDLE: u16 = 0x112;
const BTN_SIDE: u16 = 0x113;
const BTN_EXTRA: u16 = 0x114;
const KEY_LEFTSHIFT: u16 = 42;

pub struct UinputOutput {
    device: VirtualDevice,
    wheel_remainder: i32,
    warned_chars: bool,
}

impl UinputOutput {
    pub fn open() -> Result<Self, String> {
        let mut keys = AttributeSet::<KeyCode>::new();
        // Every keyboard key code up to KEY_MICMUTE plus F13-F24 etc.
        for code in 1..=248u16 {
            keys.insert(KeyCode::new(code));
        }
        for code in [BTN_LEFT, BTN_RIGHT, BTN_MIDDLE, BTN_SIDE, BTN_EXTRA] {
            keys.insert(KeyCode::new(code));
        }
        let mut axes = AttributeSet::<RelativeAxisCode>::new();
        for axis in [
            RelativeAxisCode::REL_X,
            RelativeAxisCode::REL_Y,
            RelativeAxisCode::REL_WHEEL,
            RelativeAxisCode::REL_HWHEEL,
            RelativeAxisCode::REL_WHEEL_HI_RES,
            RelativeAxisCode::REL_HWHEEL_HI_RES,
        ] {
            axes.insert(axis);
        }

        let device = VirtualDevice::builder()
            .and_then(|b| b.name("Lounger Virtual Input").with_keys(&keys))
            .and_then(|b| b.with_relative_axes(&axes))
            .and_then(|b| b.build())
            .map_err(|e| {
                format!(
                    "Could not open /dev/uinput ({e}). Lounger needs write access to it to move the mouse \
                     and type. Fix: run `sudo modprobe uinput`, then add a udev rule such as\n\
                     KERNEL==\"uinput\", SUBSYSTEM==\"misc\", TAG+=\"uaccess\", OPTIONS+=\"static_node=uinput\"\n\
                     to /etc/udev/rules.d/60-lounger.rules and log out and back in. \
                     (Installing Steam's `steam-devices` package also adds this rule.)"
                )
            })?;
        Ok(Self { device, wheel_remainder: 0, warned_chars: false })
    }

    fn emit(&mut self, events: &[InputEvent]) {
        if let Err(e) = self.device.emit(events) {
            log::warn!("uinput emit failed: {e}");
        }
    }

    fn key_code(&mut self, code: u16, down: bool) {
        self.emit(&[InputEvent::new(EventType::KEY.0, code, down as i32)]);
    }
}

impl Output for UinputOutput {
    fn key(&mut self, key: Key, down: bool) {
        match key.evdev_code() {
            Some(code) => self.key_code(code, down),
            None => log::warn!("key {key:?} has no Linux key code"),
        }
    }

    fn button(&mut self, button: MouseButton, down: bool) {
        let code = match button {
            MouseButton::Left => BTN_LEFT,
            MouseButton::Right => BTN_RIGHT,
            MouseButton::Middle => BTN_MIDDLE,
            MouseButton::Back => BTN_SIDE,
            MouseButton::Forward => BTN_EXTRA,
        };
        self.key_code(code, down);
    }

    fn move_relative(&mut self, dx: i32, dy: i32) {
        if dx == 0 && dy == 0 {
            return;
        }
        let mut events = Vec::with_capacity(2);
        if dx != 0 {
            events.push(InputEvent::new(EventType::RELATIVE.0, RelativeAxisCode::REL_X.0, dx));
        }
        if dy != 0 {
            events.push(InputEvent::new(EventType::RELATIVE.0, RelativeAxisCode::REL_Y.0, dy));
        }
        self.emit(&events);
    }

    fn scroll(&mut self, units: i32) {
        if units == 0 {
            return;
        }
        // High resolution wheel for smooth scrolling, plus the classic notch
        // event every 120 units for clients that only read REL_WHEEL.
        let mut events = vec![InputEvent::new(EventType::RELATIVE.0, RelativeAxisCode::REL_WHEEL_HI_RES.0, units)];
        self.wheel_remainder += units;
        let notches = self.wheel_remainder / WHEEL_NOTCH;
        if notches != 0 {
            self.wheel_remainder -= notches * WHEEL_NOTCH;
            events.push(InputEvent::new(EventType::RELATIVE.0, RelativeAxisCode::REL_WHEEL.0, notches));
        }
        self.emit(&events);
    }

    fn type_char(&mut self, c: char) {
        let Some((key, shift)) = Key::from_char_us(c) else {
            if !self.warned_chars {
                log::warn!("cannot type {c:?} through uinput (only US-layout ASCII is supported)");
                self.warned_chars = true;
            }
            return;
        };
        let Some(code) = key.evdev_code() else { return };
        if shift {
            self.key_code(KEY_LEFTSHIFT, true);
        }
        self.key_code(code, true);
        self.key_code(code, false);
        if shift {
            self.key_code(KEY_LEFTSHIFT, false);
        }
    }

    fn backend_name(&self) -> &'static str {
        "uinput (Wayland + X11)"
    }
}
