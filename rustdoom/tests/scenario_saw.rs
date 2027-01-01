//! The chainsaw against monsters in front of the player of E1M1, who is
//! turned by it both ways (`A_Saw`).
//!
//! See `tests/common/scenario.rs` for how the C game's trace is made.

mod common;

use common::scenario::{change_wad, demo_lump, run, Change, Scenario};
use rustdoom::play::demo::Demo;
use rustdoom::play::player::WP_CHAINSAW;
use rustdoom::play::user::{BT_ATTACK, BT_CHANGE};
use rustdoom::play::GameMode;

const SAW: Scenario = Scenario {
    name: "saw",
    skill: 3,
    map: 1,
    changes: &[
        // A chainsaw, two demons and an imp.
        Change::Thing(10, [1056, -3600, 90, 2005]),
        Change::Thing(11, [1056, -3480, 270, 3002]),
        Change::Thing(12, [1000, -3470, 270, 3002]),
        Change::Thing(14, [1110, -3470, 270, 3001]),
    ],
    script: &[
        run(40, 0, 0, 0, 0),
        // The fist's key, which is the saw's too.
        run(1, 0, 0, 0, BT_CHANGE),
        run(60, 0, 0, 0, 0),
        run(60, 10, 0, 0, BT_ATTACK),
        run(150, 0, 0, 0, BT_ATTACK),
        run(50, 0, 0, 2, BT_ATTACK),
        run(150, 5, 0, 0, BT_ATTACK),
        run(100, 0, 0, -3, BT_ATTACK),
    ],
    start: include_str!("demos/saw.txt"),
    hash: 0x397c6d6f,
};

#[test]
fn the_chainsaw_cuts_as_in_the_c_game() {
    let mut kills = 0;
    SAW.check(|world| {
        let player = &world.players[0];
        if player.readyweapon == WP_CHAINSAW {
            kills = player.killcount;
        }
    });
    assert_eq!(kills, 2);
}

#[test]
fn an_empty_script_is_a_demo_without_tics() {
    let lump = demo_lump(3, 1, &[]);
    assert_eq!(lump.len(), 14);
    assert_eq!(lump.last(), Some(&0x80));
    let demo = Demo::parse(&lump, GameMode::Shareware).unwrap();
    assert!(demo.tics.is_empty());
}

#[test]
fn a_run_is_the_same_command_for_each_of_its_tics() {
    let lump = demo_lump(3, 1, &[run(2, 25, -1, -3, 1)]);
    let demo = Demo::parse(&lump, GameMode::Shareware).unwrap();
    assert_eq!(demo.tics.len(), 2);
    for cmds in &demo.tics {
        let cmd = &cmds[0];
        assert_eq!(cmd.forwardmove, 25);
        assert_eq!(cmd.sidemove, -1);
        assert_eq!(cmd.angleturn, -768);
        assert_eq!(cmd.buttons, 1);
    }
}

#[test]
#[should_panic(expected = "no lump E1M0")]
fn a_change_to_a_map_that_is_not_there_is_refused() {
    let mut bytes = std::fs::read(common::shareware_path()).unwrap();
    change_wad(&mut bytes, 0, &[Change::Sector(0, 1)]);
}
