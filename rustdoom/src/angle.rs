//! Binary angles, after `tables.h`.
//!
//! An angle is a 32-bit number in which the whole circle is 2^32, so
//! that turning past a full circle wraps around by itself.

use std::ops::{Add, AddAssign, Neg, Sub, SubAssign};

/// An angle in units of 1/2^32 of a circle, counterclockwise from east.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub struct Angle(pub u32);

pub const ANG45: Angle = Angle(0x2000_0000);
pub const ANG90: Angle = Angle(0x4000_0000);
pub const ANG180: Angle = Angle(0x8000_0000);
pub const ANG270: Angle = Angle(0xc000_0000);

/// The trigonometry tables divide the circle into this many steps.
pub const FINEANGLES: usize = 8192;
pub const FINEMASK: usize = FINEANGLES - 1;

/// Shift that turns an angle into an index into the fine tables.
pub const ANGLETOFINESHIFT: u32 = 19;

impl Angle {
    /// The index of this angle in the sine and cosine tables.
    #[inline]
    pub const fn fine(self) -> usize {
        (self.0 >> ANGLETOFINESHIFT) as usize
    }
}

impl Add for Angle {
    type Output = Angle;
    #[inline]
    fn add(self, rhs: Angle) -> Angle {
        Angle(self.0.wrapping_add(rhs.0))
    }
}

impl Sub for Angle {
    type Output = Angle;
    #[inline]
    fn sub(self, rhs: Angle) -> Angle {
        Angle(self.0.wrapping_sub(rhs.0))
    }
}

impl Neg for Angle {
    type Output = Angle;
    #[inline]
    fn neg(self) -> Angle {
        Angle(self.0.wrapping_neg())
    }
}

impl AddAssign for Angle {
    #[inline]
    fn add_assign(&mut self, rhs: Angle) {
        *self = *self + rhs;
    }
}

impl SubAssign for Angle {
    #[inline]
    fn sub_assign(&mut self, rhs: Angle) {
        *self = *self - rhs;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_turn_wraps() {
        assert_eq!(ANG270 + ANG180, ANG90);
        assert_eq!(Angle(0) - ANG90, ANG270);
        assert_eq!(-ANG90, ANG270);
    }

    #[test]
    fn fine_index() {
        assert_eq!(ANG90.fine(), FINEANGLES / 4);
        assert_eq!(Angle(u32::MAX).fine(), FINEMASK);
    }
}
