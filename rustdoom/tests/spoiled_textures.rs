//! Definitions of wall textures, and patches they are made of, that are
//! not what they should be. They are refused when the game starts.

mod common;

use common::{shareware_path, shareware_wad};
use rustdoom::rdata::RenderData;
use rustdoom::wad::{Wad, WadError};

/// The shareware WAD with a lump changed in its place.
fn with_lump(name: &str, change: impl FnOnce(&mut [u8])) -> Wad {
    let wad = shareware_wad();
    let lump = wad.lump_by_name(name).unwrap();
    let mut file = std::fs::read(shareware_path()).unwrap();
    let at = file
        .windows(lump.len())
        .position(|bytes| bytes == lump)
        .unwrap();
    change(&mut file[at..at + lump.len()]);

    let mut wad = Wad::new();
    wad.add_wad(file, "changed").unwrap();
    wad
}

/// The shareware WAD with this lump in place of the one of its name.
fn with_new_lump(name: &str, contents: &[u8]) -> Wad {
    let mut wad = shareware_wad();
    wad.add_wad(
        common::spoil::pwad(&[(name.to_string(), contents.to_vec())]),
        "new",
    )
    .unwrap();
    wad
}

fn refusal(wad: &Wad) -> String {
    match RenderData::new(wad) {
        Err(WadError::BadLump(what)) => what,
        Err(err) => panic!("another error: {err}"),
        Ok(_) => panic!("the textures are taken"),
    }
}

// The first texture of TEXTURE1 is AASTINKY, 24 by 72, in which the
// patch WALL00_3 is laid twice. That one is 16 by 144.
fn first_texture(lump: &[u8]) -> usize {
    i32::from_le_bytes(lump[4..8].try_into().unwrap()) as usize
}

fn sized(width: i16, height: i16) -> Wad {
    with_lump("TEXTURE1", |lump| {
        let at = first_texture(lump);
        lump[at + 12..at + 14].copy_from_slice(&width.to_le_bytes());
        lump[at + 14..at + 16].copy_from_slice(&height.to_le_bytes());
    })
}

#[test]
fn a_texture_without_a_size_is_refused() {
    for (width, height) in [(0, 72), (-1, 72), (24, 0), (24, -128), (i16::MIN, i16::MIN)] {
        assert_eq!(
            refusal(&sized(width, height)),
            format!("R_InitTextures: texture AASTINKY is {width} by {height}")
        );
    }
}

#[test]
fn more_columns_than_any_game_has_are_refused() {
    // One texture as wide as can be, named a thousand times.
    let mut lump = 1000i32.to_le_bytes().to_vec();
    for _ in 0..1000 {
        lump.extend(4004i32.to_le_bytes());
    }
    lump.extend(b"WIDE\0\0\0\0");
    lump.extend([0; 4]);
    lump.extend(i16::MAX.to_le_bytes());
    lump.extend(128i16.to_le_bytes());
    lump.extend([0; 4]);
    lump.extend(0i16.to_le_bytes());
    assert_eq!(
        refusal(&with_new_lump("TEXTURE1", &lump)),
        "R_InitTextures: texture WIDE is one too many"
    );
}

#[test]
fn a_patch_that_is_cut_short_is_refused() {
    let patch = shareware_wad().lump_by_name("WALL00_3").unwrap().to_vec();
    let width = i16::from_le_bytes([patch[0], patch[1]]) as usize;
    // Nothing, half a size, and a column short of its list of columns.
    for length in [0, 1, 7, 8 + 4 * (width - 1)] {
        let wad = with_new_lump("WALL00_3", &patch[..length]);
        let message = refusal(&wad);
        assert!(
            message.ends_with(" has a patch that is cut short: WALL00_3"),
            "{length}: {message}"
        );
    }
}

#[test]
fn a_patch_with_a_column_outside_of_it_is_refused() {
    let patch = shareware_wad().lump_by_name("WALL00_3").unwrap().to_vec();
    for offset in [patch.len() as i32, -1, i32::MAX] {
        let mut patch = patch.clone();
        patch[8..12].copy_from_slice(&offset.to_le_bytes());
        let message = refusal(&with_new_lump("WALL00_3", &patch));
        assert!(message.contains("cut short: WALL00_3"), "{message}");
    }
}

#[test]
fn a_column_without_its_end_goes_to_the_end_of_the_patch() {
    let mut patch = shareware_wad().lump_by_name("WALL00_3").unwrap().to_vec();
    let last = 8 + 4 * 15;
    let last = i32::from_le_bytes(patch[last..last + 4].try_into().unwrap());
    patch.truncate(last as usize + 10);

    let wad = with_new_lump("WALL00_3", &patch);
    let mut data = RenderData::new(&wad).unwrap();
    for texture in 0..data.textures.len() as i32 {
        let size = data.textures[texture as usize].compositesize as usize;
        assert_eq!(data.composite(&wad, texture).len(), size);
    }
}
