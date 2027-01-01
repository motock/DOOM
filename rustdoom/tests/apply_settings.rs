//! What the settings do in the game, and what the menu changes in
//! them. `tests/settings/some.cfg` is read; see `tests/settings.rs`.

mod common;

use common::shareware_wad;
use rustdoom::doom::Doom;
use rustdoom::game::{Event, KEY_DOWNARROW, KEY_RIGHTARROW};
use rustdoom::menu::{KEY_ENTER, KEY_ESCAPE};
use rustdoom::misc::settings::Settings;
use rustdoom::play::player::TicCmd;
use rustdoom::play::{GameMode, Skill};
use rustdoom::wad::Wad;

const SOME: &[u8] = include_bytes!("settings/some.cfg");

/// A game on E1M1 with the settings of a file.
fn game<'a>(wad: &'a Wad, file: &[u8]) -> Doom<'a> {
    let mut doom = Doom::new(wad, GameMode::Shareware).unwrap();
    doom.apply_settings(&Settings::parse(file)).unwrap();
    doom.start_game(Skill::Medium, 1, 1);
    doom.tick().unwrap();
    doom.display().unwrap();
    doom
}

fn command_after(doom: &mut Doom, event: Event) -> TicCmd {
    doom.post_event(event);
    doom.tick().unwrap();
    doom.game.world.as_ref().unwrap().players[0].cmd
}

#[test]
fn settings_come_back_as_they_were() {
    let wad = shareware_wad();
    let settings = Settings::parse(SOME);
    let doom = game(&wad, SOME);
    let mut stored = settings.clone();
    doom.store_settings(&mut stored);
    assert_eq!(stored, settings);
}

#[test]
fn the_size_of_the_view_is_that_of_the_settings() {
    let wad = shareware_wad();
    let doom = game(&wad, b"screenblocks 11\n");
    assert_eq!(doom.renderer.view_window(), (0, 0, 320, 200));
}

#[test]
fn a_key_that_was_changed_moves_the_player() {
    let wad = shareware_wad();
    let mut doom = game(&wad, b"key_up 105\n");
    let cmd = command_after(&mut doom, Event::KeyDown(b'i' as usize));
    assert!(cmd.forwardmove > 0);
}

#[test]
fn the_mouse_fires_with_the_button_of_the_settings() {
    let wad = shareware_wad();
    let click = || Event::Mouse {
        buttons: 1,
        x: 0,
        y: 0,
    };
    let fires = command_after(&mut game(&wad, b"mouseb_fire 0\n"), click());
    assert_eq!(fires.buttons & 1, 1);
    let none = command_after(&mut game(&wad, b"mouseb_fire -1\n"), click());
    assert_eq!(none.buttons & 1, 0);
}

#[test]
fn the_mouse_speed_of_the_menu_is_used_and_kept() {
    let wad = shareware_wad();
    let mut doom = game(&wad, b"mouse_sensitivity 7\n");
    // Options, down to the slider, one step up.
    for key in [
        KEY_ESCAPE,
        KEY_DOWNARROW,
        KEY_ENTER,
        KEY_DOWNARROW,
        KEY_DOWNARROW,
        KEY_DOWNARROW,
        KEY_DOWNARROW,
        KEY_RIGHTARROW,
    ] {
        doom.post_event(Event::KeyDown(key));
    }
    doom.tick().unwrap();

    let mut settings = Settings::default();
    doom.store_settings(&mut settings);
    assert_eq!(settings.number("mouse_sensitivity"), 8);
    assert_eq!(doom.game.input.controls.mouse_sensitivity, 8);
}
