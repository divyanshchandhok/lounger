//! On-screen "spiral" keyboard.
//!
//! Keys are laid out along a spiral that wraps around the stick twice. The
//! stick angle is unwrapped into a continuous rotation, so circling the stick
//! walks through every key; the key closest to the current rotation is
//! selected. Rendering lives in `ui::overlay`; this module is the model.

use serde::{Deserialize, Serialize};

use crate::model::Vec2;

/// Number of full turns the key ring spans.
pub const TURNS: f32 = 2.0;
/// Stick deflection needed before the angle moves the selection.
const ACTIVATION: f32 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Page {
    #[default]
    Letters,
    Symbols,
}

/// One slot: what it types normally, with Shift, and on the symbols layer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    pub normal: char,
    pub shifted: char,
    pub symbol: char,
}

fn letters() -> Vec<Slot> {
    let mut v: Vec<Slot> = ('a'..='z').map(|c| Slot { normal: c, shifted: c.to_ascii_uppercase(), symbol: c }).collect();
    for (n, s) in "1234567890".chars().zip("!@#$%^&*()".chars()) {
        v.push(Slot { normal: n, shifted: s, symbol: s });
    }
    for (n, s) in ".,?!'-".chars().zip(":;/|\"_".chars()) {
        v.push(Slot { normal: n, shifted: s, symbol: s });
    }
    v
}

fn symbols() -> Vec<Slot> {
    "!@#$%^&*()-_=+[]{};:'\",.<>/?\\|`~".chars().map(|c| Slot { normal: c, shifted: c, symbol: c }).collect()
}

#[derive(Clone, Debug)]
pub struct VirtualKeyboard {
    pub visible: bool,
    pub shift: bool,
    pub symbols: bool,
    pub page: Page,
    /// Continuous rotation in turns (unbounded).
    pub rotation: f32,
    pub stick: Vec2,
    slots: Vec<Slot>,
}

impl Default for VirtualKeyboard {
    fn default() -> Self {
        Self { visible: false, shift: false, symbols: false, page: Page::Letters, rotation: 0.0, stick: Vec2::ZERO, slots: letters() }
    }
}

/// Signed shortest difference from `from` to `to` on a circle of length `range`.
pub fn wrapped_diff(from: f32, to: f32, range: f32) -> f32 {
    let half = range * 0.5;
    let d = (to - from + half).rem_euclid(range);
    d - half
}

impl VirtualKeyboard {
    pub fn slots(&self) -> &[Slot] {
        &self.slots
    }

    pub fn cycle_page(&mut self) {
        self.page = match self.page {
            Page::Letters => Page::Symbols,
            Page::Symbols => Page::Letters,
        };
        self.slots = match self.page {
            Page::Letters => letters(),
            Page::Symbols => symbols(),
        };
    }

    pub fn update_stick(&mut self, axes: Vec2) {
        self.stick = axes;
        if axes.length() < ACTIVATION {
            return;
        }
        // 0 = up, increasing clockwise, measured in turns.
        let angle = axes.x.atan2(axes.y) / std::f32::consts::TAU;
        self.rotation += wrapped_diff(self.rotation, angle, 1.0);
    }

    pub fn selected_index(&self) -> usize {
        let n = self.slots.len() as f32;
        let pos = self.rotation.rem_euclid(TURNS) / TURNS * n;
        (pos.round() as usize) % self.slots.len()
    }

    pub fn char_for(&self, slot: &Slot) -> char {
        if self.symbols {
            slot.symbol
        } else if self.shift {
            slot.shifted
        } else {
            slot.normal
        }
    }

    pub fn selected_char(&self) -> Option<char> {
        self.slots.get(self.selected_index()).map(|s| self.char_for(s))
    }

    pub fn reset(&mut self) {
        self.rotation = 0.0;
        self.stick = Vec2::ZERO;
        self.shift = false;
        self.symbols = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapped_diff_takes_short_way() {
        assert!((wrapped_diff(0.9, 0.1, 1.0) - 0.2).abs() < 1e-5);
        assert!((wrapped_diff(0.1, 0.9, 1.0) + 0.2).abs() < 1e-5);
    }

    #[test]
    fn circling_twice_visits_every_key() {
        let mut kb = VirtualKeyboard::default();
        let mut seen = std::collections::HashSet::new();
        for step in 0..=720 {
            let a = step as f32 / 360.0 * std::f32::consts::TAU;
            kb.update_stick(Vec2::new(a.sin(), a.cos()));
            seen.insert(kb.selected_index());
        }
        assert_eq!(seen.len(), kb.slots().len());
    }

    #[test]
    fn every_key_types_something_distinct() {
        let kb = VirtualKeyboard::default();
        for pick in [|s: &Slot| s.normal, |s: &Slot| s.shifted] {
            let mut seen = std::collections::HashSet::new();
            for slot in kb.slots() {
                assert!(seen.insert(pick(slot)), "duplicate key {:?}", pick(slot));
            }
        }
    }

    #[test]
    fn shift_changes_output() {
        let mut kb = VirtualKeyboard::default();
        assert_eq!(kb.selected_char(), Some('a'));
        kb.shift = true;
        assert_eq!(kb.selected_char(), Some('A'));
    }
}
