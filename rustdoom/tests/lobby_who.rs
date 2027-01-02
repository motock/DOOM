//! What players tell each other about themselves before a game.

mod common;

use common::shareware_wad;
use common::spoil::{pwad, with_e1m1};
use rustdoom::net::lobby::who::{new_token, Name, WadId};
use rustdoom::wad::Wad;

#[test]
fn a_name_keeps_what_can_be_drawn() {
    assert_eq!(Name::new("Jürgen").to_string(), "JRGEN");
    assert_eq!(Name::new("longer than twelve").to_string(), "LONGER THAN ");
    assert!(Name::new("\n\u{1f600}").is_empty());
}

#[test]
fn a_name_goes_into_twelve_bytes_and_comes_back() {
    let name = Name::new("romero");
    assert_eq!(name.to_bytes(), *b"ROMERO\0\0\0\0\0\0");
    assert_eq!(Name::from_bytes(name.to_bytes()), Some(name));
}

#[test]
fn bytes_that_are_no_name_are_refused() {
    // A small letter, the end of a line, and a letter after the end.
    for bytes in [
        b"rOMERO\0\0\0\0\0\0",
        b"\nOMERO\0\0\0\0\0\0",
        b"ROMERO\0\0\0\0\0A",
    ] {
        assert_eq!(Name::from_bytes(*bytes), None);
    }
}

#[test]
fn a_wad_is_known_by_its_directory() {
    let wad = WadId::new(&shareware_wad(), "doom1.wad");
    // Worked out from the file by another program.
    assert_eq!(wad.sum, 0xcce2_120b);
    assert_eq!(wad.name.to_string(), "DOOM1.WAD");
}

/// One with E1M1 in a second file, where its first thing has this angle.
fn with_angle(angle: i16) -> Wad {
    with_e1m1(|map| map.put("THINGS", 4, &[angle]))
}

#[test]
fn maps_of_other_files_are_a_part_of_it() {
    let (plain, added) = (shareware_wad(), with_angle(90));
    let (plain, added) = (WadId::new(&plain, "a.wad"), WadId::new(&added, "a.wad"));
    assert_ne!(plain.sum, added.sum);
    let same = WadId::new(&with_angle(90), "b.wad");
    assert_eq!(same.sum, added.sum);
}

#[test]
fn a_map_that_was_changed_in_its_place_is_another() {
    let (one, other) = (with_angle(90), with_angle(180));
    assert_ne!(WadId::new(&one, "a").sum, WadId::new(&other, "a").sum);
}

#[test]
fn the_name_tells_how_many_maps_were_added() {
    let mut wad = with_angle(90);
    let name = |wad: &Wad, file| WadId::new(wad, file).name.to_string();
    assert_eq!(name(&wad, "doom1.wad"), "DOOM1+1 MAP");
    for _ in 0..2 {
        let more = pwad(&[("E1M2".to_string(), vec![]), ("THINGS".to_string(), vec![])]);
        wad.add_wad(more, "more").unwrap();
    }
    assert_eq!(name(&wad, "doom1.wad"), "DOOM1+3 MAPS");
    assert_eq!(name(&wad, "a long name.wad"), "A LON+3 MAPS");
    assert_eq!(name(&wad, "D\u{f6}\u{f6}m.wad"), "DM+3 MAPS");
}

#[test]
fn a_token_does_not_come_twice() {
    assert_ne!(new_token(), new_token());
}
