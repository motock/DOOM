//! The settings file, after `M_LoadDefaults` and `M_SaveDefaults` in
//! `m_misc.c`. It is the one of the C game (`~/.doomrc`), so that the
//! two can share it: a line for each setting, its name and its value.
//! As there, a name that is not known is passed over and is gone when
//! the file is next written, and so is a value of the wrong kind.
//!
//! The file is kept as bytes, for words in it may be in any encoding.

use std::ops::RangeInclusive;

use crate::hud::CHAT_MACROS;

/// A setting: its name, its value to begin with, and the values the
/// game can work with. The original takes any, and may stop or read
/// past its tables for it; here others are passed over.
struct Number(&'static str, i32, RangeInclusive<i32>);

const KEY: RangeInclusive<i32> = 0..=255;
/// -1 is for no button.
const MOUSE_BUTTON: RangeInclusive<i32> = -1..=2;
const JOY_BUTTON: RangeInclusive<i32> = -1..=3;

/// The numbers of `defaults`, in order. The words come after them.
static NUMBERS: [Number; 33] = [
    Number("mouse_sensitivity", 5, 0..=9),
    Number("sfx_volume", 8, 0..=15),
    Number("music_volume", 8, 0..=15),
    Number("show_messages", 1, 0..=1),
    Number("key_right", 0xae, KEY),
    Number("key_left", 0xac, KEY),
    Number("key_up", 0xad, KEY),
    Number("key_down", 0xaf, KEY),
    Number("key_strafeleft", b',' as i32, KEY),
    Number("key_straferight", b'.' as i32, KEY),
    Number("key_fire", 0x80 + 0x1d, KEY),
    Number("key_use", b' ' as i32, KEY),
    Number("key_up2", b'w' as i32, KEY),
    Number("key_down2", b's' as i32, KEY),
    Number("key_strafeleft2", b'a' as i32, KEY),
    Number("key_straferight2", b'd' as i32, KEY),
    Number("key_use2", b'e' as i32, KEY),
    Number("key_strafe", 0x80 + 0x38, KEY),
    Number("key_speed", 0x80 + 0x36, KEY),
    Number("use_mouse", 1, 0..=1),
    Number("mouse_move", 0, 0..=1),
    Number("mouseb_fire", 0, MOUSE_BUTTON),
    Number("mouseb_strafe", 1, MOUSE_BUTTON),
    Number("mouseb_forward", 2, MOUSE_BUTTON),
    Number("use_joystick", 0, 0..=1),
    Number("joyb_fire", 0, JOY_BUTTON),
    Number("joyb_strafe", 1, JOY_BUTTON),
    Number("joyb_use", 3, JOY_BUTTON),
    Number("joyb_speed", 2, JOY_BUTTON),
    Number("screenblocks", 9, 3..=11),
    Number("detaillevel", 0, 0..=1),
    Number("snd_channels", 3, 1..=32),
    Number("usegamma", 0, 0..=4),
];

/// The settings that are kept from one run to the next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    numbers: Vec<i32>,
    /// `chatmacro0` to `chatmacro9`
    pub chat_macros: [Vec<u8>; 10],
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            numbers: NUMBERS.iter().map(|number| number.1).collect(),
            chat_macros: CHAT_MACROS.map(|text| text.as_bytes().to_vec()),
        }
    }
}

/// `sscanf` with `%i`: a whole number with a sign, in tens, in eights
/// after a 0 or in sixteens after 0x, and whatever comes after it.
fn scan_number(text: &[u8]) -> Option<i32> {
    let (negative, digits) = match text.first()? {
        b'-' => (true, &text[1..]),
        b'+' => (false, &text[1..]),
        _ => (false, text),
    };
    let (radix, digits) = match digits {
        [b'0', b'x' | b'X', rest @ ..] => (16, rest),
        [b'0', ..] => (8, digits),
        _ => (10, digits),
    };
    let end = digits
        .iter()
        .position(|c| !(*c as char).is_digit(radix))
        .unwrap_or(digits.len());
    let digits = std::str::from_utf8(&digits[..end]).ok()?;
    let value = i64::from_str_radix(digits, radix).ok()?;
    i32::try_from(if negative { -value } else { value }).ok()
}

impl Settings {
    /// The value of a number.
    ///
    /// # Panics
    ///
    /// If there is no such setting.
    pub fn number(&self, name: &str) -> i32 {
        self.numbers[Settings::place(name).expect("a setting of this name")]
    }

    /// Sets a number, unless the game can not work with the value.
    /// Returns whether it was taken.
    pub fn set_number(&mut self, name: &str, value: i32) -> bool {
        let Some(place) = Settings::place(name) else {
            return false;
        };
        let taken = NUMBERS[place].2.contains(&value);
        if taken {
            self.numbers[place] = value;
        }
        taken
    }

    fn place(name: &str) -> Option<usize> {
        NUMBERS.iter().position(|number| number.0 == name)
    }

    /// The reading part of `M_LoadDefaults`.
    pub fn parse(file: &[u8]) -> Settings {
        let mut settings = Settings::default();
        let mut rest = file;
        loop {
            // "%s %[^\n]\n": the space between the two may be any,
            // ends of lines as well.
            rest = rest.trim_ascii_start();
            let end = rest.iter().position(u8::is_ascii_whitespace);
            let Some(end) = end else {
                return settings;
            };
            let (name, value) = rest.split_at(end);
            let value = value.trim_ascii_start();
            let end = value.iter().position(|&c| c == b'\n');
            let (value, next) = value.split_at(end.unwrap_or(value.len()));
            rest = next;
            if !value.is_empty() {
                settings.set(name, value);
            }
        }
    }

    fn set(&mut self, name: &[u8], value: &[u8]) {
        let Ok(name) = std::str::from_utf8(name) else {
            return;
        };
        if let Some(text) = value.strip_prefix(b"\"") {
            // The last letter goes, whatever it is.
            let text = &text[..text.len().saturating_sub(1)];
            let chat_macro = name.strip_prefix("chatmacro").map(str::as_bytes);
            if let Some([digit @ b'0'..=b'9']) = chat_macro {
                self.chat_macros[(digit - b'0') as usize] = text.to_vec();
            }
        } else if let Some(value) = scan_number(value) {
            self.set_number(name, value);
        }
    }

    /// The file `M_SaveDefaults` writes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut file = Vec::new();
        for (number, value) in NUMBERS.iter().zip(&self.numbers) {
            file.extend(format!("{}\t\t{value}\n", number.0).bytes());
        }
        for (i, text) in self.chat_macros.iter().enumerate() {
            file.extend(format!("chatmacro{i}\t\t\"").bytes());
            file.extend(text);
            file.extend(b"\"\n");
        }
        file
    }
}
