//! A crushing ceiling on the player and three monsters
//! (`T_MoveCeiling`, `PIT_ChangeSector`). No map of the shareware WAD
//! has one, so a line and a sector of E1M1 are changed into one.
//!
//! See `tests/common/scenario.rs` for how the C game's trace is made.

mod common;

use common::scenario::{run, Change, Scenario};

/// The sector that is made the crusher: the hollow before the start.
const SECTOR: usize = 37;

const CRUSHER: Scenario = Scenario {
    name: "crusher",
    skill: 3,
    map: 1,
    changes: &[
        Change::Thing(0, [1056, -3450, 90, 1]),
        // A former human, a demon and an imp, all in the sector.
        Change::Thing(10, [1000, -3200, 90, 3004]),
        Change::Thing(11, [1100, -3200, 270, 3002]),
        Change::Thing(12, [1056, -3100, 270, 3001]),
        // Ceiling Crush and Raise, by walking over.
        Change::Line(39, 73, 99),
        Change::Sector(SECTOR, 99),
    ],
    script: &[
        run(5, 0, 0, 0, 0),
        run(18, 25, 0, 0, 0),
        run(300, 0, 0, 0, 0),
        run(40, -25, 0, 0, 0),
        run(300, 0, 0, 0, 0),
    ],
    start: include_str!("demos/crusher.txt"),
    hash: 0x18461acf,
};

#[test]
fn a_ceiling_crushes_as_in_the_c_game() {
    let mut heights = Vec::new();
    let mut kills = 0;
    CRUSHER.check(|world| {
        heights.push(world.level.sectors[SECTOR].ceilingheight);
        kills = world.players[0].killcount;
    });
    let lowest = *heights.iter().min().unwrap();
    assert!(lowest < heights[0]);
    assert!(heights[heights.len() - 1] > lowest);
    assert_eq!(kills, 1);
}
