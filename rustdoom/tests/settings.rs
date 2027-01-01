//! Reads and writes the settings file and compares what is written
//! with the C game's.
//!
//! `traces/record.sh` has the C game read a file and write it again:
//! `tests/settings/default.cfg` is what it writes when there is none,
//! and `some_written.cfg` what becomes of `some.cfg`, which has numbers
//! in every notation, names it does not know, values of the wrong kind
//! and words with odd quotes.

use rustdoom::misc::settings::Settings;

const DEFAULT: &[u8] = include_bytes!("settings/default.cfg");
const SOME: &[u8] = include_bytes!("settings/some.cfg");
const SOME_WRITTEN: &[u8] = include_bytes!("settings/some_written.cfg");

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn the_settings_to_begin_with_are_the_c_games() {
    assert_eq!(text(&Settings::default().to_bytes()), text(DEFAULT));
    assert_eq!(Settings::parse(DEFAULT), Settings::default());
    assert_eq!(Settings::parse(b""), Settings::default());
}

#[test]
fn a_file_is_read_as_the_c_game_reads_it() {
    let settings = Settings::parse(SOME);
    assert_eq!(text(&settings.to_bytes()), text(SOME_WRITTEN));
    assert_eq!(Settings::parse(SOME_WRITTEN), settings);
}

#[test]
fn a_value_the_game_can_not_use_is_not_taken() {
    for line in [
        "sfx_volume 16",
        "sfx_volume -1",
        "sfx_volume 99999999999999999999",
        "sfx_volume loud",
        "sfx_volume 0x",
        "sfx_volume \n",
        "sfx_volume",
        "key_up 256",
        "screenblocks 2",
        "screenblocks 12",
        "detaillevel 2",
        "snd_channels 0",
        "usegamma 5",
        "mouseb_fire -2",
        "mouseb_fire 3",
        "joyb_fire 4",
        "chatmacro10 \"a\"",
    ] {
        assert_eq!(
            Settings::parse(line.as_bytes()),
            Settings::default(),
            "{line}"
        );
    }
}

#[test]
fn a_number_is_set_only_to_what_the_game_can_use() {
    let mut settings = Settings::default();
    assert!(settings.set_number("screenblocks", 11));
    assert!(!settings.set_number("screenblocks", 12));
    assert!(!settings.set_number("no_such_setting", 1));
    assert_eq!(settings.number("screenblocks"), 11);
}
