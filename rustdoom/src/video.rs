//! Drawing of pictures on the screen, after `v_video.c`.
//!
//! A screen is 320 by 200 bytes, each a colour of the palette.

use crate::render::{SCREENHEIGHT, SCREENWIDTH};

/// A picture as it lies in the WAD (`patch_t`): columns of posts, with
/// holes between them.
#[derive(Copy, Clone)]
pub struct Patch<'a>(pub &'a [u8]);

impl Patch<'_> {
    fn short(&self, at: usize) -> i32 {
        i16::from_le_bytes([self.0[at], self.0[at + 1]]) as i32
    }

    pub fn width(&self) -> i32 {
        self.short(0)
    }

    pub fn height(&self) -> i32 {
        self.short(2)
    }

    /// Pixels to the left of the origin.
    pub fn leftoffset(&self) -> i32 {
        self.short(4)
    }

    /// Pixels above the origin.
    pub fn topoffset(&self) -> i32 {
        self.short(6)
    }

    /// Draws one column with its top at `desttop`. A post that would
    /// run off the screen is cut short.
    pub fn draw_column(&self, screen: &mut [u8], desttop: usize, col: usize) {
        let at = 8 + 4 * col;
        let mut column =
            u32::from_le_bytes(self.0[at..at + 4].try_into().expect("four bytes")) as usize;

        // step through the posts in a column
        while self.0[column] != 0xff {
            let topdelta = self.0[column] as usize;
            let length = self.0[column + 1] as usize;
            let mut dest = desttop + topdelta * SCREENWIDTH;
            for &pixel in &self.0[column + 3..column + 3 + length] {
                if let Some(to) = screen.get_mut(dest) {
                    *to = pixel;
                }
                dest += SCREENWIDTH;
            }
            column += length + 4;
        }
    }

    /// Where the picture comes to lie, or `None` when part of it would
    /// be off the screen.
    fn place(&self, x: i32, y: i32) -> Option<usize> {
        let y = y - self.topoffset();
        let x = x - self.leftoffset();
        if x < 0
            || x + self.width() > SCREENWIDTH as i32
            || y < 0
            || y + self.height() > SCREENHEIGHT as i32
        {
            return None;
        }
        Some(y as usize * SCREENWIDTH + x as usize)
    }
}

/// `V_DrawPatch`: masks a column based masked pic to the screen. A
/// picture that does not fit on the screen is not drawn at all.
pub fn draw_patch(screen: &mut [u8], x: i32, y: i32, patch: Patch) {
    // No I_Error abort - what is up with TNT.WAD?
    let Some(desttop) = patch.place(x, y) else {
        return;
    };
    for col in 0..patch.width() as usize {
        patch.draw_column(screen, desttop + col, col);
    }
}

/// `V_DrawPatchFlipped`: masks a column based masked pic to the
/// screen, flipping it left to right. (The original stops the game
/// when the picture does not fit.)
pub fn draw_patch_flipped(screen: &mut [u8], x: i32, y: i32, patch: Patch) {
    let Some(desttop) = patch.place(x, y) else {
        return;
    };
    let w = patch.width() as usize;
    for col in 0..w {
        patch.draw_column(screen, desttop + col, w - 1 - col);
    }
}
