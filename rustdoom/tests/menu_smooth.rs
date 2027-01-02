//! The line of the options that turns smooth motion on and off, and
//! what is kept of it.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::doom::Doom;
use rustdoom::game::{Event, KEY_DOWNARROW, KEY_UPARROW};
use rustdoom::menu::{MenuId, KEY_ENTER, KEY_ESCAPE};
use rustdoom::misc::net_settings::NetSettings;
use rustdoom::misc::own_settings::OwnSettings;
use rustdoom::play::{GameMode, Skill};
use rustdoom::render::SCREENWIDTH;
use rustdoom::wad::Wad;

/// A game on E1M1 with the options up.
fn options(wad: &Wad, offered: bool) -> Doom<'_> {
    let mut doom = Doom::new(wad, GameMode::Shareware).unwrap();
    if offered {
        doom.menu.offer_smooth_motion();
    }
    doom.start_game(Skill::Medium, 1, 1);
    for _ in 0..3 {
        doom.tick().unwrap();
        doom.wipegamestate = Some(doom.game.state);
        doom.display().unwrap();
    }
    press(&mut doom, &[KEY_ESCAPE, b'o' as usize, KEY_ENTER]);
    assert_eq!(doom.menu.position(), (MenuId::Options, 0));
    doom
}

fn press(doom: &mut Doom, keys: &[usize]) {
    for &key in keys {
        doom.post_event(Event::KeyDown(key));
        doom.tick().unwrap();
        doom.display().unwrap();
    }
}

#[test]
fn the_options_are_the_originals_unless_it_is_offered() {
    let wad = shareware_wad();
    let mut doom = options(&wad, false);
    press(&mut doom, &[KEY_UPARROW]);
    assert_eq!(doom.menu.position(), (MenuId::Options, 7));
}

#[test]
fn the_last_line_turns_it_off_and_on() {
    let wad = shareware_wad();
    let mut doom = options(&wad, true);
    assert!(doom.menu.smooth);
    press(&mut doom, &[KEY_UPARROW]);
    assert_eq!(doom.menu.position(), (MenuId::Options, 8));
    press(&mut doom, &[KEY_ENTER]);
    assert!(!doom.menu.smooth);
    press(&mut doom, &[KEY_ENTER]);
    assert!(doom.menu.smooth);
    press(&mut doom, &[KEY_DOWNARROW]);
    assert_eq!(doom.menu.position(), (MenuId::Options, 0));
}

#[test]
fn the_screen_shows_whether_it_is_on() {
    let wad = shareware_wad();
    let mut doom = options(&wad, true);
    press(&mut doom, &[KEY_UPARROW]);
    let on = doom.screen.clone();
    press(&mut doom, &[KEY_ENTER]);
    if let Some(dir) = std::env::var_os("RUSTDOOM_PICTURES") {
        let mut ppm = b"P6 320 200 255\n".to_vec();
        ppm.extend(doom.screen.iter().flat_map(|&i| doom.colors[i as usize]));
        let file = std::path::Path::new(&dir).join("smooth.ppm");
        std::fs::write(file, ppm).unwrap();
    }
    let changed = |row: usize| {
        let row = row * SCREENWIDTH..(row + 1) * SCREENWIDTH;
        on[row.clone()] != doom.screen[row]
    };
    assert!((154..168).any(changed));
}

#[test]
fn nothing_is_left_on_the_status_bar() {
    let wad = shareware_wad();
    let mut doom = options(&wad, true);
    let bar = |doom: &Doom| doom.screen[168 * SCREENWIDTH..].to_vec();
    let (mut with, mut without) = (bar(&doom), bar(&options(&wad, false)));
    assert!(with == without);
    press(&mut doom, &[KEY_UPARROW, KEY_ENTER, KEY_ESCAPE]);
    let mut other = options(&wad, false);
    press(&mut other, &[KEY_UPARROW, KEY_UPARROW, KEY_ESCAPE]);
    (with, without) = (bar(&doom), bar(&other));
    assert!(with == without);
}

fn settings(smooth: bool) -> OwnSettings {
    OwnSettings {
        net: NetSettings {
            name: "ANNA".to_string(),
            address: "10.0.0.2".to_string(),
        },
        smooth,
    }
}

#[test]
fn it_is_on_unless_the_file_says_otherwise() {
    assert!(OwnSettings::default().smooth);
    for on in ["", "smooth 1\n", "smooth\n", "smooth yes\n", "\u{0}"] {
        assert!(OwnSettings::parse(on.as_bytes()).smooth, "{on:?}");
    }
    assert!(!OwnSettings::parse(b"smooth 0\r\n").smooth);
    assert!(!OwnSettings::parse(b"\xff\nsmooth 0\nsmooth 1\n").smooth);
}

#[test]
fn it_is_kept_with_the_name_and_the_address() {
    let bytes = settings(false).to_bytes();
    assert_eq!(bytes, b"name ANNA\naddress 10.0.0.2\nsmooth 0\n");
    assert_eq!(OwnSettings::parse(&bytes), settings(false));
    assert!(settings(true).to_bytes().ends_with(b"\nsmooth 1\n"));
    // A version that does not know of it reads the rest.
    assert_eq!(NetSettings::parse(&bytes), settings(false).net);
}

#[test]
fn what_is_stored_is_loaded() {
    let name = format!("rustdoom-own-settings-{}", std::process::id());
    let file = std::env::temp_dir().join(name);
    let before = OwnSettings::load(&file);
    settings(false).store(&file).unwrap();
    let after = OwnSettings::load(&file);
    std::fs::remove_file(&file).unwrap();
    assert_eq!(before.unwrap(), OwnSettings::default());
    assert_eq!(after.unwrap(), settings(false));
    assert!(OwnSettings::load(&std::env::temp_dir()).is_err());
}

#[test]
fn the_menu_takes_what_was_kept() {
    let wad = shareware_wad();
    let mut doom = Doom::new(&wad, GameMode::Shareware).unwrap();
    doom.menu.apply_own_settings(&settings(false));
    assert!(!doom.menu.smooth);
    assert_eq!(doom.menu.own_settings(), settings(false));
}
