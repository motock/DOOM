//! The teleporter of E1M5, with an imp standing where it leads
//! (`EV_Teleport`, `P_TeleportMove`).
//!
//! See `tests/common/scenario.rs` for how the C game's trace is made.

mod common;

use common::scenario::{run, Change, Scenario};
use rustdoom::fixed::Fixed;

const TELEPORT: Scenario = Scenario {
    name: "teleport",
    skill: 3,
    map: 5,
    changes: &[
        Change::Thing(0, [-800, 1620, 270, 1]),
        // An imp on the teleport's landing.
        Change::Thing(1, [160, -32, 90, 3001]),
    ],
    script: &[
        run(5, 0, 0, 0, 0),
        run(40, 25, 0, 0, 0),
        run(100, 0, 0, 0, 0),
        run(100, 25, 0, 0, 0),
    ],
    start: include_str!("demos/teleport.txt"),
    hash: 0x0ebf9055,
};

#[test]
fn a_teleporter_crushes_who_stands_there_as_in_the_c_game() {
    let landing = (Fixed::from_int(160), Fixed::from_int(-32));
    let mut kills_on_landing = None;
    TELEPORT.check(|world| {
        let player = &world.players[0];
        let body = world.thinkers.mobj(player.mo.unwrap());
        if (body.x, body.y) == landing && kills_on_landing.is_none() {
            kills_on_landing = Some(player.killcount);
        }
    });
    assert_eq!(kills_on_landing, Some(1));
}
