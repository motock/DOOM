//! Sliding along a wall (`P_SlideMove`) across a teleporter.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::fixed::Fixed;
use rustdoom::info::MT_TELEPORTMAN;
use rustdoom::play::mobj::{Mobj, ONFLOORZ};
use rustdoom::play::{GameMode, GameSettings, Skill, World};
use rustdoom::rdata::{Pictures, RenderData};

/// A line of E1M1 that can be walked over, 4 units in front of the
/// place the player is put and with a wall close behind it.
const LINE: usize = 79;

/// Slides the player of E1M1 over `LINE` and into the wall behind it,
/// and returns the player's body. The line is given `special`, which
/// if it teleports leads to the start of the map.
fn slide_over_line(wad: &rustdoom::wad::Wad, special: i16) -> Mobj {
    let data = RenderData::new(wad).unwrap();
    let pictures = Pictures { wad, data: &data };
    let settings = GameSettings::single_player(GameMode::Shareware, Skill::Medium, 1, 1);
    let mut world = World::new(wad, &pictures, settings).unwrap();

    let body = world.players[0].mo.unwrap();
    let start = world.thinkers.mobj(body).clone();
    let sector = world.level.subsectors[start.subsector].sector;
    world.level.sectors[sector].tag = 99;
    world.spawn_mobj(start.x, start.y, ONFLOORZ, MT_TELEPORTMAN);
    world.level.lines[LINE].special = special;
    world.level.lines[LINE].tag = 99;

    assert!(world.teleport_move(body, Fixed::from_int(324), Fixed::from_int(-3232)));
    let m = world.thinkers.mobj_mut(body);
    m.z = m.floorz;
    m.momx = Fixed::from_int(-28);
    m.momy = Fixed::from_int(10);
    world.slide_move(body);

    world.thinkers.mobj(body).clone()
}

#[test]
fn a_teleporter_crossed_in_a_slide_stops_the_player() {
    let wad = shareware_wad();
    let m = slide_over_line(&wad, 97);

    // P_SlideMove reads the momentum again after the move up to the
    // wall, and EV_Teleport has taken it away.
    assert_eq!((m.momx, m.momy), (Fixed::ZERO, Fixed::ZERO));
    assert_eq!((m.x, m.y), (Fixed::from_int(1056), Fixed::from_int(-3616)));
}

#[test]
fn a_slide_over_a_plain_line_goes_on_along_the_wall() {
    let wad = shareware_wad();
    let m = slide_over_line(&wad, 0);

    assert_eq!(m.momx, Fixed::ZERO);
    assert_eq!(m.momy, Fixed(187250));
}
