//! The name and the address that are kept for playing with others.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use std::path::{Path, PathBuf};

use common::shareware_wad;
use rustdoom::doom::Doom;
use rustdoom::misc::net_settings::NetSettings;
use rustdoom::play::GameMode;

fn settings(name: &str, address: &str) -> NetSettings {
    NetSettings {
        name: name.to_string(),
        address: address.to_string(),
    }
}

/// What is kept of these after they were given to the menu.
fn taken(name: &str, address: &str) -> NetSettings {
    let wad = shareware_wad();
    let mut doom = Doom::new(&wad, GameMode::Shareware).unwrap();
    doom.menu.apply_net_settings(&settings(name, address));
    doom.menu.net_settings()
}

/// A file of this test that is not there yet.
fn new_file(test: &str) -> PathBuf {
    let name = format!("rustdoom-net-settings-{}-{test}", std::process::id());
    std::env::temp_dir().join(name)
}

#[test]
fn the_file_is_beside_that_of_the_other_settings() {
    let file = NetSettings::file(&Path::new("home").join(".doomrc"));
    assert_eq!(file, Path::new("home").join(".doomrc-net"));
}

#[test]
fn what_is_stored_is_loaded() {
    let file = new_file("stored");
    let kept = settings("ANNA B.", "MY-HOST:5030");
    kept.store(&file).unwrap();
    let bytes = std::fs::read(&file).unwrap();
    let loaded = NetSettings::load(&file);
    std::fs::remove_file(&file).unwrap();
    assert_eq!(bytes, b"name ANNA B.\naddress MY-HOST:5030\n");
    assert_eq!(loaded.unwrap(), kept);
}

#[test]
fn without_a_file_nothing_is_kept() {
    let loaded = NetSettings::load(&new_file("none")).unwrap();
    assert_eq!(loaded, NetSettings::default());
}

#[test]
fn a_directory_is_not_a_file() {
    assert!(NetSettings::load(&std::env::temp_dir()).is_err());
}

#[test]
fn lines_that_are_not_known_are_passed_over() {
    let file = b"\xff\xfe\nname\nport 7\r\naddress 10.0.0.2\r\nname BOB\nname ANNA\n";
    assert_eq!(NetSettings::parse(file), settings("BOB", "10.0.0.2"));
}

#[test]
fn a_menu_without_a_file_has_a_name_and_no_address() {
    assert_eq!(taken("", ""), settings("PLAYER", ""));
}

#[test]
fn the_menu_takes_what_was_typed() {
    assert_eq!(
        taken("bob", "10.0.0.2:5030"),
        settings("BOB", "10.0.0.2:5030")
    );
}

#[test]
fn what_can_not_have_been_typed_is_not_taken() {
    let none = settings("PLAYER", "");
    assert_eq!(taken("THIRTEEN WIDE", "10.0.0.2 -X"), none);
    assert_eq!(taken("B\u{f6}B", &"A".repeat(61)), none);
    assert_eq!(taken("A\u{1b}[2J", "HOST\u{0}"), none);
}
