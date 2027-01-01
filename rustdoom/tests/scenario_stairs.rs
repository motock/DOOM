//! The stairs of E1M3 that build themselves (`EV_BuildStairs`), with
//! the player started just before the line that sets them off.
//!
//! See `tests/common/scenario.rs` for how the C game's trace is made.

mod common;

use common::scenario::{run, Change, Scenario};

const STAIRS: Scenario = Scenario {
    name: "stairs",
    skill: 3,
    map: 3,
    changes: &[Change::Thing(0, [-200, -1600, 180, 1])],
    script: &[
        run(5, 0, 0, 0, 0),
        run(30, 25, 0, 0, 0),
        run(150, 0, 0, 0, 0),
        run(200, 25, 0, 0, 0),
    ],
    start: include_str!("demos/stairs.txt"),
    hash: 0x16f598d6,
};

/// The tag of line 967, which builds the stairs.
const TAG: i16 = 14;

#[test]
fn stairs_are_built_as_in_the_c_game() {
    let mut heights = Vec::new();
    STAIRS.check(|world| {
        let step = world.level.sectors.iter().find(|s| s.tag == TAG);
        heights.push(step.unwrap().floorheight);
    });
    assert!(heights[heights.len() - 1] > heights[0]);
}
