//! Sets up levels and compares the things spawned with the C game.
//!
//! The expected numbers were read from linuxdoom-1.10 under a debugger,
//! stopped when it had set up a map (`P_SetupLevel`): the maps and skill
//! of the three shareware demos, and two more at the easiest and the
//! hardest skill. The hash is the one `-trace` writes.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::fixed::Fixed;
use rustdoom::info::S_PISTOLUP;
use rustdoom::play::player::PS_WEAPON;
use rustdoom::play::{GameMode, GameSettings, Skill, World};
use rustdoom::rdata::{Pictures, RenderData};

struct Expected {
    skill: i32,
    map: i32,
    count: usize,
    hash: u32,
    prndindex: u8,
    secrets: i32,
    kills: i32,
    items: i32,
}

const EXPECTED: [Expected; 5] = [
    // demo1
    Expected {
        skill: 2,
        map: 5,
        count: 216,
        hash: 0xf2eaf9cf,
        prndindex: 120,
        secrets: 9,
        kills: 91,
        items: 29,
    },
    // demo2
    Expected {
        skill: 2,
        map: 3,
        count: 310,
        hash: 0xca09b315,
        prndindex: 9,
        secrets: 7,
        kills: 74,
        items: 95,
    },
    // demo3
    Expected {
        skill: 2,
        map: 7,
        count: 267,
        hash: 0x941ebba5,
        prndindex: 207,
        secrets: 4,
        kills: 84,
        items: 84,
    },
    Expected {
        skill: 4,
        map: 8,
        count: 113,
        hash: 0xf0de1711,
        prndindex: 196,
        secrets: 1,
        kills: 41,
        items: 3,
    },
    Expected {
        skill: 0,
        map: 1,
        count: 90,
        hash: 0xdaebd9d7,
        prndindex: 140,
        secrets: 3,
        kills: 4,
        items: 37,
    },
];

#[test]
fn things_spawn_as_in_the_c_game() {
    let Some(wad) = shareware_wad() else { return };
    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };

    for want in &EXPECTED {
        let skill = Skill::from_number(want.skill).unwrap();
        let settings = GameSettings::single_player(GameMode::Shareware, skill, 1, want.map);
        let world = World::new(&wad, &pictures, settings).unwrap();
        let name = format!("E1M{} at skill {}", want.map, want.skill);

        assert_eq!(
            world.trace_hash(),
            (want.count, want.hash),
            "{name}: things"
        );
        assert_eq!(world.rng.prndindex, want.prndindex, "{name}: random index");
        assert_eq!(world.totalkills, want.kills, "{name}: monsters");
        assert_eq!(world.totalitems, want.items, "{name}: items");
        assert_eq!(world.totalsecret, want.secrets, "{name}: secrets");

        // The pistol is on its way up: one step from the bottom.
        let weapon = &world.players[0].psprites[PS_WEAPON];
        assert_eq!(weapon.state, Some(S_PISTOLUP), "{name}: weapon");
        assert_eq!(weapon.sy, Fixed(7995392), "{name}: weapon height");
    }
}

#[test]
fn things_are_linked_into_sectors_and_blocks() {
    let Some(wad) = shareware_wad() else { return };
    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };
    let settings = GameSettings::single_player(GameMode::Shareware, Skill::Medium, 1, 1);
    let mut world = World::new(&wad, &pictures, settings).unwrap();

    // Every thing can be reached from its sector's list.
    let in_lists = |world: &World| {
        let mut count = 0;
        for &first in &world.thinglists {
            let mut at = first;
            while let Some(id) = at {
                count += 1;
                at = world.thinkers.mobj(id).snext;
            }
        }
        count
    };
    let things = world.thinkers.mobjs().count();
    assert_eq!(in_lists(&world), things);

    // Taking one out and putting it back leaves as many.
    let player = world.players[0].mo.unwrap();
    world.unset_thing_position(player);
    assert_eq!(in_lists(&world), things - 1);
    world.set_thing_position(player);
    assert_eq!(in_lists(&world), things);
}
