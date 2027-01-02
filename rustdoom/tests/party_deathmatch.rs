//! Four players against each other. They start and come back at spots
//! picked by the random numbers, with all keys, and count frags
//! (`G_DeathMatchSpawnPlayer`, `P_KillMobj`), the oldest of 32 bodies
//! goes when another is left (`bodyque`), and by the later rules what was
//! picked up comes back (`P_RespawnSpecials`).
//!
//! See `tests/common/party.rs` for how the C game's sums are made.

mod common;

use common::party::Party;
use rustdoom::play::mobj::ITEMQUESIZE;
use rustdoom::play::player::NUMCARDS;
use rustdoom::play::reborn::BODYQUESIZE;

const DEATHMATCH: Party = Party {
    name: "dmatch",
    skill: 4,
    map: 5,
    deathmatch: 1,
    players: 4,
    tics: 5600,
    seed: 2,
    changes: &[],
    sums: &[
        0x40e0b5c3, 0x27d1f134, 0xd7b3671d, 0x5bd79ec4, 0x32808c8e, 0x5cf7fc0e, 0x74dc71d1,
        0x0fe36f6d, 0xdd179c5c, 0x28ebf78a, 0xe0d66c84, 0x14e85a57, 0x5d650558, 0x75571247,
        0x1db5710f, 0x97875348,
    ],
};

/// The players leave this map by its secret exit.
const TWO_LEVELS: Party = Party {
    name: "levels",
    skill: 4,
    map: 3,
    deathmatch: 1,
    players: 4,
    tics: 2800,
    seed: 2,
    changes: &[],
    sums: &[
        0xf1073076, 0xdf06befc, 0xaa3c55c3, 0x51489aa4, 0xa082be46, 0x6ec22d32, 0xa314f81d,
        0x9d00d55d,
    ],
};

const LATER_RULES: Party = Party {
    name: "altdeath",
    skill: 2,
    map: 1,
    deathmatch: 2,
    players: 4,
    tics: 16000,
    seed: 3,
    changes: &[],
    sums: &[
        0x5d3f690c, 0x0e37fdbc, 0xe426f6bf, 0xd30b0287, 0x248ee585, 0x22f7d3ce, 0x703c9eb4,
        0xe8ad305a, 0x1e43009b, 0xe30f1b19, 0xbd491a92, 0x9d33fc8c, 0x9d76ce98, 0x021ef911,
        0x256f1488, 0x08f452b8, 0xb4f866f3, 0x2950018e, 0x998a9068, 0x227a8669, 0xe550bbd8,
        0x7c998774, 0xe3f1c89e, 0x33fe6ae4, 0xf9696be7, 0xc7d371d4, 0xd63976ab, 0x89bc6cf0,
        0x2e34bd98, 0xf98f8b44, 0x5a1055a9, 0x30497d69, 0xa50385ed, 0x175b6f1c, 0x06b31fe2,
        0x8c9f3605, 0x2b703736, 0x78872ae2, 0xb81f14fd, 0x60584e91, 0x088d661f, 0xc2176a43,
        0xfb0ec303, 0x0497db98, 0x7686165f, 0x8f5ef907,
    ],
};

#[test]
fn a_deathmatch_goes_as_in_the_c_game() {
    let (mut frags, mut bodies) = ([[0; 4]; 4], 0);
    DEATHMATCH.check(|game| {
        let world = game.world.as_ref().unwrap();
        assert!(world.players.iter().all(|p| p.cards == [true; NUMCARDS]));
        frags = world.players.each_ref().map(|p| p.frags);
        bodies = world.bodyqueslot;
    });
    // The player who did it is the row, who died of it the column. One
    // who dies of himself or of the map has it in his own column.
    assert_eq!(
        frags,
        [[1, 0, 0, 0], [0, 5, 0, 0], [0, 0, 1, 0], [0, 0, 0, 3]]
    );
    assert!(bodies > BODYQUESIZE);
}

#[test]
fn four_players_go_to_the_next_level_as_in_the_c_game() {
    let mut maps = Vec::new();
    TWO_LEVELS.check(|game| {
        if maps.last() != Some(&game.map) {
            maps.push(game.map);
        }
    });
    assert_eq!(maps, [3, 9]);
}

#[test]
fn things_come_back_by_the_later_rules_as_in_the_c_game() {
    let (mut before, mut returned) = (0, 0);
    LATER_RULES.check(|game| {
        let world = game.world.as_ref().unwrap();
        // The place in the queue goes round.
        let taken = (world.iquetail + ITEMQUESIZE - before) % ITEMQUESIZE;
        before = world.iquetail;
        returned += taken;
    });
    assert!(returned > ITEMQUESIZE);
}
