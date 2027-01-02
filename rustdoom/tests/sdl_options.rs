//! The command line of `rustdoom-sdl`.

#[path = "../src/bin/rustdoom-sdl/options.rs"]
mod options;

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use options::{NetOptions, Options};

fn parse(line: &str) -> Result<Options, String> {
    Options::parse(line.split_whitespace().map(str::to_string))
}

fn refusal(line: &str) -> String {
    parse(line).err().expect("the options are taken")
}

#[test]
fn all_options_are_taken() {
    let options = parse(
        "-iwad a.wad -2 -fullscreen -skill 4 -warp 1 3 -playdemo DEMO1 -frames 10 \
         -nosound -nomusic -config c -nomouse -devparm",
    )
    .unwrap();
    assert_eq!(options.iwad, Some(PathBuf::from("a.wad")));
    assert_eq!(options.multiply, Some(2));
    assert_eq!(options.skill, Some(4));
    assert_eq!(options.warp, Some((1, 3)));
    assert_eq!(options.playdemo.as_deref(), Some("DEMO1"));
    assert_eq!(options.frames, Some(10));
    assert_eq!(options.config, Some(PathBuf::from("c")));
    assert!(options.fullscreen && options.nosound && options.nomusic);
    assert!(options.nomouse && options.devparm);
}

#[test]
fn without_options_nothing_is_asked_for() {
    let options = parse("").unwrap();
    assert_eq!(options.frames, None);
    assert_eq!(options.iwad, None);
    assert!(!options.nosound);
}

#[test]
fn files_of_maps_are_taken_up_to_the_next_option() {
    let options = parse("-file a.wad b.wad -warp 1 3 -file c.wad").unwrap();
    let files = ["a.wad", "b.wad", "c.wad"].map(PathBuf::from);
    assert_eq!(options.files, files);
    assert_eq!(options.warp, Some((1, 3)));
    assert!(parse("").unwrap().files.is_empty());
}

#[test]
fn a_file_option_without_a_file_is_refused() {
    assert_eq!(refusal("-file"), "-file needs a file");
    assert_eq!(refusal("-file -nosound"), "-file needs a file");
}

/// An environment that has both the home of Unix and that of Windows.
fn homes(name: &str) -> Option<OsString> {
    match name {
        "HOME" => Some("unix".into()),
        "USERPROFILE" => Some("windows".into()),
        _ => None,
    }
}

#[test]
fn the_settings_are_in_the_home_directory_of_the_system() {
    let home = if cfg!(windows) { "windows" } else { "unix" };
    assert_eq!(
        parse("").unwrap().settings_file(homes),
        Some(Path::new(home).join(".doomrc"))
    );
}

#[test]
fn the_settings_file_that_is_named_is_taken() {
    let options = parse("-config c").unwrap();
    assert_eq!(options.settings_file(homes), Some(PathBuf::from("c")));
    assert_eq!(options.settings_file(|_| None), Some(PathBuf::from("c")));
}

#[test]
fn without_a_home_directory_there_is_no_settings_file() {
    let options = parse("").unwrap();
    assert_eq!(options.settings_file(|_| None), None);
    assert_eq!(options.settings_file(|_| Some(OsString::new())), None);
}

#[test]
fn a_number_of_frames_is_not_negative() {
    assert_eq!(refusal("-frames -1"), "-frames takes 0 or more");
    assert_eq!(parse("-frames 0").unwrap().frames, Some(0));
}

#[test]
fn an_option_without_its_value_is_refused() {
    assert_eq!(refusal("-frames"), "-frames needs a number");
    assert_eq!(refusal("-frames ten"), "-frames needs a number");
    assert_eq!(refusal("-warp 1"), "-warp needs a number");
    assert_eq!(refusal("-iwad"), "-iwad needs a file");
    assert_eq!(refusal("-what"), "unknown option -what");
}

#[test]
fn a_network_game_has_a_player_and_others() {
    let options = parse("-net 2 one two:5030 -port 5031 -altdeath -skill 4").unwrap();
    assert_eq!(options.skill, Some(4));
    let net = NetOptions {
        player: 2,
        others: vec!["one".to_string(), "two:5030".to_string()],
        port: 5031,
        deathmatch: 2,
        ..NetOptions::default()
    };
    assert_eq!(options.net, Some(net));
}

#[test]
fn all_options_of_a_network_game_are_taken() {
    let line = "-dup 2 -extratic -deathmatch -nomonsters -respawn -net 1 one";
    let net = NetOptions {
        player: 1,
        others: vec!["one".to_string()],
        port: 5029,
        dup: 2,
        extratic: true,
        deathmatch: 1,
        nomonsters: true,
        respawn: true,
    };
    assert_eq!(parse(line).unwrap().net, Some(net));
}

#[test]
fn a_network_game_without_a_player_number_is_refused() {
    assert_eq!(refusal("-net one"), "-net needs a number");
}

#[test]
fn a_port_there_is_not_is_refused() {
    assert_eq!(refusal("-net 1 one -port 65536"), "-port takes 0 to 65535");
}

#[test]
fn rules_of_a_network_game_without_one_are_refused() {
    assert_eq!(refusal("-deathmatch -warp 1 1"), "-deathmatch needs -net");
}

#[test]
fn a_demo_does_not_play_over_the_network() {
    let line = "-net 1 one -playdemo DEMO1";
    assert_eq!(refusal(line), "-playdemo and -net do not go together");
}

#[test]
fn the_readme_names_every_option_of_a_network_game() {
    let readme = include_str!("../README.md");
    for option in options::NET_OPTIONS {
        assert!(readme.contains(&format!("`{option}")), "{option}");
    }
    let port = NetOptions::default().port;
    assert!(readme.contains(&format!("UDP port than {port}")));
}
