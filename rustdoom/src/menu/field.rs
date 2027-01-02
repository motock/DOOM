//! A line of text that is typed in the menu: the name of a saved game,
//! a name or an address.

use super::draw::FontWidths;
use super::{HU_FONTSIZE, HU_FONTSTART, KEY_BACKSPACE, KEY_ENTER, KEY_ESCAPE};

/// What has become of the line with a key.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub(super) enum Typed {
    /// It is still being typed.
    On,
    /// It is as it should be.
    Done,
    /// It is to be what it was before.
    Dropped,
}

/// Types a key into a line of at most so many letters that take up so
/// many pixels.
pub(super) fn type_key(
    line: &mut String,
    ch: usize,
    letters: usize,
    pixels: i32,
    widths: Option<&FontWidths>,
) -> Typed {
    match ch {
        KEY_BACKSPACE => {
            line.pop();
        }
        KEY_ESCAPE => return Typed::Dropped,
        KEY_ENTER => return Typed::Done,
        _ => {
            let ch = if ch < 128 {
                (ch as u8).to_ascii_uppercase() as i32
            } else {
                ch as i32
            };
            let known = (0..HU_FONTSIZE).contains(&(ch - HU_FONTSTART));
            if (ch == 32 || known) && (32..=127).contains(&ch) {
                // The width is what the letters known so far take up.
                // Without the pictures of the font there is no telling,
                // and eight to a letter is taken, which is the most
                // there is.
                let width = widths.map_or(line.len() as i32 * 8, |widths| {
                    line.bytes().map(|c| widths.width(c)).sum()
                });
                if line.len() < letters && width < pixels {
                    line.push(ch as u8 as char);
                }
            }
        }
    }
    Typed::On
}
