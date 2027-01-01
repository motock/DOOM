//! The random number generator, after `m_random.c`.
//!
//! DOOM's random numbers are a fixed list of 256 values read in order.
//! There are two positions in the list: one for anything that affects
//! play, which has to stay in step for demos and network games, and one
//! for everything else (menus, screen effects, sound pitch).

use crate::random_data::RNDTABLE;

/// The two positions in the random number table.
#[derive(Copy, Clone, PartialEq, Eq, Default, Debug)]
pub struct Random {
    /// Position for numbers that do not affect play.
    pub rndindex: u8,
    /// Position for numbers that affect play.
    pub prndindex: u8,
}

impl Random {
    pub const fn new() -> Random {
        Random {
            rndindex: 0,
            prndindex: 0,
        }
    }

    /// `P_Random`: the next number, 0 to 255, for use in play.
    #[inline]
    pub fn p_random(&mut self) -> i32 {
        self.prndindex = self.prndindex.wrapping_add(1);
        RNDTABLE[self.prndindex as usize] as i32
    }

    /// `M_Random`: the next number, 0 to 255, for anything else.
    #[inline]
    pub fn m_random(&mut self) -> i32 {
        self.rndindex = self.rndindex.wrapping_add(1);
        RNDTABLE[self.rndindex as usize] as i32
    }

    /// `M_ClearRandom`: back to the start, as at the start of a level.
    pub fn clear(&mut self) {
        self.rndindex = 0;
        self.prndindex = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_at_the_second_entry() {
        let mut rng = Random::new();
        assert_eq!(rng.p_random(), 8);
        assert_eq!(rng.p_random(), 109);
        assert_eq!(rng.m_random(), 8, "the two positions are independent");
    }

    #[test]
    fn wraps_after_256() {
        let mut rng = Random::new();
        for _ in 0..255 {
            rng.p_random();
        }
        assert_eq!(rng.p_random(), 0, "the first entry comes last");
        assert_eq!(rng.p_random(), 8);
    }

    #[test]
    fn clear_rewinds() {
        let mut rng = Random::new();
        rng.p_random();
        rng.m_random();
        rng.clear();
        assert_eq!(rng, Random::new());
    }
}
