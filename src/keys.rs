//! Platform-neutral key identifiers.
//!
//! Key names in profiles follow the Windows Forms `Keys` enum used by
//! Controller Companion profiles (`LControlKey`, `OemPeriod`, `Back`, ...), so
//! existing `.cfg` files load unchanged. Friendlier aliases (`ctrl`, `alt`,
//! `super`, `enter`, ...) are accepted too.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// `'A'..='Z'`
    Letter(char),
    /// `0..=9` on the main row
    Digit(u8),
    /// `1..=24`
    F(u8),
    /// `0..=9` on the numeric keypad
    Numpad(u8),
    NumpadAdd,
    NumpadSubtract,
    NumpadMultiply,
    NumpadDivide,
    NumpadDecimal,
    Enter,
    Escape,
    Backspace,
    Tab,
    Space,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    Delete,
    LShift,
    RShift,
    LCtrl,
    RCtrl,
    LAlt,
    RAlt,
    LMeta,
    RMeta,
    ContextMenu,
    CapsLock,
    NumLock,
    ScrollLock,
    PrintScreen,
    Pause,
    Semicolon,
    Equals,
    Comma,
    Minus,
    Period,
    Slash,
    Grave,
    LeftBracket,
    Backslash,
    RightBracket,
    Quote,
    IntlBackslash,
    MediaPlayPause,
    MediaNext,
    MediaPrev,
    MediaStop,
    VolumeUp,
    VolumeDown,
    VolumeMute,
    BrowserBack,
    BrowserForward,
    BrowserRefresh,
    BrowserStop,
    BrowserSearch,
    BrowserFavorites,
    BrowserHome,
    LaunchMail,
    LaunchApp1,
    LaunchApp2,
    Sleep,
}

impl Key {
    /// Parse a key name, case-insensitively.
    pub fn parse(name: &str) -> Option<Key> {
        let lower = name.trim().to_ascii_lowercase();
        let s = lower.as_str();

        if s.len() == 1 {
            let c = s.chars().next()?;
            if c.is_ascii_alphabetic() {
                return Some(Key::Letter(c.to_ascii_uppercase()));
            }
            if let Some(d) = c.to_digit(10) {
                return Some(Key::Digit(d as u8));
            }
            if let Some(k) = Key::from_char_us(c).map(|(k, _)| k) {
                return Some(k);
            }
        }
        // D0..D9 (Windows Forms digit names)
        if let Some(rest) = s.strip_prefix('d')
            && rest.len() == 1
            && let Some(d) = rest.chars().next().and_then(|c| c.to_digit(10))
        {
            return Some(Key::Digit(d as u8));
        }
        if let Some(rest) = s.strip_prefix("numpad").or_else(|| s.strip_prefix("kp"))
            && let Ok(d) = rest.parse::<u8>()
            && d <= 9
        {
            return Some(Key::Numpad(d));
        }
        if let Some(rest) = s.strip_prefix('f')
            && let Ok(n) = rest.parse::<u8>()
            && (1..=24).contains(&n)
        {
            return Some(Key::F(n));
        }

        Some(match s {
            "add" | "numpadadd" | "kpplus" => Key::NumpadAdd,
            "subtract" | "numpadsubtract" | "kpminus" => Key::NumpadSubtract,
            "multiply" | "numpadmultiply" => Key::NumpadMultiply,
            "divide" | "numpaddivide" => Key::NumpadDivide,
            "decimal" | "numpaddecimal" => Key::NumpadDecimal,
            "enter" | "return" => Key::Enter,
            "escape" | "esc" => Key::Escape,
            "back" | "backspace" | "bksp" => Key::Backspace,
            "tab" => Key::Tab,
            "space" | "spacebar" => Key::Space,
            "left" => Key::Left,
            "right" => Key::Right,
            "up" => Key::Up,
            "down" => Key::Down,
            "home" => Key::Home,
            "end" => Key::End,
            "pageup" | "prior" | "pgup" => Key::PageUp,
            "pagedown" | "next" | "pgdn" => Key::PageDown,
            "insert" | "ins" => Key::Insert,
            "delete" | "del" => Key::Delete,
            "shift" | "shiftkey" | "lshiftkey" | "lshift" => Key::LShift,
            "rshiftkey" | "rshift" => Key::RShift,
            "control" | "controlkey" | "lcontrolkey" | "ctrl" | "lctrl" | "lcontrol" => Key::LCtrl,
            "rcontrolkey" | "rctrl" | "rcontrol" => Key::RCtrl,
            "menu" | "alt" | "lmenu" | "lalt" => Key::LAlt,
            "rmenu" | "ralt" | "altgr" => Key::RAlt,
            "lwin" | "win" | "super" | "meta" | "lmeta" | "cmd" | "command" | "lsuper" => Key::LMeta,
            "rwin" | "rmeta" | "rsuper" => Key::RMeta,
            "apps" | "contextmenu" | "compose" => Key::ContextMenu,
            "capital" | "capslock" | "caps" => Key::CapsLock,
            "numlock" => Key::NumLock,
            "scroll" | "scrolllock" => Key::ScrollLock,
            "snapshot" | "printscreen" | "print" | "prtsc" => Key::PrintScreen,
            "pause" => Key::Pause,
            "oem1" | "oemsemicolon" | "semicolon" => Key::Semicolon,
            "oemplus" | "equals" | "equal" | "plus" => Key::Equals,
            "oemcomma" | "comma" => Key::Comma,
            "oemminus" | "minus" => Key::Minus,
            "oemperiod" | "period" | "dot" => Key::Period,
            "oem2" | "oemquestion" | "slash" => Key::Slash,
            "oem3" | "oemtilde" | "grave" | "tilde" | "backquote" => Key::Grave,
            "oem4" | "oemopenbrackets" | "leftbracket" | "lbracket" => Key::LeftBracket,
            "oem5" | "oempipe" | "backslash" => Key::Backslash,
            "oem6" | "oemclosebrackets" | "rightbracket" | "rbracket" => Key::RightBracket,
            "oem7" | "oemquotes" | "quote" | "apostrophe" => Key::Quote,
            "oem102" | "oembackslash" | "intlbackslash" => Key::IntlBackslash,
            "mediaplaypause" | "playpause" => Key::MediaPlayPause,
            "medianexttrack" | "nexttrack" => Key::MediaNext,
            "mediaprevioustrack" | "previoustrack" | "prevtrack" => Key::MediaPrev,
            "mediastop" | "stop" => Key::MediaStop,
            "volumeup" => Key::VolumeUp,
            "volumedown" => Key::VolumeDown,
            "volumemute" | "mute" => Key::VolumeMute,
            "browserback" => Key::BrowserBack,
            "browserforward" => Key::BrowserForward,
            "browserrefresh" => Key::BrowserRefresh,
            "browserstop" => Key::BrowserStop,
            "browsersearch" => Key::BrowserSearch,
            "browserfavorites" => Key::BrowserFavorites,
            "browserhome" => Key::BrowserHome,
            "launchmail" | "mail" => Key::LaunchMail,
            "launchapplication1" | "launchapp1" => Key::LaunchApp1,
            "launchapplication2" | "launchapp2" | "calculator" => Key::LaunchApp2,
            "sleep" => Key::Sleep,
            _ => return None,
        })
    }

    /// Map a character to the US-layout key that types it, plus whether
    /// shift is needed.
    pub fn from_char_us(c: char) -> Option<(Key, bool)> {
        if c.is_ascii_lowercase() {
            return Some((Key::Letter(c.to_ascii_uppercase()), false));
        }
        if c.is_ascii_uppercase() {
            return Some((Key::Letter(c), true));
        }
        if let Some(d) = c.to_digit(10) {
            return Some((Key::Digit(d as u8), false));
        }
        Some(match c {
            ' ' => (Key::Space, false),
            '\n' => (Key::Enter, false),
            '\t' => (Key::Tab, false),
            '!' => (Key::Digit(1), true),
            '@' => (Key::Digit(2), true),
            '#' => (Key::Digit(3), true),
            '$' => (Key::Digit(4), true),
            '%' => (Key::Digit(5), true),
            '^' => (Key::Digit(6), true),
            '&' => (Key::Digit(7), true),
            '*' => (Key::Digit(8), true),
            '(' => (Key::Digit(9), true),
            ')' => (Key::Digit(0), true),
            '-' => (Key::Minus, false),
            '_' => (Key::Minus, true),
            '=' => (Key::Equals, false),
            '+' => (Key::Equals, true),
            '[' => (Key::LeftBracket, false),
            '{' => (Key::LeftBracket, true),
            ']' => (Key::RightBracket, false),
            '}' => (Key::RightBracket, true),
            '\\' => (Key::Backslash, false),
            '|' => (Key::Backslash, true),
            ';' => (Key::Semicolon, false),
            ':' => (Key::Semicolon, true),
            '\'' => (Key::Quote, false),
            '"' => (Key::Quote, true),
            ',' => (Key::Comma, false),
            '<' => (Key::Comma, true),
            '.' => (Key::Period, false),
            '>' => (Key::Period, true),
            '/' => (Key::Slash, false),
            '?' => (Key::Slash, true),
            '`' => (Key::Grave, false),
            '~' => (Key::Grave, true),
            _ => return None,
        })
    }

    /// The printable character this key produces on a US layout, if any.
    #[allow(dead_code)]
    pub fn to_char_us(self, shift: bool) -> Option<char> {
        let c = match self {
            Key::Letter(c) => {
                return Some(if shift { c } else { c.to_ascii_lowercase() });
            }
            Key::Digit(d) => {
                if shift {
                    [')', '!', '@', '#', '$', '%', '^', '&', '*', '('][d as usize]
                } else {
                    (b'0' + d) as char
                }
            }
            Key::Space => ' ',
            Key::Minus => {
                if shift {
                    '_'
                } else {
                    '-'
                }
            }
            Key::Equals => {
                if shift {
                    '+'
                } else {
                    '='
                }
            }
            Key::LeftBracket => {
                if shift {
                    '{'
                } else {
                    '['
                }
            }
            Key::RightBracket => {
                if shift {
                    '}'
                } else {
                    ']'
                }
            }
            Key::Backslash => {
                if shift {
                    '|'
                } else {
                    '\\'
                }
            }
            Key::Semicolon => {
                if shift {
                    ':'
                } else {
                    ';'
                }
            }
            Key::Quote => {
                if shift {
                    '"'
                } else {
                    '\''
                }
            }
            Key::Comma => {
                if shift {
                    '<'
                } else {
                    ','
                }
            }
            Key::Period => {
                if shift {
                    '>'
                } else {
                    '.'
                }
            }
            Key::Slash => {
                if shift {
                    '?'
                } else {
                    '/'
                }
            }
            Key::Grave => {
                if shift {
                    '~'
                } else {
                    '`'
                }
            }
            _ => return None,
        };
        Some(c)
    }

    /// Linux evdev key code.
    #[allow(dead_code)]
    pub fn evdev_code(self) -> Option<u16> {
        const LETTERS: [u16; 26] = [30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17, 45, 21, 44];
        Some(match self {
            Key::Letter(c) => LETTERS[(c as u8 - b'A') as usize],
            Key::Digit(0) => 11,
            Key::Digit(d) => 1 + d as u16,
            Key::F(n @ 1..=10) => 58 + n as u16,
            Key::F(11) => 87,
            Key::F(12) => 88,
            Key::F(n @ 13..=24) => 183 + (n as u16 - 13),
            Key::F(_) => return None,
            Key::Numpad(n) => [82, 79, 80, 81, 75, 76, 77, 71, 72, 73][n as usize],
            Key::NumpadAdd => 78,
            Key::NumpadSubtract => 74,
            Key::NumpadMultiply => 55,
            Key::NumpadDivide => 98,
            Key::NumpadDecimal => 83,
            Key::Enter => 28,
            Key::Escape => 1,
            Key::Backspace => 14,
            Key::Tab => 15,
            Key::Space => 57,
            Key::Left => 105,
            Key::Right => 106,
            Key::Up => 103,
            Key::Down => 108,
            Key::Home => 102,
            Key::End => 107,
            Key::PageUp => 104,
            Key::PageDown => 109,
            Key::Insert => 110,
            Key::Delete => 111,
            Key::LShift => 42,
            Key::RShift => 54,
            Key::LCtrl => 29,
            Key::RCtrl => 97,
            Key::LAlt => 56,
            Key::RAlt => 100,
            Key::LMeta => 125,
            Key::RMeta => 126,
            Key::ContextMenu => 127,
            Key::CapsLock => 58,
            Key::NumLock => 69,
            Key::ScrollLock => 70,
            Key::PrintScreen => 99,
            Key::Pause => 119,
            Key::Semicolon => 39,
            Key::Equals => 13,
            Key::Comma => 51,
            Key::Minus => 12,
            Key::Period => 52,
            Key::Slash => 53,
            Key::Grave => 41,
            Key::LeftBracket => 26,
            Key::Backslash => 43,
            Key::RightBracket => 27,
            Key::Quote => 40,
            Key::IntlBackslash => 86,
            Key::MediaPlayPause => 164,
            Key::MediaNext => 163,
            Key::MediaPrev => 165,
            Key::MediaStop => 166,
            Key::VolumeUp => 115,
            Key::VolumeDown => 114,
            Key::VolumeMute => 113,
            Key::BrowserBack => 158,
            Key::BrowserForward => 159,
            Key::BrowserRefresh => 173,
            Key::BrowserStop => 128,
            Key::BrowserSearch => 217,
            Key::BrowserFavorites => 156,
            Key::BrowserHome => 172,
            Key::LaunchMail => 155,
            Key::LaunchApp1 => 148,
            Key::LaunchApp2 => 140,
            Key::Sleep => 142,
        })
    }

    /// Windows virtual-key code.
    #[allow(dead_code)]
    pub fn windows_vk(self) -> Option<u16> {
        Some(match self {
            Key::Letter(c) => c as u16,
            Key::Digit(d) => 0x30 + d as u16,
            Key::F(n @ 1..=24) => 0x6F + n as u16,
            Key::F(_) => return None,
            Key::Numpad(n) => 0x60 + n as u16,
            Key::NumpadAdd => 0x6B,
            Key::NumpadSubtract => 0x6D,
            Key::NumpadMultiply => 0x6A,
            Key::NumpadDivide => 0x6F,
            Key::NumpadDecimal => 0x6E,
            Key::Enter => 0x0D,
            Key::Escape => 0x1B,
            Key::Backspace => 0x08,
            Key::Tab => 0x09,
            Key::Space => 0x20,
            Key::Left => 0x25,
            Key::Up => 0x26,
            Key::Right => 0x27,
            Key::Down => 0x28,
            Key::Home => 0x24,
            Key::End => 0x23,
            Key::PageUp => 0x21,
            Key::PageDown => 0x22,
            Key::Insert => 0x2D,
            Key::Delete => 0x2E,
            Key::LShift => 0xA0,
            Key::RShift => 0xA1,
            Key::LCtrl => 0xA2,
            Key::RCtrl => 0xA3,
            Key::LAlt => 0xA4,
            Key::RAlt => 0xA5,
            Key::LMeta => 0x5B,
            Key::RMeta => 0x5C,
            Key::ContextMenu => 0x5D,
            Key::CapsLock => 0x14,
            Key::NumLock => 0x90,
            Key::ScrollLock => 0x91,
            Key::PrintScreen => 0x2C,
            Key::Pause => 0x13,
            Key::Semicolon => 0xBA,
            Key::Equals => 0xBB,
            Key::Comma => 0xBC,
            Key::Minus => 0xBD,
            Key::Period => 0xBE,
            Key::Slash => 0xBF,
            Key::Grave => 0xC0,
            Key::LeftBracket => 0xDB,
            Key::Backslash => 0xDC,
            Key::RightBracket => 0xDD,
            Key::Quote => 0xDE,
            Key::IntlBackslash => 0xE2,
            Key::MediaPlayPause => 0xB3,
            Key::MediaNext => 0xB0,
            Key::MediaPrev => 0xB1,
            Key::MediaStop => 0xB2,
            Key::VolumeUp => 0xAF,
            Key::VolumeDown => 0xAE,
            Key::VolumeMute => 0xAD,
            Key::BrowserBack => 0xA6,
            Key::BrowserForward => 0xA7,
            Key::BrowserRefresh => 0xA8,
            Key::BrowserStop => 0xA9,
            Key::BrowserSearch => 0xAA,
            Key::BrowserFavorites => 0xAB,
            Key::BrowserHome => 0xAC,
            Key::LaunchMail => 0xB4,
            Key::LaunchApp1 => 0xB6,
            Key::LaunchApp2 => 0xB7,
            Key::Sleep => 0x5F,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_windows_forms_names() {
        assert_eq!(Key::parse("LControlKey"), Some(Key::LCtrl));
        assert_eq!(Key::parse("OemPeriod"), Some(Key::Period));
        assert_eq!(Key::parse("back"), Some(Key::Backspace));
        assert_eq!(Key::parse("D7"), Some(Key::Digit(7)));
        assert_eq!(Key::parse("MediaPlayPause"), Some(Key::MediaPlayPause));
        assert_eq!(Key::parse("w"), Some(Key::Letter('W')));
        assert_eq!(Key::parse("F12"), Some(Key::F(12)));
        assert_eq!(Key::parse("nonsense"), None);
    }

    #[test]
    fn evdev_codes_for_letters() {
        assert_eq!(Key::Letter('A').evdev_code(), Some(30));
        assert_eq!(Key::Letter('Z').evdev_code(), Some(44));
        assert_eq!(Key::Digit(0).evdev_code(), Some(11));
        assert_eq!(Key::Digit(1).evdev_code(), Some(2));
    }

    #[test]
    fn us_char_round_trip() {
        for c in "abcXYZ019!@?/.,;:'\"[]{}-_=+`~ ".chars() {
            let (k, shift) = Key::from_char_us(c).unwrap();
            assert_eq!(k.to_char_us(shift), Some(c), "char {c:?}");
        }
    }
}
