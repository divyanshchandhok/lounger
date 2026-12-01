//! Synthetic mouse and keyboard output.
//!
//! * Linux: a uinput virtual device. Works on every Wayland compositor and on
//!   X11 because events enter the kernel input stack like a real device.
//! * Windows / macOS: `enigo` (SendInput / CGEvent).

use crate::keys::Key;

#[cfg(not(target_os = "linux"))]
mod native;
#[cfg(target_os = "linux")]
mod uinput;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

/// Mouse wheel units: 120 = one notch (Windows `WHEEL_DELTA`). Positive scrolls up.
pub const WHEEL_NOTCH: i32 = 120;

pub trait Output: Send {
    fn key(&mut self, key: Key, down: bool);
    fn button(&mut self, button: MouseButton, down: bool);
    fn move_relative(&mut self, dx: i32, dy: i32);
    /// Vertical scroll in 1/120 notch units, positive = up.
    fn scroll(&mut self, units: i32);
    /// Type one character, using whatever the platform supports best.
    fn type_char(&mut self, c: char);
    fn backend_name(&self) -> &'static str;
}

/// Swallows everything. Used when the real backend could not be opened so the
/// rest of the app (UI, visualizer, profile editing) still works.
pub struct NullOutput;

impl Output for NullOutput {
    fn key(&mut self, _: Key, _: bool) {}
    fn button(&mut self, _: MouseButton, _: bool) {}
    fn move_relative(&mut self, _: i32, _: i32) {}
    fn scroll(&mut self, _: i32) {}
    fn type_char(&mut self, _: char) {}
    fn backend_name(&self) -> &'static str {
        "none"
    }
}

/// Open the platform output backend. On failure returns a human readable
/// explanation, including how to fix it.
pub fn open() -> Result<Box<dyn Output>, String> {
    #[cfg(target_os = "linux")]
    {
        uinput::UinputOutput::open().map(|o| Box::new(o) as Box<dyn Output>)
    }
    #[cfg(not(target_os = "linux"))]
    {
        native::NativeOutput::open().map(|o| Box::new(o) as Box<dyn Output>)
    }
}
