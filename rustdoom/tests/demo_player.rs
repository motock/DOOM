//! Demos that are seen by a player who is not in them.

mod common;

use common::shareware_wad;
use rustdoom::doom::Doom;
use rustdoom::play::demo::Demo;
use rustdoom::play::GameMode;

/// DEMO1, which has player 0 only, seen by another.
fn demo_seen_by(player: u8) -> Vec<u8> {
    let mut lump = shareware_wad().lump_by_name("DEMO1").unwrap().to_vec();
    lump[8] = player;
    lump
}

#[test]
fn a_demo_seen_by_a_player_who_is_not_in_it_is_refused() {
    for player in [1, 3, 4, 255] {
        let err = Demo::parse(&demo_seen_by(player), GameMode::Shareware)
            .err()
            .unwrap();
        assert!(err.contains(&format!("player {player}")), "{err}");
    }
    assert!(Demo::parse(&demo_seen_by(0), GameMode::Shareware).is_ok());
}

#[test]
fn the_game_does_not_play_such_a_demo() {
    let wad = shareware_wad();
    for player in [1, 3, 4, 255] {
        let mut doom = Doom::new(&wad, GameMode::Shareware).unwrap();
        doom.game.advancedemo = false;
        doom.game.defered_play_demo(demo_seen_by(player));
        for _ in 0..3 {
            doom.tick().unwrap();
            doom.display().unwrap();
        }
        assert!(!doom.game.demoplayback);
        assert!(doom.game.world.is_none());
    }
}
