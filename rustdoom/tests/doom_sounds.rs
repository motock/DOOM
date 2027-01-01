//! What the program around the game adds to its list of sounds: the
//! menu's sounds, the music of the title and the volumes.

mod common;

use common::shareware_wad;
use rustdoom::doom::Doom;
use rustdoom::game::{Event, KEY_DOWNARROW, KEY_LEFTARROW, KEY_RIGHTARROW};
use rustdoom::info::{SFX_STNMOV, SFX_SWTCHN};
use rustdoom::menu::{KEY_ESCAPE, KEY_F4};
use rustdoom::play::sound::SoundEvent;
use rustdoom::play::{GameMode, Skill};
use rustdoom::sounds::S_MUSIC;
use rustdoom::wad::Wad;

/// The list after a tic in which the keys given were pressed.
fn sounds_after(doom: &mut Doom, keys: &[usize]) -> Vec<SoundEvent> {
    for &key in keys {
        doom.post_event(Event::KeyDown(key));
    }
    doom.tick().unwrap();
    doom.game.sounds.clone()
}

/// The sounds started, with their volumes. (The pitch is varied at
/// random.)
fn started(sounds: &[SoundEvent]) -> Vec<(usize, i32)> {
    sounds
        .iter()
        .filter_map(|event| match *event {
            SoundEvent::Start { sfx, volume, .. } => Some((sfx, volume)),
            _ => None,
        })
        .collect()
}

fn doom(wad: &Wad) -> Doom<'_> {
    Doom::new(wad, GameMode::Shareware).unwrap()
}

#[test]
fn the_title_comes_with_its_music_once() {
    let wad = shareware_wad();
    let mut doom = doom(&wad);
    let intro = S_MUSIC.iter().position(|&name| name == "intro").unwrap();
    let music = SoundEvent::ChangeMusic {
        music: intro,
        looping: false,
    };
    assert_eq!(sounds_after(&mut doom, &[]), [music]);
    assert_eq!(sounds_after(&mut doom, &[]), []);
}

#[test]
fn the_menu_is_heard() {
    let wad = shareware_wad();
    let mut doom = doom(&wad);
    sounds_after(&mut doom, &[]);
    let sounds = sounds_after(&mut doom, &[KEY_ESCAPE]);
    assert_eq!(started(&sounds), [(SFX_SWTCHN, 8)]);
}

#[test]
fn the_volume_of_the_sounds_is_that_of_the_slider() {
    let wad = shareware_wad();
    let mut doom = doom(&wad);
    sounds_after(&mut doom, &[]);
    sounds_after(&mut doom, &[KEY_F4]);
    // The slider clicks at the volume it had.
    let sounds = sounds_after(&mut doom, &[KEY_RIGHTARROW]);
    assert_eq!(started(&sounds), [(SFX_STNMOV, 8)]);
    let sounds = sounds_after(&mut doom, &[KEY_LEFTARROW]);
    assert_eq!(started(&sounds), [(SFX_STNMOV, 9)]);
}

#[test]
fn the_volume_of_the_music_is_passed_on() {
    let wad = shareware_wad();
    let mut doom = doom(&wad);
    sounds_after(&mut doom, &[]);
    sounds_after(&mut doom, &[KEY_F4, KEY_DOWNARROW]);
    let sounds = sounds_after(&mut doom, &[KEY_RIGHTARROW]);
    assert!(sounds.contains(&SoundEvent::MusicVolume(9)), "{sounds:?}");
}

#[test]
fn a_new_game_goes_on_with_the_music_of_a_pause() {
    let wad = shareware_wad();
    let mut doom = doom(&wad);
    doom.start_game(Skill::Medium, 1, 1);
    let sounds = sounds_after(&mut doom, &[]);
    assert!(!sounds.contains(&SoundEvent::ResumeMusic));

    doom.game.paused = true;
    doom.start_game(Skill::Medium, 1, 1);
    let sounds = sounds_after(&mut doom, &[]);
    assert!(sounds.contains(&SoundEvent::ResumeMusic), "{sounds:?}");
}
