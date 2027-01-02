//! Flats, light tables and the palette when they are not what they
//! should be.

mod common;

use std::process::Command;

use common::shareware_wad;
use common::spoil::{pwad, refusal};
use rustdoom::rdata::{PictureLookup, Pictures, RenderData};
use rustdoom::wad::{lump_name, Wad};

fn with_new_lumps(lumps: &[(&str, &[u8])]) -> Wad {
    let lumps: Vec<(String, Vec<u8>)> = lumps
        .iter()
        .map(|(name, contents)| (name.to_string(), contents.to_vec()))
        .collect();
    let mut wad = shareware_wad();
    wad.add_wad(pwad(&lumps), "new").unwrap();
    wad
}

#[test]
fn light_tables_that_are_cut_short_are_refused() {
    let colormap = shareware_wad().lump_by_name("COLORMAP").unwrap().to_vec();
    let load = |length: usize| {
        let wad = with_new_lumps(&[("COLORMAP", &colormap[..length])]);
        RenderData::new(&wad)
            .map(|_| ())
            .map_err(|err| err.to_string())
    };
    for length in [0, 256, 33 * 256 - 1] {
        assert_eq!(load(length), Err("COLORMAP is too short".to_string()));
    }
    // The last of the 34 tables is not used.
    assert_eq!(load(33 * 256), Ok(()));
}

#[test]
fn a_floor_that_is_no_flat_is_refused() {
    // The name of sector 3's floor is at byte 4 of its 26.
    let floor = |name: &str| {
        refusal(|map| {
            let at = 26 * 3 + 4;
            map.lump("SECTORS")[at..at + 8].copy_from_slice(&lump_name(name));
        })
    };
    // A lump before the flats, one after them, and the mark at the
    // start of the shareware flats, which is empty.
    for name in ["PLAYPAL", "E1M1", "F_END", "F1_START"] {
        assert_eq!(
            floor(name),
            format!("R_FlatNumForName: {name} is not a flat")
        );
    }
    assert_eq!(floor("NOSUCH"), "R_FlatNumForName: NOSUCH not found");
}

#[test]
fn an_animation_outside_the_flats_is_refused() {
    let flat = [0u8; 4096];
    let wad = with_new_lumps(&[("NUKAGE1", &flat), ("NUKAGE2", &flat), ("NUKAGE3", &flat)]);
    assert_eq!(
        RenderData::new(&wad).err().unwrap().to_string(),
        "P_InitPicAnims: bad cycle from NUKAGE1 to NUKAGE3"
    );
}

#[test]
fn flats_are_still_found() {
    let wad = shareware_wad();
    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };
    let sky = pictures.flat_num_for_name(&lump_name("F_SKY1")).unwrap();
    assert!((0..data.numflats).contains(&sky));
}

/// The tool's pictures of a map are drawn in the colours of PLAYPAL.
#[test]
fn a_shot_without_a_whole_palette_is_an_error() {
    let dir = std::env::temp_dir().join(format!("rustdoom-palette-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    // The shareware WAD with its directory changed: PLAYPAL comes
    // first, and its size is at byte 4 of its entry.
    let mut file = std::fs::read(common::shareware_path()).unwrap();
    let directory = i32::from_le_bytes(file[8..12].try_into().unwrap()) as usize;
    assert_eq!(&file[directory + 8..directory + 16], b"PLAYPAL\0");
    file[directory + 4..directory + 8].copy_from_slice(&767i32.to_le_bytes());
    std::fs::write(dir.join("short.wad"), file).unwrap();

    let run = Command::new(env!("CARGO_BIN_EXE_rustdoom"))
        .current_dir(&dir)
        .args(["shot", "short.wad", "E1M1", "out.ppm"])
        .output()
        .unwrap();

    assert_eq!(run.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&run.stderr),
        "Error: PLAYPAL is too short\n"
    );
    assert!(!dir.join("out.ppm").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}
