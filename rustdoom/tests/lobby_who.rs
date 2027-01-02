//! What players tell each other about themselves before a game.

mod common;

use common::shareware_wad;
use rustdoom::net::lobby::who::{new_token, Name, WadId};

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

#[test]
fn a_token_does_not_come_twice() {
    assert_ne!(new_token(), new_token());
}
