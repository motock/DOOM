//! That the checks of maps know where a player can walk.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use common::walk::Walk;
use rustdoom::addons::add_map_data;
use rustdoom::mapmaker::compile;
use rustdoom::play::GameMode;
use rustdoom::rdata::RenderData;

/// Two rooms side by side; `{}` says more about the one in the east.
const ROOMS: &str = "\
map E1M1
sector west
floor 0 FLOOR4_8
ceiling 128 CEIL3_5
wall STARTAN3
area 0,0 0,256 256,256 256,0
sector east like west
area 256,0 256,256 512,256 512,0
{}
thing player1 64,64
thing player2 64,192
thing player3 448,64
thing player4 448,192
thing deathmatch 128,64
thing deathmatch 128,192
thing deathmatch 384,64
thing deathmatch 384,192
";

const WEST: (i32, i32) = (128, 128);
const EAST: (i32, i32) = (384, 128);

fn walk(east: &str) -> Walk {
    let mut wad = shareware_wad();
    let data = RenderData::new(&wad).unwrap();
    let text = ROOMS.replace("{}", east);
    let file = compile(&text, &wad, &data, GameMode::Shareware).unwrap();
    add_map_data(&mut wad, &data, GameMode::Shareware, file, "rooms").unwrap();
    Walk::new(&wad, 1)
}

/// Whether one gets from the west to the east, and back.
fn ways(east: &str) -> (bool, bool) {
    let walk = walk(east);
    (
        walk.reach(WEST).contains(&EAST),
        walk.reach(EAST).contains(&WEST),
    )
}

#[test]
fn a_step_of_24_is_climbed_and_one_of_25_is_not() {
    assert_eq!(ways("floor 24 FLOOR4_8"), (true, true));
    assert_eq!(ways("floor 25 FLOOR4_8"), (false, true));
    assert_eq!(ways("floor -25 FLOOR4_8"), (true, false));
}

#[test]
fn a_room_of_56_is_high_enough_and_one_of_55_is_not() {
    assert_eq!(ways("ceiling 56 CEIL3_5"), (true, true));
    assert_eq!(ways("ceiling 55 CEIL3_5"), (false, false));
    // Under the edge, with a step down.
    assert_eq!(
        ways("floor -64 FLOOR4_8\nceiling 50 CEIL3_5"),
        (false, false)
    );
}

#[test]
fn a_line_that_lets_nobody_through_is_a_wall() {
    let east = "floor 0 FLOOR4_8\nline 256,0 256,256 block";
    assert_eq!(ways(east), (false, false));
}

#[test]
fn a_lift_takes_one_up() {
    let east = "floor 72 FLOOR4_8\ntag lift\nline 256,256 256,0 special 62 lift";
    assert_eq!(ways(east), (true, true));
}

#[test]
fn a_teleporter_works_from_its_front() {
    // At the north of the west is a pad that leads to the east, which is
    // too high to climb.
    let walk = walk(
        "floor 72 FLOOR4_8
tag there
thing teleport 384,128
sector pad like west
area 0,256 0,320 256,320 256,256
line 0,256 256,256 special 97 there",
    );
    let pad = (128, 288);
    let from_west = walk.reach(WEST);
    assert!(from_west.contains(&EAST) && !from_west.contains(&pad));
    assert!(walk.reach(pad).contains(&WEST));
}
