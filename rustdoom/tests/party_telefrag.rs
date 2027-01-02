//! Four players round the teleporter of E1M5: who comes out of it while
//! another stands there kills him (`P_TeleportMove`), for a frag.
//!
//! See `tests/common/party.rs` for how the C game's sums are made.

mod common;

use common::party::Party;
use common::scenario::Change;
use rustdoom::fixed::Fixed;
use rustdoom::play::player::{PlayerState, MAXPLAYERS};

const TELEFRAG: Party = Party {
    name: "telefrag",
    skill: 2,
    map: 5,
    deathmatch: 0,
    players: 4,
    tics: 2800,
    seed: 12,
    changes: &[
        Change::Thing(0, [-820, 1600, 270, 1]),
        Change::Thing(1, [-780, 1600, 270, 2]),
        Change::Thing(2, [-820, 1640, 270, 3]),
        Change::Thing(3, [-780, 1640, 270, 4]),
    ],
    sums: &[
        0x57b0ec99, 0x61fb6ce0, 0xcd67ef42, 0xfa444b6e, 0xe75ac122, 0xf7d3948e, 0x61ffef20,
        0xb774ade4,
    ],
};

#[test]
fn a_player_who_teleports_onto_another_kills_him_as_in_the_c_game() {
    let landing = (Fixed::from_int(160), Fixed::from_int(-32));
    let mut alive = [true; MAXPLAYERS];
    let mut frags = [[0; MAXPLAYERS]; MAXPLAYERS];
    let mut crushed = 0;
    TELEFRAG.check(|game| {
        let world = game.world.as_ref().unwrap();
        let now = world
            .players
            .each_ref()
            .map(|player| player.playerstate == PlayerState::Live);
        for (killer, player) in world.players.iter().enumerate() {
            let body = world.thinkers.mobj(player.mo.unwrap());
            for victim in 0..MAXPLAYERS {
                let frag = player.frags[victim] > frags[killer][victim] && killer != victim;
                if frag && alive[victim] && (body.x, body.y) == landing {
                    crushed += 1;
                }
            }
            frags[killer] = player.frags;
        }
        alive = now;
    });
    assert!(crushed > 0);
}
