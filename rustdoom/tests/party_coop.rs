//! Four players on one side, close together and shooting: who dies comes
//! back at his start, or at another's when something is in the way, his
//! body stays, and weapons and keys stay for the others (`G_DoReborn`,
//! `G_CheckSpot`, `P_GiveWeapon`, `P_TouchSpecialThing`).
//!
//! See `tests/common/party.rs` for how the C game's sums are made.

mod common;

use common::party::Party;
use common::scenario::Change;
use rustdoom::info::MT_MISC4;
use rustdoom::play::player::{PlayerState, IT_BLUECARD, MAXPLAYERS};

const COOP: Party = Party {
    name: "coop",
    skill: 3,
    map: 1,
    deathmatch: 0,
    players: 4,
    tics: 8000,
    seed: 3,
    changes: &[
        // The starts of the four players, in each other's way.
        Change::Thing(0, [1000, -3600, 90, 1]),
        Change::Thing(1, [1034, -3600, 180, 2]),
        Change::Thing(2, [1000, -3566, 270, 3]),
        Change::Thing(3, [1034, -3566, 0, 4]),
        // Weapons, keys, and a few things with power.
        Change::Thing(10, [1050, -3500, 0, 2001]),
        Change::Thing(11, [1010, -3500, 0, 5]),
        Change::Thing(12, [970, -3500, 0, 2003]),
        Change::Thing(13, [1050, -3450, 0, 38]),
        Change::Thing(14, [1010, -3450, 0, 2002]),
        Change::Thing(15, [970, -3450, 0, 2046]),
        Change::Thing(16, [1010, -3400, 0, 2024]),
        Change::Thing(17, [990, -3400, 0, 2022]),
        Change::Thing(18, [990, -3340, 0, 8]),
    ],
    sums: &[
        0x901e0564, 0x376c2fbf, 0x9cbdbe90, 0x3d23d077, 0xd2e18d0f, 0x534e5983, 0xb8d7c186,
        0x54ffc6f0, 0xfcf3fdb1, 0x075ddfc8, 0xbcc35d27, 0x749bbb33, 0x3118bf3a, 0xf82d0e80,
        0xb080e7d0, 0x909b3369, 0xcf38b659, 0x0f037e29, 0xc3aba619, 0x3cf5ea89, 0x6d3bbb6b,
        0x6b440d20, 0xb0cabd64,
    ],
};

#[test]
fn a_team_comes_back_and_shares_what_it_finds_as_in_the_c_game() {
    let mut alive = [true; MAXPLAYERS];
    let (mut at_another, mut with_card, mut card_stays) = (0, [false; MAXPLAYERS], true);
    COOP.check(|game| {
        let world = game.world.as_ref().unwrap();
        for i in 0..MAXPLAYERS {
            let player = &world.players[i];
            let now = player.playerstate == PlayerState::Live;
            if now && !alive[i] {
                // Not yet two steps from where he came back.
                let body = world.thinkers.mobj(player.mo.unwrap());
                let near = |start: usize| {
                    let start = world.playerstarts[start].unwrap();
                    ((body.x.0 >> 16) - start.x as i32).abs() < 17
                        && ((body.y.0 >> 16) - start.y as i32).abs() < 17
                };
                at_another += (!near(i) && (0..MAXPLAYERS).any(near)) as i32;
            }
            alive[i] = now;
            with_card[i] |= player.cards[IT_BLUECARD];
        }
        card_stays &= world.thinkers.mobjs().any(|(_, mo)| mo.kind == MT_MISC4);
    });
    assert!(at_another > 0);
    assert_eq!(with_card, [true; MAXPLAYERS]);
    assert!(card_stays);
}
