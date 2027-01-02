//! What the states of things do, and that they do not do what the
//! states of weapons do.

mod common;

use common::{shareware_wad, spoil};
use rustdoom::fixed::Fixed;
use rustdoom::info::*;
use rustdoom::play::World;

/// Puts a zombie that is after the player into a state.
fn zombie_in(world: &mut World, state: usize) {
    let player = world.players[0].mo.unwrap();
    let (x, y) = {
        let body = world.thinkers.mobj(player);
        (body.x + Fixed::from_int(64), body.y)
    };
    let zombie = world.spawn_mobj(x, y, Fixed::MIN, MT_POSSESSED);
    world.thinkers.mobj_mut(zombie).target = Some(player);
    world.set_mobj_state(zombie, state);
}

#[test]
fn every_state_of_a_thing_can_be_entered() {
    let start = spoil::start(&shareware_wad()).unwrap();
    for state in S_BLOOD1..NUMSTATES {
        zombie_in(&mut start.clone(), state);
    }
}

#[test]
fn the_actions_that_are_not_written_yet_are_noted() {
    let mut world = spoil::start(&shareware_wad()).unwrap();
    zombie_in(&mut world, S_FATT_ATK1);
    assert_eq!(world.unported.len(), 1);
    assert_eq!(world.unported[0].0, "a DOOM II monster's action");
}

#[test]
#[should_panic(expected = "not a thing's action: FirePistol")]
fn a_thing_does_not_fire_a_players_weapon() {
    let mut world = spoil::start(&shareware_wad()).unwrap();
    zombie_in(&mut world, S_PISTOL2);
}
