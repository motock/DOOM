//! What the menu does not do in a network game, where one player can not
//! decide for the others.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::doom::Doom;
use rustdoom::game::{Event, GameState};
use rustdoom::menu::KEY_F1;
use rustdoom::net::game::{Table, Tics};
use rustdoom::net::setup::NetStart;
use rustdoom::play::player::TicCmd;
use rustdoom::play::{GameMode, Skill};

const KEY_F3: usize = KEY_F1 + 2;
const KEY_F7: usize = KEY_F1 + 6;

/// Presses a key in a network game, looks that a message is there in
/// place of what the key is for, says yes to it, and looks that the game
/// goes on.
fn refuses(key: usize) {
    let wad = shareware_wad();
    let mut doom = Doom::new(&wad, GameMode::Shareware).unwrap();
    let table = Table {
        consoleplayer: 0,
        numnodes: 2,
        ticdup: 1,
        extratics: false,
    };
    let start = NetStart {
        skill: Skill::Medium,
        episode: 1,
        map: 1,
        deathmatch: 0,
        nomonsters: false,
        respawn: false,
    };
    doom.start_net_game(&table, &start).unwrap();
    doom.post_event(Event::KeyDown(key));
    Tics::process_events(&mut doom).unwrap();
    assert!(doom.menu.message_shown());

    doom.post_event(Event::KeyDown(b'y' as usize));
    for _ in 0..10 {
        Tics::process_events(&mut doom).unwrap();
        Tics::run_tic(&mut doom, &[TicCmd::default(); 4]).unwrap();
    }
    assert!(!doom.menu.message_shown());
    assert_eq!(doom.game.state, GameState::Level);
    assert!(doom.game.netgame);
}

#[test]
fn a_game_is_not_loaded() {
    refuses(KEY_F3);
}

#[test]
fn the_game_is_not_ended_for_the_others() {
    refuses(KEY_F7);
}
