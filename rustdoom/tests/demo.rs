//! Plays the three shareware demos and compares every tic with what
//! the C game did.
//!
//! The C game, linuxdoom-1.10, wrote a line for each tic with `-trace`:
//! the tic, the level time, the random index, the number of things, a
//! hash of every thing and of the heights of the sectors, and the
//! player's position, angle, momentum, health, armor, counts, weapon in
//! hand, ammunition and weapons owned. The hash takes in the flags and
//! target of each thing. The whole traces are in `../traces`,
//! compressed; here are their first 200 lines (`tests/demos`), to show
//! where a difference begins, and a hash of each whole trace.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::play::demo::Demo;
use rustdoom::play::{GameMode, World};
use rustdoom::rdata::{Pictures, RenderData};

struct Expected {
    lump: &'static str,
    /// The first lines of the C game's trace.
    start: &'static str,
    map: i32,
    /// The number of tics in the demo, and so of lines in the trace.
    tics: usize,
    /// FNV-1a of the whole trace of the C game, as text.
    hash: u32,
    /// Its last line.
    last: &'static str,
}

const EXPECTED: [Expected; 3] = [
    Expected {
        lump: "DEMO1",
        start: include_str!("demos/demo1.txt"),
        map: 5,
        tics: 5026,
        hash: 0x41afe724,
        last:
            "5025 5026 181 198 cdb6c845 87385351 84364146 5767168 2514731840 0 0 0 0 36 61 7 1 1 103 0 0 0 23",
    },
    Expected {
        lump: "DEMO2",
        start: include_str!("demos/demo2.txt"),
        map: 3,
        tics: 3836,
        hash: 0x9236b2c5,
        last:
            "3835 3836 75 280 409c5d5c -9362093 -84944896 3145728 2688383391 0 0 0 0 0 41 14 0 2 140 34 0 0 7",
    },
    Expected {
        lump: "DEMO3",
        start: include_str!("demos/demo3.txt"),
        map: 7,
        tics: 2134,
        hash: 0x4230c2fa,
        last:
            "2133 2134 207 254 da41f2ec -91417116 -164628508 7340032 2593932736 0 0 0 0 68 20 9 0 2 70 14 0 0 7",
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
fn demos_play_as_in_the_c_game() {
    let wad = shareware_wad();
    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };

    for expected in &EXPECTED {
        let name = expected.lump;
        let demo = Demo::parse(wad.lump_by_name(name).unwrap(), GameMode::Shareware).unwrap();
        assert_eq!(demo.settings.map, expected.map, "{name}");
        assert_eq!(demo.tics.len(), expected.tics, "{name}");

        let mut world = World::new(&wad, &pictures, demo.settings).unwrap();
        let mut ours = Vec::new();
        for (gametic, cmds) in demo.tics.iter().enumerate() {
            world.run_demo_tic(cmds);
            ours.push(world.trace_line(gametic as i32));
        }

        // Nothing was wanted that is not written yet.
        assert_eq!(world.unported, [], "{name}");

        // The start, line by line, so that a failure says where.
        let theirs: Vec<&str> = expected.start.lines().collect();
        let same = agree(&ours, &theirs, 0..23);
        assert_eq!(
            same,
            theirs.len(),
            "{name}: tic {same} differs\n ours   {}\n theirs {}",
            ours[same.min(ours.len() - 1)],
            theirs[same.min(theirs.len() - 1)]
        );

        // The whole of it.
        assert_eq!(
            ours.last().map(String::as_str),
            Some(expected.last),
            "{name}: last tic"
        );
        let mut hash: u32 = 2166136261;
        for line in &ours {
            for byte in line.bytes().chain([b'\n']) {
                hash = (hash ^ byte as u32).wrapping_mul(16777619);
            }
        }
        assert_eq!(hash, expected.hash, "{name}: hash of the whole trace");
    }
}
