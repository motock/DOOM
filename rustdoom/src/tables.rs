//! The trigonometry lookup tables, after `tables.c`.
//!
//! DOOM never calls a sine or tangent function while it runs. It looks
//! the answers up in tables that shipped with the game, and those same
//! numbers are used here (see `tables_data.rs`).

use crate::angle::{Angle, FINEANGLES};
use crate::fixed::Fixed;
use crate::tables_data::{FINESINE, FINETANGENT, TANTOANGLE};

/// The largest index into the slope-to-angle table.
pub const SLOPERANGE: u32 = 2048;
pub const SLOPEBITS: u32 = 11;
pub const DBITS: u32 = crate::fixed::FRACBITS - SLOPEBITS;

/// Sine of a fine angle. The index may run a quarter circle past
/// `FINEANGLES`, as the original table does.
#[inline]
pub fn fine_sine(index: usize) -> Fixed {
    Fixed(FINESINE[index])
}

/// Cosine of a fine angle: the sine table read a quarter circle on.
#[inline]
pub fn fine_cosine(index: usize) -> Fixed {
    Fixed(FINESINE[index + FINEANGLES / 4])
}

/// Tangent of a fine angle. The table covers half a circle, 4096 steps,
/// starting a quarter circle back.
#[inline]
pub fn fine_tangent(index: usize) -> Fixed {
    Fixed(FINETANGENT[index])
}

/// Tangent of any fine angle, as `R_RenderSegLoop` looks it up
/// (`finetangent[angle]` in `r_segs.c`). Seen from close by and nearly
/// edge on, or where the angle stored with a seg is not quite that of
/// its ends, a column of a wall lies a little past a quarter circle
/// from the wall's middle. The original then reads on past the end of
/// the table, into the sine table, which comes next in `tables.c`.
///
/// Whether it also comes next in memory is up to the compiler. It does
/// with clang, and with gcc without optimization; gcc -O2 puts them the
/// other way round.
#[inline]
pub fn fine_tangent_past_end(index: usize) -> Fixed {
    match FINETANGENT.get(index) {
        Some(&tangent) => Fixed(tangent),
        None => fine_sine(index - FINETANGENT.len()),
    }
}

/// The angle whose tangent is `slope / SLOPERANGE`, for slopes of 0 to
/// `SLOPERANGE`, that is, angles of 0 to 45 degrees.
#[inline]
pub fn tan_to_angle(slope: u32) -> Angle {
    Angle(TANTOANGLE[slope as usize])
}

/// `SlopeDiv`: `num / den` as an index into the slope-to-angle table,
/// held to the table's range.
pub fn slope_div(num: u32, den: u32) -> u32 {
    if den < 512 {
        return SLOPERANGE;
    }

    let ans = num.wrapping_shl(3) / (den >> 8);
    ans.min(SLOPERANGE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::angle::ANG45;
    use crate::fixed::FRACUNIT;

    #[test]
    fn table_ends() {
        assert_eq!(fine_sine(0), Fixed(25));
        assert_eq!(fine_cosine(0), Fixed(65535));
        assert_eq!(fine_sine(FINEANGLES / 4), Fixed(65535));
        assert_eq!(fine_tangent(0), Fixed(-170910304));
        assert_eq!(fine_tangent(4095), Fixed(170910304));
        assert_eq!(tan_to_angle(0), Angle(0));
        assert_eq!(tan_to_angle(SLOPERANGE), ANG45);
    }

    #[test]
    fn past_the_tangents_lie_the_sines() {
        assert_eq!(fine_tangent_past_end(0), fine_tangent(0));
        assert_eq!(fine_tangent_past_end(4095), fine_tangent(4095));
        assert_eq!(fine_tangent_past_end(4096), fine_sine(0));
        assert_eq!(fine_tangent_past_end(FINEANGLES - 1), fine_sine(4095));
    }

    #[test]
    fn sine_stays_within_one() {
        for i in 0..FINEANGLES {
            assert!(fine_sine(i).abs() <= FRACUNIT);
        }
    }

    #[test]
    fn slope_div_limits() {
        assert_eq!(slope_div(100, 511), SLOPERANGE);
        assert_eq!(slope_div(0, 512), 0);
        assert_eq!(slope_div(65536, 65536), SLOPERANGE);
        assert_eq!(slope_div(32768, 65536), 1024);
    }
}
