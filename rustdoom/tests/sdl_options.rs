//! The command line of `rustdoom-sdl`.

#[path = "../src/bin/rustdoom-sdl/options.rs"]
mod options;

use std::path::PathBuf;

use options::Options;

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
