//! Saving while a demo plays, and levels with more in them than a saved
//! game of the original holds.

mod common;

use common::shareware_wad;
use rustdoom::fixed::Fixed;
use rustdoom::game::{Game, GameState};
use rustdoom::info::MT_BARREL;
use rustdoom::play::player::TicCmd;
use rustdoom::play::{GameMode, Skill};
use rustdoom::rdata::{Pictures, RenderData};
use rustdoom::wad::Wad;

const IDLE: [TicCmd; 4] = [TicCmd {
    forwardmove: 0,
    sidemove: 0,
    angleturn: 0,
    consistancy: 0,
    chatchar: 0,
    buttons: 0,
}; 4];

/// The buttons of a command that is to save in the sixth slot, and of
/// one that is to pause.
const SAVE: u8 = 0x80 | 2 | (5 << 2);
const PAUSE: u8 = 0x80 | 1;

/// Plays DEMO1 for 100 tics, with these buttons in its 50th.
fn play(wad: &Wad, buttons: u8) -> Game {
    let data = RenderData::new(wad).unwrap();
    let pictures = Pictures { wad, data: &data };
    let mut demo = wad.lump_by_name("DEMO1").unwrap().to_vec();
    demo[13 + 4 * 50 + 3] = buttons;

    let mut game = Game::new(GameMode::Shareware);
    game.defered_play_demo(demo);
    for _ in 0..100 {
        game.ticker(wad, &pictures, &IDLE).unwrap();
    }
    assert!(game.demoplayback);
    assert_eq!(game.state, GameState::Level);
    game
}

#[test]
fn a_demo_does_not_save() {
    let game = play(&shareware_wad(), SAVE);
    assert!(game.saved.is_none());
    assert_eq!(game.savedescription, "");
    assert_eq!(game.savegameslot, 0);
    assert_eq!(game.world.as_ref().unwrap().players[0].message, None);
}

#[test]
fn a_demo_still_pauses() {
    assert!(play(&shareware_wad(), PAUSE).paused);
}

#[test]
fn the_demos_of_the_game_press_no_special_button() {
    let wad = shareware_wad();
    for name in ["DEMO1", "DEMO2", "DEMO3"] {
        // After 13 bytes there are four for each tic, the buttons last,
        // and a mark at the end.
        let demo = wad.lump_by_name(name).unwrap();
        let (tics, _) = demo[13..demo.len() - 1].as_chunks::<4>();
        assert!(tics.len() > 2000, "{name}");
        assert!(tics.iter().all(|tic| tic[3] & 0x80 == 0), "{name}");
    }
}

#[test]
fn a_level_with_very_many_things_is_saved_and_loaded() {
    let wad = shareware_wad();
    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };
    let mut game = Game::new(GameMode::Shareware);
    game.defered_init_new(Skill::Easy, 1, 1);
    game.ticker(&wad, &pictures, &IDLE).unwrap();

    let world = game.world.as_mut().unwrap();
    for _ in 0..5000 {
        world.spawn_mobj(Fixed::ZERO, Fixed::ZERO, Fixed::ZERO, MT_BARREL);
    }
    let things = world.thinkers.mobjs().count();
    game.do_save_game();
    let (_, save) = game.saved.take().unwrap();
    assert!(save.len() > 0x10_0000);

    let mut other = Game::new(GameMode::Shareware);
    other.load_game(save);
    other.ticker(&wad, &pictures, &IDLE).unwrap();
    assert_eq!(other.load_error, None);
    assert_eq!(other.world.unwrap().thinkers.mobjs().count(), things);
}
