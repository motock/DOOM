//! Rockets into barrels and monsters in front of the player of E1M1:
//! `P_RadiusAttack`, and barrels setting off barrels.
//!
//! See `tests/common/scenario.rs` for how the C game's trace is made.

mod common;

use common::scenario::{run, Change, Scenario};
use rustdoom::info::MT_BARREL;
use rustdoom::play::user::{BT_ATTACK, BT_CHANGE, BT_WEAPONSHIFT};

const ROCKET: Scenario = Scenario {
    name: "rocket",
    skill: 3,
    map: 1,
    changes: &[
        // A rocket launcher, a former human, an imp, two barrels and
        // a demon.
        Change::Thing(10, [1056, -3600, 90, 2003]),
        Change::Thing(11, [1000, -3350, 270, 3004]),
        Change::Thing(12, [1100, -3350, 270, 3001]),
        Change::Thing(14, [1056, -3430, 270, 2035]),
        Change::Thing(15, [1090, -3400, 270, 2035]),
        Change::Thing(17, [1056, -3320, 270, 3002]),
    ],
    script: &[
        // Over the launcher, to pick it up.
        run(5, 25, 0, 0, 0),
        run(50, 0, 0, 0, 0),
        run(1, 0, 0, 0, BT_CHANGE | 4 << BT_WEAPONSHIFT),
        run(60, 0, 0, 0, 0),
        run(20, 0, 0, 0, BT_ATTACK),
        run(10, 0, 0, 0, 0),
        run(40, 0, 0, 1, BT_ATTACK),
        run(150, 0, 0, 0, BT_ATTACK),
    ],
    start: include_str!("demos/rocket.txt"),
    hash: 0x01eca0a5,
};

#[test]
fn rockets_and_barrels_explode_as_in_the_c_game() {
    let mut barrels = Vec::new();
    let mut kills = 0;
    ROCKET.check(|world| {
        let things = world.thinkers.mobjs();
        barrels.push(things.filter(|(_, m)| m.kind == MT_BARREL).count());
        kills = world.players[0].killcount;
    });
    assert_eq!(barrels[0] - barrels[barrels.len() - 1], 2);
    assert_eq!(kills, 3);
}
