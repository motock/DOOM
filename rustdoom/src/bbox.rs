//! Bounding boxes, after `m_bbox.c`.

use crate::fixed::Fixed;

// Indices into a box.
pub const BOXTOP: usize = 0;
pub const BOXBOTTOM: usize = 1;
pub const BOXLEFT: usize = 2;
pub const BOXRIGHT: usize = 3;

/// Top, bottom, left and right, in that order.
pub type BBox = [Fixed; 4];

/// `M_ClearBox`: an inside-out box that any point will enlarge.
pub fn clear_box() -> BBox {
    [Fixed::MIN, Fixed::MAX, Fixed::MAX, Fixed::MIN]
}

/// `M_AddToBox`: grows the box to take in a point.
///
/// As in the original, a point that moves one side is not tried against
/// the opposite side, so the very first point only sets left and bottom.
pub fn add_to_box(bbox: &mut BBox, x: Fixed, y: Fixed) {
    if x < bbox[BOXLEFT] {
        bbox[BOXLEFT] = x;
    } else if x > bbox[BOXRIGHT] {
        bbox[BOXRIGHT] = x;
    }

    if y < bbox[BOXBOTTOM] {
        bbox[BOXBOTTOM] = y;
    } else if y > bbox[BOXTOP] {
        bbox[BOXTOP] = y;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grows_to_take_in_points() {
        let mut bbox = clear_box();
        add_to_box(&mut bbox, Fixed(5), Fixed(7));
        assert_eq!(bbox, [Fixed::MIN, Fixed(7), Fixed(5), Fixed::MIN]);
        add_to_box(&mut bbox, Fixed(9), Fixed(1));
        assert_eq!(bbox, [Fixed::MIN, Fixed(1), Fixed(5), Fixed(9)]);
        add_to_box(&mut bbox, Fixed(6), Fixed(8));
        assert_eq!(bbox, [Fixed(8), Fixed(1), Fixed(5), Fixed(9)]);
    }
}
