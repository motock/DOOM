//! Players and things of saved games with a number that stands for
//! nothing, or that counting on from would overflow.

mod common;

use common::saved::Saved;
use common::shareware_wad;
use rustdoom::game::{Event, Game, GameState};
use rustdoom::info::*;
use rustdoom::play::player::TicCmd;
use rustdoom::play::{GameMode, World};
use rustdoom::rdata::{Pictures, RenderData};

fn bad(what: &str, value: i32) -> Result<(), String> {
    Err(format!("the saved game has a bad {what}: {value}"))
}

/// The start of E1M1, where the first thing of the map is the player.
fn saved() -> Saved {
    let saved = Saved::e1m1(|_| {});
    assert_eq!(saved.bytes[saved.first_thing() + 192], 1);
    saved
}

#[test]
fn what_a_player_has_can_be_counted_on() {
    let saved = saved();
    // health, armor, the powers, frags, ammo and the most of it, shots
    // in a row, kills, items, secrets, and the red and gold of the
    // screen
    let health = [(36, "health"), (40, "armor")];
    let powers = (48..72).step_by(4).map(|at| (at, "power"));
    let counts = (100..116).step_by(4).chain((160..192).step_by(4));
    let counts = counts.chain([204, 208, 212, 216, 232, 236]);
    let all = health.into_iter().chain(powers);
    for (at, what) in all.chain(counts.map(|at| (at, "count"))) {
        assert_eq!(saved.long(at, i32::MAX), bad(what, i32::MAX), "{at}");
        assert_eq!(saved.long(at, i32::MIN), bad(what, i32::MIN), "{at}");
        assert_eq!(saved.long(at, 100), Ok(()), "{at}");
    }
}

#[test]
fn the_light_of_a_player_is_one_there_is() {
    let saved = saved();
    assert_eq!(saved.long(248, 3), bad("light of a gun", 3));
    assert_eq!(saved.long(248, 2), Ok(()));
    assert_eq!(saved.long(252, 33), bad("light table", 33));
    assert_eq!(saved.long(252, 32), Ok(()));
}

#[test]
fn a_player_changes_to_a_weapon_or_to_none() {
    let saved = saved();
    assert_eq!(saved.long(120, 9), bad("weapon", 9));
    assert_eq!(saved.long(120, 11), bad("weapon", 11));
    assert_eq!(saved.long(120, 8), Ok(()));
    assert_eq!(saved.long(120, 10), Ok(()));
}

#[test]
fn a_weapon_does_only_what_it_can() {
    let saved = saved();
    // The weapon in hand is the pistol. That of the fist or the shotgun
    // would be let go, or fire what is not there.
    let weapon = |state: usize| saved.with(264, &(state as u64).to_le_bytes()).map(|_| ());
    for state in [S_PISTOL, S_PISTOLDOWN, S_PISTOLUP, S_PISTOL4] {
        assert_eq!(weapon(state), Ok(()));
    }
    for state in [S_PUNCH1, S_SGUN2, S_PISTOLFLASH, S_PLAY] {
        assert_eq!(weapon(state), bad("state of a weapon", state as i32));
    }

    let flash = |state: usize| saved.with(288, &(state as u64).to_le_bytes()).map(|_| ());
    for state in [S_PISTOLFLASH, S_CHAINFLASH2, S_LIGHTDONE] {
        assert_eq!(flash(state), Ok(()));
    }
    for state in [S_PISTOL2, S_PUNCH1, S_POSS_ATK2] {
        assert_eq!(flash(state), bad("state of a weapon", state as i32));
    }

    assert_eq!(saved.long(272, i32::MIN), bad("time of a weapon", i32::MIN));
}

#[test]
fn a_thing_is_in_a_state_of_things() {
    let saved = saved();
    let at = saved.first_thing();
    let state = |state: usize| {
        saved
            .with(at + 152, &(state as u64).to_le_bytes())
            .map(|_| ())
    };
    for weapon in [S_LIGHTDONE, S_PISTOL2, S_BFGFLASH2] {
        assert_eq!(state(weapon), bad("state of a thing", weapon as i32));
    }
    assert_eq!(state(S_BLOOD1), Ok(()));
    // Where a teleporter leads to is in no state.
    assert_eq!(state(S_NULL), Ok(()));
}

#[test]
fn the_numbers_of_a_thing_are_in_their_ranges() {
    let saved = saved();
    let at = saved.first_thing();
    for (field, what, good, wrong) in [
        (104, "size of a thing", 128 << 16, 1025 << 16),
        (108, "size of a thing", 0, -1),
        (144, "time of a thing", -1, -2),
        (164, "health", -10000, i32::MIN),
        (168, "direction", 8, 9),
        (168, "direction", 0, -1),
        (172, "count", 15, i32::MIN),
        (184, "count", 18, i32::MIN),
        (188, "count", 100, i32::MIN),
        (200, "player", 3, 4),
        (200, "player", 0, -1),
    ] {
        assert_eq!(saved.long(at + field, good), Ok(()), "{field}");
        assert_eq!(saved.long(at + field, wrong), bad(what, wrong), "{field}");
    }
}

#[test]
fn only_what_can_be_picked_up_is_picked_up() {
    let saved = saved();
    // The player's body, which looks like no such thing.
    let flags = saved.first_thing() + 160;
    assert_eq!(
        saved.long(flags, MF_SPECIAL),
        bad("thing to pick up", SPR_PLAY as i32)
    );
}

#[test]
fn a_body_belongs_to_a_player_of_the_game() {
    let saved = saved();
    let player = saved.first_thing() + 192;
    assert_eq!(saved.long(player, 2), bad("player", 1));
}

/// Plays a demo and saves it now and then. All that comes about in a
/// game must be taken when it is loaded.
fn saves_of(demo: &str) -> usize {
    let wad = shareware_wad();
    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };
    let mut game = Game::new(GameMode::Shareware);
    game.singledemo = true;
    game.defered_play_demo(wad.lump_by_name(demo).unwrap().to_vec());

    let mut start: Option<World> = None;
    let mut saves = 0;
    while !game.quit {
        game.ticker(&wad, &pictures, &[TicCmd::default(); 4])
            .unwrap();
        // All there is to have, at some point.
        if game.gametic == 1000 {
            for key in b"idkfa" {
                game.responder(Event::KeyDown(*key as usize));
            }
        }
        if let (GameState::Level, Some(world)) = (game.state, &game.world) {
            if game.gametic % 7 == 0 {
                let start = start.get_or_insert_with(|| {
                    let pictures = &pictures;
                    World::new(&wad, pictures, world.settings).unwrap()
                });
                let saved = Saved::new(world, start.clone());
                saved.with(0, &[]).unwrap();
                saves += 1;
            }
        }
    }
    saves
}

#[test]
fn what_happens_in_demo1_can_be_loaded() {
    assert!(saves_of("DEMO1") > 500);
}

#[test]
fn what_happens_in_demo2_can_be_loaded() {
    assert!(saves_of("DEMO2") > 500);
}

#[test]
fn what_happens_in_demo3_can_be_loaded() {
    assert!(saves_of("DEMO3") > 250);
}
