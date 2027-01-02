//! Loading a saved game that can not be loaded: the game that is being
//! played goes on, and says so.

mod common;

use common::shareware_wad;
use rustdoom::doom::Doom;
use rustdoom::game::{Event, GameState};
use rustdoom::play::{GameMode, Skill};
use rustdoom::wad::Wad;

fn playing(wad: &Wad) -> Doom<'_> {
    let mut doom = Doom::new(wad, GameMode::Shareware).unwrap();
    doom.start_game(Skill::Hard, 1, 1);
    for _ in 0..30 {
        doom.tick().unwrap();
    }
    doom
}

/// The game as it would be saved now.
fn save(doom: &mut Doom) -> Vec<u8> {
    doom.game.do_save_game();
    doom.game.saved.take().unwrap().1
}

/// A game saved on E1M2 after some tics, and then spoiled
/// in different ways.
fn spoiled(wad: &Wad) -> [(&'static str, Vec<u8>); 4] {
    let mut doom = Doom::new(wad, GameMode::Shareware).unwrap();
    doom.start_game(Skill::Easy, 1, 2);
    for _ in 0..30 {
        doom.tick().unwrap();
    }
    let good = save(&mut doom);

    let mut version = good.clone();
    version[24 + 10] = b'9';
    let short = good[..good.len() / 2].to_vec();
    let mut end = good.clone();
    *end.last_mut().unwrap() = 0;
    // Nobody is in the game.
    let mut nobody = good;
    nobody[43] = 0;
    [
        ("version", version),
        ("short", short),
        ("end", end),
        ("nobody", nobody),
    ]
}

#[test]
fn a_game_goes_on_when_another_can_not_be_loaded() {
    let wad = shareware_wad();
    for (name, bad) in spoiled(&wad) {
        let mut doom = playing(&wad);
        let mut other = playing(&wad);

        doom.game.load_game(bad);
        doom.tick().unwrap();
        other.tick().unwrap();

        assert_eq!(doom.game.map, 1, "{name}");
        assert!(doom.menu.message_shown(), "{name}");
        // Nothing of what was read is left behind.
        assert_eq!(save(&mut doom), save(&mut other), "{name}");

        // Any key takes the message away, and the game goes on.
        for key in [Event::KeyDown(b'x' as usize), Event::KeyUp(b'x' as usize)] {
            doom.post_event(key);
        }
        for _ in 0..30 {
            doom.tick().unwrap();
            doom.display().unwrap();
        }
        assert!(!doom.menu.message_shown(), "{name}");
        assert!(!doom.quit, "{name}");
    }
}

#[test]
fn the_title_says_that_a_game_can_not_be_loaded() {
    let wad = shareware_wad();
    let mut doom = Doom::new(&wad, GameMode::Shareware).unwrap();
    doom.tick().unwrap();
    doom.display().unwrap();

    doom.game.load_game(b"no saved game".to_vec());
    doom.tick().unwrap();

    assert_eq!(doom.game.state, GameState::DemoScreen);
    assert!(doom.menu.message_shown());
    doom.display().unwrap();
}

#[test]
fn a_good_game_is_loaded_without_a_message() {
    let wad = shareware_wad();
    let mut doom = playing(&wad);
    let good = save(&mut doom);

    let mut title = Doom::new(&wad, GameMode::Shareware).unwrap();
    title.tick().unwrap();
    title.game.load_game(good);
    title.tick().unwrap();

    assert_eq!(title.game.state, GameState::Level);
    assert_eq!(title.game.world.as_ref().unwrap().leveltime, 31);
    assert!(!title.menu.message_shown());
}
