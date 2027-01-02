//! Maps from other WAD files: which ones are taken, and what is played
//! then.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use common::spoil::{pwad, MapLumps};
use rustdoom::addons::{add_map_data, add_maps};
use rustdoom::level::Level;
use rustdoom::play::GameMode;
use rustdoom::rdata::{Pictures, RenderData};
use rustdoom::wad::{lump_name_str, Wad, WadError};

/// The lumps of a map of the game, under the name of another.
fn lumps(of: &str, name: &str) -> MapLumps {
    let wad = shareware_wad();
    let marker = wad.get_num_for_name(of).unwrap();
    let mut lumps: Vec<_> = (marker..=marker + 10)
        .map(|lump| (lump_name_str(wad.lump_name(lump)), wad.lump(lump).to_vec()))
        .collect();
    lumps[0].0 = name.to_string();
    MapLumps(lumps)
}

fn add(wad: &mut Wad, file: Vec<u8>) -> Result<(), WadError> {
    let pictures = RenderData::new(wad).unwrap();
    add_map_data(wad, &pictures, GameMode::Shareware, file, "my.wad")
}

/// What is said to a file, which must not have changed anything.
fn refusal(file: Vec<u8>) -> String {
    let mut wad = shareware_wad();
    let before = wad.num_lumps();
    let err = add(&mut wad, file).expect_err("the file is taken");
    assert_eq!(wad.num_lumps(), before);
    err.to_string()
}

fn level(wad: &Wad, name: &str) -> Level {
    let data = RenderData::new(wad).unwrap();
    Level::load(wad, name, &Pictures { wad, data: &data }).unwrap()
}

#[test]
fn a_map_takes_the_place_of_the_games() {
    let mut wad = shareware_wad();
    let (first, second, third) = (
        level(&wad, "E1M1"),
        level(&wad, "E1M2"),
        level(&wad, "E1M3"),
    );
    add(&mut wad, pwad(&lumps("E1M2", "E1M1").0)).unwrap();
    assert_ne!(level(&wad, "E1M1"), first);
    assert_eq!(level(&wad, "E1M1"), second);
    assert_eq!(level(&wad, "E1M3"), third);
}

#[test]
fn of_several_files_the_last_one_counts() {
    let mut wad = shareware_wad();
    let third = level(&wad, "E1M3");
    add(&mut wad, pwad(&lumps("E1M2", "E1M1").0)).unwrap();
    add(&mut wad, pwad(&lumps("E1M3", "E1M1").0)).unwrap();
    assert_eq!(level(&wad, "E1M1"), third);
}

#[test]
fn a_file_may_have_several_maps() {
    let mut wad = shareware_wad();
    let (second, third) = (level(&wad, "E1M2"), level(&wad, "E1M3"));
    let mut both = lumps("E1M2", "E1M8").0;
    both.extend(lumps("E1M3", "E1M9").0);
    add(&mut wad, pwad(&both)).unwrap();
    assert_eq!(level(&wad, "E1M8"), second);
    assert_eq!(level(&wad, "E1M9"), third);
}

#[test]
fn a_file_with_anything_but_maps_is_refused() {
    let mut with_flat = lumps("E1M2", "E1M1").0;
    with_flat.push(("FLOOR0_1".to_string(), vec![0; 4096]));
    assert_eq!(
        refusal(pwad(&with_flat)),
        "my.wad: FLOOR0_1 is not a map, and only maps can be added"
    );
}

#[test]
fn a_map_the_game_does_not_have_is_refused() {
    assert_eq!(
        refusal(pwad(&lumps("E1M1", "E2M1").0)),
        "my.wad: this game has no map E2M1 to replace"
    );
    assert_eq!(
        refusal(pwad(&lumps("E1M1", "MAP01").0)),
        "my.wad: MAP01 is not a map, and only maps can be added"
    );
}

#[test]
fn a_map_without_all_its_lumps_in_order_is_refused() {
    let mut cut = lumps("E1M1", "E1M1").0;
    cut.pop();
    assert_eq!(
        refusal(pwad(&cut)),
        "my.wad: E1M1 has no lump BLOCKMAP in its place"
    );
    let mut swapped = lumps("E1M1", "E1M1").0;
    swapped.swap(1, 2);
    assert_eq!(
        refusal(pwad(&swapped)),
        "my.wad: E1M1 has no lump THINGS in its place"
    );
}

#[test]
fn a_map_that_can_not_be_played_is_refused() {
    let mut map = lumps("E1M1", "E1M1");
    map.put("SIDEDEFS", 28, &[9999]);
    assert_eq!(
        refusal(pwad(&map.0)),
        "my.wad: E1M1: sidedef sector 9999 is out of range (0..85)"
    );
    let mut map = lumps("E1M1", "E1M1");
    map.lump("THINGS").clear();
    assert!(refusal(pwad(&map.0)).starts_with("my.wad: E1M1: "));
}

#[test]
fn a_file_that_is_no_file_of_maps_is_refused() {
    assert_eq!(refusal(pwad(&[])), "my.wad: there is no map in it");
    let game = std::fs::read(common::shareware_path()).unwrap();
    assert_eq!(
        refusal(game),
        "my.wad: this is a whole game, not a file of maps"
    );
    assert_eq!(
        refusal(b"a text, not a WAD".to_vec()),
        "Wad file my.wad doesn't have IWAD or PWAD id"
    );
    let mut cut = pwad(&lumps("E1M1", "E1M1").0);
    cut.truncate(cut.len() - 1);
    assert_eq!(refusal(cut), "Wad file my.wad is cut short");
}

#[test]
fn a_file_that_is_not_there_is_an_error() {
    let mut wad = shareware_wad();
    let pictures = RenderData::new(&wad).unwrap();
    let path = std::path::Path::new("no/such.wad");
    let result = add_maps(&mut wad, &pictures, GameMode::Shareware, path);
    assert!(matches!(result, Err(WadError::Io(..))));
}
