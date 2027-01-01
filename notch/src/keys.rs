//! Shortcuts: what they can do, and how they are written.

use serde::{Deserialize, Serialize};

/// What a shortcut does, its name, and the keys Windows has for the same thing.
pub const ACTIONS: [(&str, &str, &str); 17] = [
    ("screenshot", "Screenshot", "Win + Shift + S"),
    ("record", "Screen recording", "Win + Shift + R"),
    ("lock", "Lock", "Win + L"),
    ("night", "Night light", ""),
    ("dark", "Dark mode", ""),
    ("quiet", "Do not disturb", ""),
    ("microphone", "Mute the mic", ""),
    ("tab Music", "Open Music", ""),
    ("tab Notifications", "Open Notifications", ""),
    ("tab Controls", "Open Controls", ""),
    ("tab Mixer", "Open Mixer", ""),
    ("tab System", "Open System", ""),
    ("tab Tray", "Open Tray", ""),
    ("tab Clipboard", "Open Clipboard", ""),
    ("tab Capture", "Open Capture", ""),
    ("tab Timer", "Open Timer", ""),
    ("calendar", "Open Calendar", ""),
];

const ALT: u32 = 1;
const CTRL: u32 = 2;
const SHIFT: u32 = 4;
const WIN: u32 = 8;

/// Windows' numbers for the keys held down and the one pressed.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Shortcut {
    pub mods: u32,
    pub key: u32,
}

impl Shortcut {
    /// Nothing for keys that are needed for typing.
    pub fn new(mods: u32, key: u32) -> Option<Self> {
        let new = Self { mods, key };
        let free = mods & (ALT | CTRL | WIN) != 0 || (0x70..=0x87).contains(&key);
        (free && new.key_name().is_some()).then_some(new)
    }

    fn key_name(self) -> Option<String> {
        let name = match self.key {
            0x30..=0x39 | 0x41..=0x5a => return Some((self.key as u8 as char).into()),
            0x60..=0x69 => return Some(format!("Num {}", self.key - 0x60)),
            0x70..=0x87 => return Some(format!("F{}", self.key - 0x6f)),
            0x08 => "Backspace",
            0x09 => "Tab",
            0x0d => "Enter",
            0x13 => "Pause",
            0x20 => "Space",
            0x21 => "Page Up",
            0x22 => "Page Down",
            0x23 => "End",
            0x24 => "Home",
            0x25 => "Left",
            0x26 => "Up",
            0x27 => "Right",
            0x28 => "Down",
            0x2d => "Insert",
            0x2e => "Delete",
            0xba => ";",
            0xbb => "=",
            0xbc => ",",
            0xbd => "-",
            0xbe => ".",
            0xbf => "/",
            0xc0 => "`",
            0xdb => "[",
            0xdc => "\\",
            0xdd => "]",
            0xde => "'",
            _ => return None,
        };
        Some(name.into())
    }

    /// "Ctrl + Alt + N"
    pub fn say(self) -> String {
        let held = [(WIN, "Win"), (CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift")];
        let held = held.into_iter().filter(|(bit, _)| self.mods & bit != 0);
        let mut all: Vec<String> = held.map(|(_, name)| name.into()).collect();
        all.extend(self.key_name());
        all.join(" + ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_keys_nobody_types_with_become_shortcuts() {
        let say = |mods, key| Shortcut::new(mods, key).map(Shortcut::say);
        assert_eq!(say(CTRL | ALT, 0x4e).as_deref(), Some("Ctrl + Alt + N"));
        assert_eq!(say(WIN | SHIFT, 0x31).as_deref(), Some("Win + Shift + 1"));
        assert_eq!(say(0, 0x77).as_deref(), Some("F8"));
        assert_eq!(say(0, 0x4e), None);
        assert_eq!(say(SHIFT, 0x4e), None);
        // Ctrl and Alt alone.
        assert_eq!(say(CTRL | ALT, 0x12), None);
    }
}
