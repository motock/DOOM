//! Lines that do more than the original can stand: more lifts and
//! buttons at a time than it has places for, a door in a wall without a
//! back, a pillar without a ring around it.

mod common;

use common::saved::Saved;
use common::{shareware_wad, spoil};
use rustdoom::fixed::{Fixed, FRACUNIT};
use rustdoom::play::World;
use rustdoom::render::point_to_angle2;

const BT_USE: u8 = 2;

fn e1m1() -> World {
    spoil::start(&shareware_wad()).unwrap()
}

/// The lines that have nothing behind them and are long enough to stand
/// at.
fn walls(world: &World) -> Vec<usize> {
    let level = &world.level;
    (0..level.lines.len())
        .filter(|&line| {
            let line = &level.lines[line];
            let long = line.dx.0.abs().max(line.dy.0.abs()) >= 64 * FRACUNIT.0;
            long && line.backsector.is_none()
        })
        .collect()
}

/// Puts the player right in front of a line and has it used in a tic.
fn use_line(world: &mut World, line: usize) {
    let (x, y, dx, dy) = {
        let line = &world.level.lines[line];
        let start = &world.level.vertexes[line.v1];
        let middle = (
            start.x + Fixed(line.dx.0 / 2),
            start.y + Fixed(line.dy.0 / 2),
        );
        (middle.0, middle.1, line.dx, line.dy)
    };
    // The front is at the right hand of a line: a few units that way.
    let long = dx.0.abs().max(dy.0.abs()) / FRACUNIT.0;
    let (aside_x, aside_y) = (Fixed(dy.0 / long * 4), Fixed(-dx.0 / long * 4));

    let body = world.players[0].mo.unwrap();
    let body = world.thinkers.mobj_mut(body);
    (body.x, body.y) = (x + aside_x, y + aside_y);
    body.angle = point_to_angle2(body.x, body.y, x, y);
    world.players[0].usedown = false;
    world.players[0].cmd.buttons = BT_USE;
    world.ticker();
    world.players[0].cmd.buttons = 0;
}

fn lifts(world: &World) -> usize {
    world.activeplats.iter().flatten().count()
}

/// A level in which a line has made a lift of every sector without a
/// tag.
fn with_lifts() -> World {
    let mut world = e1m1();
    let line = walls(&world)[0];
    world.level.lines[line].special = 62;
    world.level.lines[line].tag = 0;
    use_line(&mut world, line);
    world
}

#[test]
fn more_than_thirty_lifts_move_and_come_to_rest() {
    let mut world = with_lifts();
    assert!(lifts(&world) > 60, "{}", lifts(&world));

    // Those that are at their lowest wait for three seconds, and then
    // go up again.
    for _ in 0..35 * 30 {
        world.ticker();
    }
    assert_eq!(lifts(&world), 0);
}

#[test]
fn more_than_thirty_lifts_are_saved_and_loaded() {
    let world = with_lifts();
    let saved = Saved::new(&world, e1m1());
    let loaded = saved.with(0, &[]).unwrap();
    assert_eq!(lifts(&loaded), lifts(&world));
}

#[test]
fn more_than_sixteen_buttons_pop_back() {
    let mut world = e1m1();
    let (off, on) = (world.switchlist[0], world.switchlist[1]);
    let walls: Vec<usize> = walls(&world).into_iter().take(20).collect();
    for (i, &line) in walls.iter().enumerate() {
        // Each opens a sector of its own.
        world.level.lines[line].special = 63;
        world.level.lines[line].tag = 100 + i as i16;
        world.level.sectors[i].tag = 100 + i as i16;
        let side = world.level.lines[line].sidenum[0] as usize;
        world.level.sides[side].toptexture = 0;
        world.level.sides[side].midtexture = off;
    }
    let pressed = |world: &World, texture: i16| {
        let side = |&line: &usize| world.level.lines[line].sidenum[0] as usize;
        let sides = walls.iter().map(side);
        sides
            .filter(|&side| world.level.sides[side].midtexture == texture)
            .count()
    };

    for &line in &walls {
        use_line(&mut world, line);
    }
    assert_eq!(pressed(&world, on), 20);

    for _ in 0..35 {
        world.ticker();
    }
    assert_eq!(pressed(&world, off), 20);
}

#[test]
fn a_door_without_a_back_does_not_open() {
    for special in [1, 31, 117, 118] {
        let mut world = e1m1();
        let line = walls(&world)[0];
        world.level.lines[line].special = special;
        use_line(&mut world, line);
        assert!(world.level.sectors.iter().all(|s| s.specialdata.is_none()));
    }
}

/// Uses a line that sinks the pillars with a tag, with this sector as
/// the one pillar.
fn donut(world: &mut World, pillar: usize) {
    let line = walls(world)[0];
    world.level.lines[line].special = 9;
    world.level.lines[line].tag = 100;
    world.level.sectors[pillar].tag = 100;
    use_line(world, line);
}

#[test]
fn a_pillar_without_a_ring_does_not_sink() {
    let mut world = e1m1();
    // A sector whose first line is a wall.
    let pillar = (0..world.level.sectors.len())
        .find(|&sector| {
            let first = world.level.sectors[sector].lines[0];
            world.level.lines[first].backsector.is_none()
        })
        .unwrap();
    donut(&mut world, pillar);
    assert!(world.level.sectors[pillar].specialdata.is_none());
}

#[test]
fn a_ring_with_a_wall_around_it_rises() {
    let mut moved = 0;
    for pillar in 0..e1m1().level.sectors.len() {
        let mut world = e1m1();
        let first = world.level.sectors[pillar].lines[0];
        let ring = match &world.level.lines[first] {
            line if line.backsector.is_none() => continue,
            line if line.frontsector == Some(pillar) => line.backsector.unwrap(),
            line => line.frontsector.unwrap(),
        };
        donut(&mut world, pillar);

        // Unless it is where it goes to already.
        moved += world.level.sectors[ring].specialdata.is_some() as usize;
    }
    assert!(moved > 0);
}
