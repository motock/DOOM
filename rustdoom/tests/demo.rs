//! Plays the start of the three shareware demos and compares each tic
//! with what the C game did.
//!
//! `tests/demos/demoN.txt` hold the first 200 lines of the traces in
//! `../traces`, written by linuxdoom-1.10 with `-trace`. A line is the
//! tic, the level time, the random index, the number of things, a hash
//! of every thing, and the player's position, angle, momentum, health,
//! armor and counts.
//!
//! The simulation is not complete, so a demo agrees only until
//! something happens that is not written yet: a monster sees the
//! player, a door opens, an item is picked up. The numbers below are
//! how many tics agree now; they may only go up. The random index is
//! left out until the flickering lights are written, which use it from
//! the first tic.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::play::demo::Demo;
use rustdoom::play::{GameMode, World};
use rustdoom::rdata::{Pictures, RenderData};

struct Expected {
    lump: &'static str,
    trace: &'static str,
    /// The map and the number of tics in the whole demo.
    map: i32,
    tics: usize,
    /// How many tics every thing in the level agrees for.
    things_agree: usize,
    /// How many tics the player's position, angle and momentum agree
    /// for.
    player_agrees: usize,
}

const EXPECTED: [Expected; 3] = [
    Expected {
        lump: "DEMO1",
        trace: include_str!("demos/demo1.txt"),
        map: 5,
        tics: 5026,
        things_agree: 47,
        player_agrees: 109,
    },
    Expected {
        lump: "DEMO2",
        trace: include_str!("demos/demo2.txt"),
        map: 3,
        tics: 3836,
        things_agree: 39,
        player_agrees: 86,
    },
    Expected {
        lump: "DEMO3",
        trace: include_str!("demos/demo3.txt"),
        map: 7,
        tics: 2134,
        // An item is picked up in the first tic.
        things_agree: 0,
        player_agrees: 105,
    },
];

/// How many lines agree from the start, looking at some of the fields.
fn agree(ours: &[String], theirs: &[&str], fields: std::ops::Range<usize>) -> usize {
    ours.iter()
        .zip(theirs)
        .take_while(|(a, b)| {
            let a: Vec<&str> = a.split(' ').collect();
            let b: Vec<&str> = b.split(' ').collect();
            a[fields.clone()] == b[fields.clone()]
        })
        .count()
}

#[test]
fn demos_start_as_in_the_c_game() {
    let Some(wad) = shareware_wad() else { return };
    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };

    for expected in &EXPECTED {
        let demo = Demo::parse(
            wad.lump_by_name(expected.lump).unwrap(),
            GameMode::Shareware,
        )
        .unwrap();
        assert_eq!(demo.settings.map, expected.map, "{}", expected.lump);
        assert_eq!(demo.tics.len(), expected.tics, "{}", expected.lump);

        let theirs: Vec<&str> = expected.trace.lines().collect();
        let mut world = World::new(&wad, &pictures, demo.settings.clone()).unwrap();
        let mut ours = Vec::new();
        for (gametic, cmds) in demo.tics.iter().take(theirs.len()).enumerate() {
            world.run_demo_tic(cmds);
            ours.push(world.trace_line(gametic as i32));
        }

        // tic and level time
        assert_eq!(
            agree(&ours, &theirs, 0..2),
            theirs.len(),
            "{}",
            expected.lump
        );

        // number of things and their hash
        let things = agree(&ours, &theirs, 3..5);
        // x, y, z, angle, momx, momy, momz
        let player = agree(&ours, &theirs, 5..12);
        eprintln!(
            "{}: things agree for {things} tics, the player for {player}",
            expected.lump
        );
        assert!(
            things >= expected.things_agree,
            "{}: {things}",
            expected.lump
        );
        assert!(
            player >= expected.player_agrees,
            "{}: {player}",
            expected.lump
        );
    }
}
