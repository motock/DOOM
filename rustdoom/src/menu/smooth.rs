//! The line of the options that turns smooth motion on and off. The
//! original does not have it; it is there when
//! [`Menu::offer_smooth_motion`] says so.

use super::defs::SMOOTHMOTION;
use super::draw::write_text;
use super::multiplayer::{blacken, TEXTDOWN};
use super::{Menu, MenuId, LINEHEIGHT};
use crate::misc::own_settings::OwnSettings;
use crate::wad::{Wad, WadError};

/// How much higher the options are with one line more. They have to end
/// above the status bar, which is drawn only where it changes, and
/// would keep what was drawn over it.
const HIGHER: i32 = 12;
/// Where the value stands, from the left of the menu, and where the
/// black behind it ends.
const VALUE: i32 = 120;
const END: i32 = 150;

impl Menu {
    /// Puts the line at the end of the options.
    pub fn offer_smooth_motion(&mut self) {
        let options = &mut self.defs[MenuId::Options as usize];
        options.items.push(SMOOTHMOTION);
        options.y -= HIGHER;
    }

    /// All that the C game would not keep, for the next run.
    pub fn own_settings(&self) -> OwnSettings {
        OwnSettings {
            net: self.net_settings(),
            smooth: self.smooth,
        }
    }

    pub fn apply_own_settings(&mut self, settings: &OwnSettings) {
        self.apply_net_settings(&settings.net);
        self.smooth = settings.smooth;
    }

    /// The line, below the pictures of the others.
    pub(super) fn draw_smooth_motion(&self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        let options = self.def();
        let item = options.items.len() - 1;
        if options.items[item].routine == SMOOTHMOTION.routine {
            let (x, y) = (options.x, options.y + LINEHEIGHT * item as i32 + TEXTDOWN);
            blacken(screen, (x - 2, x + END), (y - 2, y + 9));
            write_text(wad, screen, x, y, "SMOOTH MOTION")?;
            let value = if self.smooth { "ON" } else { "OFF" };
            write_text(wad, screen, x + VALUE, y, value)?;
        }
        Ok(())
    }
}
