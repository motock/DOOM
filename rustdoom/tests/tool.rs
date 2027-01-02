//! The tool `rustdoom`, run as a program.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use std::path::PathBuf;
use std::process::{Command, Output};

use common::spoil::pwad;
use common::{shareware_path, shareware_wad};
use rustdoom::wad::lump_name_str;

fn tool(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rustdoom"))
        .args(args)
        .output()
        .unwrap()
}

/// A file with E1M2 as E1M1, for one test.
fn second_as_first(test: &str) -> PathBuf {
    let wad = shareware_wad();
    let marker = wad.get_num_for_name("E1M2").unwrap();
    let mut lumps: Vec<_> = (marker..=marker + 10)
        .map(|lump| (lump_name_str(wad.lump_name(lump)), wad.lump(lump).to_vec()))
        .collect();
    lumps[0].0 = "E1M1".to_string();
    let file = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{test}.wad"));
    std::fs::write(&file, pwad(&lumps)).unwrap();
    file
}

/// What `map` says of a map, without the line of its name.
fn summary(args: &[&str]) -> String {
    let iwad = shareware_path();
    let output = tool(&[&["map", iwad.to_str().unwrap()], args].concat());
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    text.split_once('\n').unwrap().1.to_string()
}

#[test]
fn a_map_of_another_file_is_shown_in_place_of_the_games() {
    let file = second_as_first("tool_map");
    let file = file.to_str().unwrap();
    assert_ne!(summary(&["E1M1"]), summary(&["E1M2"]));
    assert_eq!(summary(&["E1M1", "-file", file]), summary(&["E1M2"]));
}

#[test]
fn a_file_that_can_not_be_added_is_an_error() {
    let iwad = shareware_path();
    let iwad = iwad.to_str().unwrap();
    let output = tool(&["map", iwad, "E1M1", "-file", iwad]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(text.contains("this is a whole game"), "{text}");
}

#[test]
fn a_file_option_without_a_file_shows_the_usage() {
    for args in [
        &["map", "a.wad", "E1M1", "-file"][..],
        &["lumps", "a.wad", "-file", "b.wad"],
        &[],
    ] {
        let output = tool(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(String::from_utf8(output.stderr).unwrap().contains("usage:"));
    }
}

/// A file with a text, for one test.
fn text_file(test: &str, text: &str) -> PathBuf {
    let file = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{test}.txt"));
    std::fs::write(&file, text).unwrap();
    file
}

const ROOM: &str = "\
map E1M1
sector hall
floor 0 FLOOR4_8
ceiling 128 CEIL3_5
wall STARTAN3
area 0,0 0,256 256,256 256,0
thing player1 64,64
thing player2 64,192
thing player3 192,192
thing player4 192,64
thing deathmatch 128,64
thing deathmatch 64,128
thing deathmatch 192,128
thing deathmatch 128,192
";

#[test]
fn a_map_is_made_out_of_a_text() {
    let iwad = shareware_path();
    let (text, out) = (text_file("tool_room", ROOM), "tool_room.wad");
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(out);
    let [iwad, text, out] = [&iwad, &text, &out].map(|path| path.to_str().unwrap());
    let output = tool(&["compile", iwad, text, out]);
    assert!(output.status.success(), "{output:?}");
    let shown = summary(&["E1M1", "-file", out]);
    assert!(shown.contains("lines       4\n"), "{shown}");
}

#[test]
fn a_text_that_makes_no_map_is_told_with_its_line() {
    let iwad = shareware_path();
    let text = text_file("tool_bad", &ROOM.replace("STARTAN3", "NOSUCH"));
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("tool_bad.wad");
    let [iwad, text, out] = [&iwad, &text, &out].map(|path| path.to_str().unwrap());
    let output = tool(&["compile", iwad, text, out]);
    assert_eq!(output.status.code(), Some(1));
    let said = String::from_utf8(output.stderr).unwrap();
    assert!(
        said.contains("line 2: there is no texture NOSUCH"),
        "{said}"
    );
    assert!(!PathBuf::from(out).exists());
}
