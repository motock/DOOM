//! Mission begin melt/wipe screen special effect, after `f_wipe.c`:
//! the screen that was slides down in columns off the screen that is
//! to come.
//!
//! Only the melt is here; the original's other wipe, which counts each
//! colour up or down to the new one, is never used by the game.

use crate::render::{SCREENHEIGHT, SCREENWIDTH};

/// The columns are two pixels wide.
const WIDTH: usize = SCREENWIDTH / 2;
const HEIGHT: usize = SCREENHEIGHT;

/// A melt under way.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Melt {
    /// The screen that was (`wipe_scr_start`), as pairs of pixels in
    /// columns from the top down.
    start: Vec<[u8; 2]>,
    /// The screen to come (`wipe_scr_end`), likewise.
    end: Vec<[u8; 2]>,
    /// How far each column has slid down; below zero, it has not
    /// started yet.
    y: Vec<i32>,
}

/// `wipe_shittyColMajorXform`: the pairs of pixels of a screen in
/// columns, to make this wipe faster (in theory).
fn columns(screen: &[u8]) -> Vec<[u8; 2]> {
    let mut dest = vec![[0; 2]; WIDTH * HEIGHT];
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let at = y * SCREENWIDTH + x * 2;
            dest[x * HEIGHT + y] = [screen[at], screen[at + 1]];
        }
    }
    dest
}

impl Melt {
    /// `wipe_StartScreen`, `wipe_EndScreen` and `wipe_initMelt`: sets
    /// up a melt from one screen to another, and puts the first back
    /// on the screen that is shown. `random` is `M_Random`.
    ///
    /// The original sets up a position for each pixel across the
    /// screen, and so takes 320 random numbers, though it moves only
    /// the first 160 columns of pairs.
    pub fn new(
        start: &[u8],
        end: &[u8],
        screen: &mut [u8],
        mut random: impl FnMut() -> i32,
    ) -> Melt {
        // copy start screen to main screen
        screen.copy_from_slice(start);

        // setup initial column positions
        // (y<0 => not ready to scroll yet)
        let mut y = vec![0; SCREENWIDTH];
        y[0] = -(random() % 16);
        for i in 1..SCREENWIDTH {
            let r = (random() % 3) - 1;
            y[i] = y[i - 1] + r;
            if y[i] > 0 {
                y[i] = 0;
            } else if y[i] == -16 {
                y[i] = -15;
            }
        }

        Melt {
            start: columns(start),
            end: columns(end),
            y,
        }
    }

    /// `wipe_doMelt`: moves the columns on by some tics. True when
    /// all of them have left the screen.
    pub fn step(&mut self, screen: &mut [u8], ticks: i32) -> bool {
        let mut done = true;
        let height = HEIGHT as i32;

        for _ in 0..ticks {
            for i in 0..WIDTH {
                if self.y[i] < 0 {
                    self.y[i] += 1;
                    done = false;
                } else if self.y[i] < height {
                    let mut dy = if self.y[i] < 16 { self.y[i] + 1 } else { 8 };
                    if self.y[i] + dy >= height {
                        dy = height - self.y[i];
                    }

                    let mut put = |row: usize, pair: [u8; 2]| {
                        let at = row * SCREENWIDTH + i * 2;
                        screen[at] = pair[0];
                        screen[at + 1] = pair[1];
                    };

                    // the new screen shows where the column has left
                    let top = self.y[i] as usize;
                    for j in 0..dy as usize {
                        put(top + j, self.end[i * HEIGHT + top + j]);
                    }
                    self.y[i] += dy;

                    // and the old one is drawn from its top, lower down
                    let top = self.y[i] as usize;
                    for j in 0..HEIGHT - top {
                        put(top + j, self.start[i * HEIGHT + j]);
                    }
                    done = false;
                }
            }
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_melt_ends_with_the_new_screen() {
        let start = vec![1u8; SCREENWIDTH * SCREENHEIGHT];
        let end: Vec<u8> = (0..SCREENWIDTH * SCREENHEIGHT)
            .map(|i| (i % 251) as u8)
            .collect();
        let mut screen = vec![0u8; SCREENWIDTH * SCREENHEIGHT];

        let mut n = 0;
        let mut melt = Melt::new(&start, &end, &mut screen, || {
            n += 7;
            n % 256
        });
        assert_eq!(screen, start);
        assert!(melt.y.iter().all(|&y| (-15..=0).contains(&y)));

        let mut steps = 0;
        while !melt.step(&mut screen, 1) {
            steps += 1;
            assert!(steps < 100);
        }
        assert_eq!(screen, end);
    }
}
