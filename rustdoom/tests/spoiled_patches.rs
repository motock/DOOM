//! Pictures that are cut short or point outside of themselves. What is
//! there of them is drawn.

mod common;

use common::shareware_wad;
use common::spoil::pwad;
use rustdoom::doom::Doom;
use rustdoom::play::{GameMode, Skill};
use rustdoom::render::{SCREENHEIGHT, SCREENWIDTH};
use rustdoom::video::{draw_patch, draw_patch_flipped, Patch};

/// A picture two columns wide and four high, of the colours 1 to 8. Its
/// columns start at bytes 16 and 25.
fn picture() -> Vec<u8> {
    let mut patch = Vec::new();
    for size in [2i16, 4, 0, 0] {
        patch.extend(size.to_le_bytes());
    }
    for column in [16i32, 25] {
        patch.extend(column.to_le_bytes());
    }
    // The row, the length, a spare byte, the pixels, and another.
    patch.extend([0, 4, 0, 1, 2, 3, 4, 0, 255]);
    patch.extend([0, 4, 0, 5, 6, 7, 8, 0, 255]);
    patch
}

/// The top left corner of a screen with the picture drawn on it.
fn drawn(patch: &[u8]) -> [[u8; 2]; 4] {
    let mut screen = vec![0; SCREENWIDTH * SCREENHEIGHT];
    draw_patch(&mut screen, 0, 0, Patch(patch));
    let corner = [0, 1, 2, 3].map(|y| [screen[y * SCREENWIDTH], screen[y * SCREENWIDTH + 1]]);
    let all = screen.iter().filter(|&&pixel| pixel != 0).count();
    let here = corner.concat().iter().filter(|&&pixel| pixel != 0).count();
    assert_eq!(all, here, "something is drawn elsewhere");
    corner
}

const WHOLE: [[u8; 2]; 4] = [[1, 5], [2, 6], [3, 7], [4, 8]];
const LEFT: [[u8; 2]; 4] = [[1, 0], [2, 0], [3, 0], [4, 0]];
const NOTHING: [[u8; 2]; 4] = [[0; 2]; 4];

#[test]
fn a_whole_picture_is_drawn() {
    assert_eq!(drawn(&picture()), WHOLE);
}

#[test]
fn a_picture_cut_short_is_drawn_as_far_as_it_goes() {
    let patch = picture();
    for length in 0..patch.len() {
        let corner = drawn(&patch[..length]);
        match length {
            0..=19 => assert_eq!(corner, NOTHING, "{length}"),
            24..=28 => assert_eq!(corner, LEFT, "{length}"),
            30 => assert_eq!(corner, [[1, 5], [2, 6], [3, 0], [4, 0]]),
            32.. => assert_eq!(corner, WHOLE, "{length}"),
            _ => {}
        }
    }
}

#[test]
fn a_column_outside_of_the_picture_is_left_out() {
    for offset in [34i32, -1, i32::MAX] {
        let mut patch = picture();
        patch[12..16].copy_from_slice(&offset.to_le_bytes());
        assert_eq!(drawn(&patch), LEFT, "{offset}");
    }
}

#[test]
fn a_picture_of_a_negative_size_is_not_drawn() {
    for (width, height) in [(-1i16, 4i16), (i16::MIN, 4), (2, -1)] {
        let mut patch = picture();
        patch[0..2].copy_from_slice(&width.to_le_bytes());
        patch[2..4].copy_from_slice(&height.to_le_bytes());
        assert_eq!(drawn(&patch), NOTHING, "{width} by {height}");

        let mut screen = vec![0; SCREENWIDTH * SCREENHEIGHT];
        draw_patch_flipped(&mut screen, 0, 0, Patch(&patch));
        assert!(screen.iter().all(|&pixel| pixel == 0));
    }
}

#[test]
fn a_digit_wider_than_the_status_bar_is_an_error() {
    let mut wad = shareware_wad();
    let mut digit = wad.lump_by_name("STTNUM0").unwrap().to_vec();
    digit[0..2].copy_from_slice(&200i16.to_le_bytes());
    wad.add_wad(pwad(&[("STTNUM0".to_string(), digit)]), "wide")
        .unwrap();

    let mut doom = Doom::new(&wad, GameMode::Shareware).unwrap();
    doom.start_game(Skill::Medium, 1, 1);
    doom.tick().unwrap();
    assert_eq!(doom.display().err().unwrap().to_string(), "Bad V_CopyRect");
}
