//! Things that were removed while others still refer to them. The C
//! game keeps a pointer to the freed memory and reads there what the
//! thing last was.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::fixed::Fixed;
use rustdoom::info::{MT_HEAD, MT_POSSESSED, MT_PUFF, MT_SPAWNFIRE, S_POSS_RUN1, S_POSS_STND};
use rustdoom::play::mobj::ONFLOORZ;
use rustdoom::play::thinker::ThinkerId;
use rustdoom::play::{GameMode, GameSettings, Skill, World};
use rustdoom::rdata::{Pictures, RenderData};
use rustdoom::render::point_to_angle2;
use rustdoom::wad::Wad;

/// E1M1 without monsters.
fn empty_e1m1(wad: &Wad) -> World {
    let data = RenderData::new(wad).unwrap();
    let pictures = Pictures { wad, data: &data };
    let mut settings = GameSettings::single_player(GameMode::Shareware, Skill::Medium, 1, 1);
    settings.nomonsters = true;
    World::new(wad, &pictures, settings).unwrap()
}

/// Spawns a thing `dx` units along the corridor from the player.
fn spawn(world: &mut World, dx: i32, kind: usize) -> ThinkerId {
    let body = world.thinkers.mobj(world.players[0].mo.unwrap());
    let (x, y) = (body.x + Fixed::from_int(dx), body.y);
    world.spawn_mobj(x, y, ONFLOORZ, kind)
}

#[test]
fn a_removed_target_is_read_as_it_last_was() {
    let wad = shareware_wad();
    let mut world = empty_e1m1(&wad);
    let monster = spawn(&mut world, 128, MT_HEAD);
    let target = spawn(&mut world, 200, MT_PUFF);
    world.thinkers.mobj_mut(target).health = 77;
    let last = world.thinkers.mobj(target).clone();
    world.thinkers.mobj_mut(monster).target = Some(target);

    world.remove_mobj(target);
    world.ticker();
    world.ticker();

    let read = world.thinkers.mobj(target);
    assert_eq!((read.x, read.y, read.z), (last.x, last.y, last.z));
    assert_eq!(read.health, 77);
    assert!(world.thinkers.mobjs().all(|(id, _)| id != target));
}

#[test]
fn a_new_thing_does_not_take_the_place_of_one_referred_to() {
    let wad = shareware_wad();
    let mut world = empty_e1m1(&wad);
    let monster = spawn(&mut world, 128, MT_HEAD);
    let target = spawn(&mut world, 200, MT_PUFF);
    world.thinkers.mobj_mut(monster).target = Some(target);
    world.remove_mobj(target);
    world.ticker();
    world.ticker();

    let new = spawn(&mut world, 200, MT_SPAWNFIRE);

    assert_ne!(new, target);
    assert_eq!(world.thinkers.mobj(target).kind, MT_PUFF);
}

#[test]
fn the_place_of_a_thing_nobody_refers_to_is_used_again() {
    let wad = shareware_wad();
    let mut world = empty_e1m1(&wad);
    let gone = spawn(&mut world, 200, MT_PUFF);
    world.remove_mobj(gone);
    world.ticker();
    world.ticker();

    assert!(world.thinkers.get(gone).is_none());
    assert_eq!(spawn(&mut world, 200, MT_PUFF), gone);
}

#[test]
fn a_monster_gives_up_a_removed_target() {
    let wad = shareware_wad();
    let mut world = empty_e1m1(&wad);
    let monster = spawn(&mut world, 128, MT_POSSESSED);
    let target = spawn(&mut world, 200, MT_PUFF);
    world.thinkers.mobj_mut(monster).target = Some(target);
    world.remove_mobj(target);
    world.ticker();
    world.ticker();

    // This runs A_Chase. What can not be shot is no target, and the
    // player is out of sight.
    world.set_mobj_state(monster, S_POSS_RUN1);

    assert_eq!(world.thinkers.mobj(monster).state, S_POSS_STND);
}

#[test]
fn the_dead_player_turns_to_a_removed_attacker() {
    let wad = shareware_wad();
    let mut world = empty_e1m1(&wad);
    let body = world.players[0].mo.unwrap();
    let killer = spawn(&mut world, 128, MT_POSSESSED);
    world.damage_mobj(body, Some(killer), Some(killer), 200);
    world.remove_mobj(killer);

    // Half a turn at 5 degrees a tic, and time to come to rest.
    for _ in 0..100 {
        world.ticker();
    }

    let (m, k) = (world.thinkers.mobj(body), world.thinkers.mobj(killer));
    assert_eq!(m.angle, point_to_angle2(m.x, m.y, k.x, k.y));
}
