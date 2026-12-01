use enigo::{Axis, Button, Coordinate, Direction, Enigo, Keyboard, Mouse, Settings};

use super::{MouseButton, Output, WHEEL_NOTCH};
use crate::keys::Key;

pub struct NativeOutput {
    enigo: Enigo,
    wheel_remainder: i32,
}

// Enigo holds raw OS handles; it is only ever used from the engine thread.
unsafe impl Send for NativeOutput {}

impl NativeOutput {
    pub fn open() -> Result<Self, String> {
        let enigo = Enigo::new(&Settings::default()).map_err(|e| {
            if cfg!(target_os = "macos") {
                format!(
                    "Could not create the input injector ({e}). Grant Lounger access under System Settings → \
                     Privacy & Security → Accessibility, then restart it."
                )
            } else {
                format!("Could not create the input injector: {e}")
            }
        })?;
        Ok(Self { enigo, wheel_remainder: 0 })
    }
}

fn to_enigo(key: Key) -> Option<enigo::Key> {
    #[cfg(target_os = "windows")]
    {
        // Windows virtual-key codes map 1:1.
        key.windows_vk().map(|vk| enigo::Key::Other(vk as u32))
    }
    #[cfg(not(target_os = "windows"))]
    {
        use enigo::Key as E;
        Some(match key {
            Key::Letter(c) => E::Unicode(c.to_ascii_lowercase()),
            Key::Digit(d) => E::Unicode((b'0' + d) as char),
            Key::F(n) => match n {
                1 => E::F1,
                2 => E::F2,
                3 => E::F3,
                4 => E::F4,
                5 => E::F5,
                6 => E::F6,
                7 => E::F7,
                8 => E::F8,
                9 => E::F9,
                10 => E::F10,
                11 => E::F11,
                12 => E::F12,
                13 => E::F13,
                14 => E::F14,
                15 => E::F15,
                16 => E::F16,
                17 => E::F17,
                18 => E::F18,
                19 => E::F19,
                20 => E::F20,
                _ => return None,
            },
            Key::Numpad(n) => match n {
                0 => E::Numpad0,
                1 => E::Numpad1,
                2 => E::Numpad2,
                3 => E::Numpad3,
                4 => E::Numpad4,
                5 => E::Numpad5,
                6 => E::Numpad6,
                7 => E::Numpad7,
                8 => E::Numpad8,
                _ => E::Numpad9,
            },
            Key::NumpadAdd => E::Add,
            Key::NumpadSubtract => E::Subtract,
            Key::NumpadMultiply => E::Multiply,
            Key::NumpadDivide => E::Divide,
            Key::NumpadDecimal => E::Decimal,
            Key::Enter => E::Return,
            Key::Escape => E::Escape,
            Key::Backspace => E::Backspace,
            Key::Tab => E::Tab,
            Key::Space => E::Space,
            Key::Left => E::LeftArrow,
            Key::Right => E::RightArrow,
            Key::Up => E::UpArrow,
            Key::Down => E::DownArrow,
            Key::Home => E::Home,
            Key::End => E::End,
            Key::PageUp => E::PageUp,
            Key::PageDown => E::PageDown,
            Key::Insert => E::Help,
            Key::Delete => E::Delete,
            Key::LShift => E::LShift,
            Key::RShift => E::RShift,
            Key::LCtrl => E::LControl,
            Key::RCtrl => E::RControl,
            Key::LAlt => E::Alt,
            Key::RAlt => E::Option,
            Key::LMeta | Key::RMeta => E::Meta,
            Key::CapsLock => E::CapsLock,
            Key::MediaPlayPause => E::MediaPlayPause,
            Key::MediaNext => E::MediaNextTrack,
            Key::MediaPrev => E::MediaPrevTrack,
            Key::VolumeUp => E::VolumeUp,
            Key::VolumeDown => E::VolumeDown,
            Key::VolumeMute => E::VolumeMute,
            other => E::Unicode(other.to_char_us(false)?),
        })
    }
}

impl Output for NativeOutput {
    fn key(&mut self, key: Key, down: bool) {
        let Some(k) = to_enigo(key) else {
            log::warn!("key {key:?} is not supported on this platform");
            return;
        };
        let dir = if down { Direction::Press } else { Direction::Release };
        if let Err(e) = self.enigo.key(k, dir) {
            log::warn!("key event failed: {e}");
        }
    }

    fn button(&mut self, button: MouseButton, down: bool) {
        let b = match button {
            MouseButton::Left => Button::Left,
            MouseButton::Right => Button::Right,
            MouseButton::Middle => Button::Middle,
            MouseButton::Back => Button::Back,
            MouseButton::Forward => Button::Forward,
        };
        let dir = if down { Direction::Press } else { Direction::Release };
        if let Err(e) = self.enigo.button(b, dir) {
            log::warn!("mouse button failed: {e}");
        }
    }

    fn move_relative(&mut self, dx: i32, dy: i32) {
        if dx == 0 && dy == 0 {
            return;
        }
        if let Err(e) = self.enigo.move_mouse(dx, dy, Coordinate::Rel) {
            log::warn!("mouse move failed: {e}");
        }
    }

    fn scroll(&mut self, units: i32) {
        self.wheel_remainder += units;
        let notches = self.wheel_remainder / WHEEL_NOTCH;
        if notches != 0 {
            self.wheel_remainder -= notches * WHEEL_NOTCH;
            // enigo: positive length scrolls down.
            if let Err(e) = self.enigo.scroll(-notches, Axis::Vertical) {
                log::warn!("scroll failed: {e}");
            }
        }
    }

    fn type_char(&mut self, c: char) {
        if let Err(e) = self.enigo.text(&c.to_string()) {
            log::warn!("typing failed: {e}");
        }
    }

    fn backend_name(&self) -> &'static str {
        if cfg!(target_os = "windows") { "SendInput" } else { "CGEvent" }
    }
}
