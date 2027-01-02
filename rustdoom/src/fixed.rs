//! 16.16 fixed-point numbers, after `m_fixed.c`.
//!
//! DOOM does nearly all of its arithmetic in 32-bit integers that hold
//! a number of 1/65536ths. Sums and differences wrap around on
//! overflow, as they did on the machines the game was written for, and
//! demos depend on it, so every operation here wraps too.

use std::ops::{Add, AddAssign, Neg, Shl, Shr, Sub, SubAssign};

/// Bits after the binary point.
pub const FRACBITS: u32 = 16;

/// A fixed-point number: the wrapped value is the number times 65536.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub struct Fixed(pub i32);

/// 1.0
pub const FRACUNIT: Fixed = Fixed(1 << FRACBITS);

impl Fixed {
    pub const ZERO: Fixed = Fixed(0);
    pub const MAX: Fixed = Fixed(i32::MAX);
    pub const MIN: Fixed = Fixed(i32::MIN);

    /// The whole number `n`, as `n << FRACBITS` in C.
    #[inline]
    pub const fn from_int(n: i32) -> Fixed {
        Fixed(n.wrapping_shl(FRACBITS))
    }

    /// The whole part, rounded down, as `x >> FRACBITS` in C.
    #[inline]
    pub const fn to_int(self) -> i32 {
        self.0 >> FRACBITS
    }

    /// `FixedMul`: the product, cut to 32 bits.
    ///
    /// A method and not the `*` operator, so that a fixed-point
    /// multiplication is never mistaken for an integer one.
    #[inline]
    #[allow(clippy::should_implement_trait)]
    pub fn mul(self, other: Fixed) -> Fixed {
        Fixed(((self.0 as i64 * other.0 as i64) >> FRACBITS) as i32)
    }

    /// `FixedDiv`: the quotient, or the largest or smallest number when
    /// it would not fit (which includes division by zero).
    ///
    /// Dividing the most negative number by a small one gets past the
    /// range test and stops the original with an error ("FixedDiv:
    /// divide by zero"). A map with corners 32768 units apart does it.
    /// Here the quotient is the one the range test is there to give.
    #[allow(clippy::should_implement_trait)]
    pub fn div(self, other: Fixed) -> Fixed {
        let (a, b) = (self.0, other.0);

        // C's abs() leaves the most negative number as it is, negative.
        if (a.wrapping_abs() >> 14) >= b.wrapping_abs() {
            return if (a ^ b) < 0 { Fixed::MIN } else { Fixed::MAX };
        }

        // The original divides in floating point and cuts the result
        // off toward zero. A quotient out of range becomes the nearest
        // number in it.
        Fixed(((a as f64) / (b as f64) * 65536.0) as i32)
    }

    /// The absolute value, as C's `abs`.
    #[inline]
    pub const fn abs(self) -> Fixed {
        Fixed(self.0.wrapping_abs())
    }

    /// A number on the way from this one to another: this one when
    /// `fraction` is 0, and the other when it is 1.
    #[inline]
    pub fn toward(self, other: Fixed, fraction: Fixed) -> Fixed {
        self + (other - self).mul(fraction)
    }
}

impl Add for Fixed {
    type Output = Fixed;
    #[inline]
    fn add(self, rhs: Fixed) -> Fixed {
        Fixed(self.0.wrapping_add(rhs.0))
    }
}

impl Sub for Fixed {
    type Output = Fixed;
    #[inline]
    fn sub(self, rhs: Fixed) -> Fixed {
        Fixed(self.0.wrapping_sub(rhs.0))
    }
}

impl Neg for Fixed {
    type Output = Fixed;
    #[inline]
    fn neg(self) -> Fixed {
        Fixed(self.0.wrapping_neg())
    }
}

impl AddAssign for Fixed {
    #[inline]
    fn add_assign(&mut self, rhs: Fixed) {
        *self = *self + rhs;
    }
}

impl SubAssign for Fixed {
    #[inline]
    fn sub_assign(&mut self, rhs: Fixed) {
        *self = *self - rhs;
    }
}

impl Shl<u32> for Fixed {
    type Output = Fixed;
    #[inline]
    fn shl(self, bits: u32) -> Fixed {
        Fixed(self.0.wrapping_shl(bits))
    }
}

/// An arithmetic shift, which keeps the sign.
impl Shr<u32> for Fixed {
    type Output = Fixed;
    #[inline]
    fn shr(self, bits: u32) -> Fixed {
        Fixed(self.0.wrapping_shr(bits))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_numbers() {
        assert_eq!(Fixed::from_int(1), FRACUNIT);
        assert_eq!(Fixed::from_int(-3).to_int(), -3);
        assert_eq!(Fixed(-1).to_int(), -1, "shifts round down, not toward zero");
    }

    #[test]
    fn sums_wrap() {
        assert_eq!(Fixed::MAX + Fixed(1), Fixed::MIN);
        assert_eq!(Fixed::MIN - Fixed(1), Fixed::MAX);
        assert_eq!(-Fixed::MIN, Fixed::MIN);
    }

    #[test]
    fn on_the_way_to_another_number() {
        let (from, to) = (Fixed(-7), Fixed::from_int(-3));
        assert_eq!(from.toward(to, Fixed::ZERO), from);
        assert_eq!(from.toward(to, FRACUNIT), to);
        assert_eq!(
            Fixed::from_int(4).toward(Fixed::from_int(8), Fixed(FRACUNIT.0 / 4)),
            Fixed::from_int(5)
        );
    }

    // Expected values below come from FixedMul, FixedDiv and SlopeDiv
    // in linuxdoom-1.10, compiled and run on the same inputs.

    /// Operands, then the original's product and quotient.
    const CASES: [(i32, i32, i32, i32); 18] = [
        (65536, 65536, 65536, 65536),
        (-65536, 65536, -65536, -65536),
        (3, 3, 0, 65536),
        (-3, 3, -1, -65536),
        (2147483647, 2147483647, -65536, 65536),
        (-2147483648, 65536, -2147483648, -2147483648),
        (123456789, -98765, -186053616, -81920357),
        (-40894464, 46341, -28916784, -57833443),
        (65536, 0, 0, 2147483647),
        (-65536, 0, 0, -2147483648),
        (0, 0, 0, 2147483647),
        (1, 3, 0, 21845),
        (-1, 3, -1, -21845),
        (2147483647, -1, -32768, -2147483648),
        (16383, 1, 0, 1073676288),
        (16384, 1, 0, 2147483647),
        (-2147483648, -2147483648, 0, 2147483647),
        (5, -2147483648, -163840, -2147483648),
    ];

    #[test]
    fn mul_and_div_match_the_original() {
        for (a, b, product, quotient) in CASES {
            assert_eq!(Fixed(a).mul(Fixed(b)), Fixed(product), "{a} * {b}");
            assert_eq!(Fixed(a).div(Fixed(b)), Fixed(quotient), "{a} / {b}");
        }
    }

    #[test]
    fn div_goes_on_where_the_original_stops() {
        assert_eq!(Fixed::MIN.div(Fixed(1)), Fixed::MIN);
        assert_eq!(Fixed::MIN.div(Fixed(-1)), Fixed::MAX);
        assert_eq!(Fixed::MIN.div(Fixed::ZERO), Fixed::MIN);
        // The smallest divisor whose quotient fits.
        assert_eq!(Fixed::MIN.div(Fixed(65535)), Fixed::MIN);
        assert_eq!(Fixed::MIN.div(Fixed(65537)), Fixed(-2147450880));
    }

    /// Two million pseudo-random operand pairs, with the results of
    /// FixedMul, FixedDiv and SlopeDiv folded into one number.
    #[test]
    fn two_million_results_match_the_original() {
        let mut s: u32 = 12345;
        let mut rnd = move || {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            s
        };

        let mut hash: u32 = 2166136261;
        for i in 0..2_000_000 {
            let mut a = rnd() as i32;
            let mut b = rnd() as i32;
            if i & 1 != 0 {
                b >>= rnd() & 31;
            }
            if i & 2 != 0 {
                a >>= rnd() & 31;
            }
            let slope = crate::tables::slope_div(a as u32, b as u32);
            for result in [
                Fixed(a).mul(Fixed(b)).0 as u32,
                Fixed(a).div(Fixed(b)).0 as u32,
                slope,
            ] {
                hash = (hash ^ result).wrapping_mul(16777619);
            }
        }
        assert_eq!(hash, 0xf42a665c);
    }
}
