//! Where everything is drawn between two tics: on the way from where it
//! was to where it is, unless there is none.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::scenario::{run, Change, Scenario};
use common::shareware_wad;
use rustdoom::angle::Angle;
use rustdoom::fixed::{Fixed, FRACUNIT};
use rustdoom::info::{STATES, S_TFOG};
use rustdoom::play::demo::Demo;
use rustdoom::play::motion::Before;
use rustdoom::play::{GameMode, World};
use rustdoom::rdata::{Pictures, RenderData};
use rustdoom::render::{Scene, View};

const HALF: Fixed = Fixed(FRACUNIT.0 / 2);

/// What the first player sees between two tics.
fn between(world: &World, before: &Before, fraction: Fixed) -> (View, Scene) {
    let mut scene = Scene::default();
    world.scene_between(before, 0, fraction, &mut scene);
    let view = world.view_between(before, 0, fraction, Angle(0));
    (view, scene)
}

/// Plays a demo and shows `look` the world before and after each tic.
fn play(name: &str, mut look: impl FnMut(&World, &Before, &World)) {
    let wad = shareware_wad();
    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };
    let demo = Demo::parse(wad.lump_by_name(name).unwrap(), GameMode::Shareware).unwrap();
    let mut world = World::new(&wad, &pictures, demo.settings).unwrap();
    let mut before = Before::default();
    for cmds in &demo.tics {
        let was = world.clone();
        before.note(&world);
        world.run_demo_tic(cmds);
        look(&was, &before, &world);
    }
}

#[test]
fn at_the_end_of_the_way_everything_is_where_the_level_has_it() {
    play("DEMO1", |_, before, world| {
        let (view, scene) = between(world, before, FRACUNIT);
        assert_eq!(view, world.view(0));
        assert_eq!(scene, world.scene(0));
    });
}

#[test]
fn at_its_begin_the_eyes_the_sectors_and_the_weapon_are_where_they_were() {
    play("DEMO1", |was, before, world| {
        let (view, scene) = between(world, before, Fixed::ZERO);
        let old = was.view(0);
        assert_eq!(
            (view.x, view.y, view.z, view.angle),
            (old.x, old.y, old.z, old.angle)
        );
        for (height, sector) in scene.heights.iter().zip(&was.level.sectors) {
            assert_eq!(*height, (sector.floorheight, sector.ceilingheight));
        }
        for (offset, side) in scene.offsets.iter().zip(&was.level.sides) {
            assert_eq!(*offset, side.textureoffset);
        }
        let weapon = was.players[0].psprites[0];
        assert_eq!(
            (scene.weapon[0].sx, scene.weapon[0].sy),
            (weapon.sx, weapon.sy)
        );
    });
}

#[test]
fn what_moves_is_in_the_middle_halfway() {
    let middle = |a: Fixed, b: Fixed| a + Fixed((b - a).0 >> 1);
    let (mut sectors, mut walls, mut things) = (0, 0, 0);
    // Walls scroll on its map, E1M7.
    play("DEMO3", |was, before, world| {
        let (_, scene) = between(world, before, HALF);
        let moved = was.level.sectors.iter().zip(&world.level.sectors);
        for ((old, new), height) in moved.zip(&scene.heights) {
            sectors += (old.ceilingheight != new.ceilingheight) as i32;
            assert_eq!(height.0, middle(old.floorheight, new.floorheight));
            assert_eq!(height.1, middle(old.ceilingheight, new.ceilingheight));
        }
        let moved = was.level.sides.iter().zip(&world.level.sides);
        for ((old, new), offset) in moved.zip(&scene.offsets) {
            walls += (old.textureoffset != new.textureoffset) as i32;
            assert_eq!(*offset, middle(old.textureoffset, new.textureoffset));
        }
        // The things are not in the order of their ids, so by place.
        for (id, new) in world.thinkers.mobjs() {
            let Some(old) = was.thinkers.mobjs().find(|(was, _)| *was == id) else {
                continue;
            };
            if old.1.x == new.x || new.snext.is_some() || new.sprev.is_some() {
                continue;
            }
            things += 1;
            let sector = world.level.subsectors[new.subsector].sector;
            assert_eq!(scene.things[sector][0].x, middle(old.1.x, new.x));
            assert_eq!(scene.things[sector][0].y, middle(old.1.y, new.y));
            assert_eq!(scene.things[sector][0].z, middle(old.1.z, new.z));
        }
    });
    // All of them have been seen on the way.
    assert!(sectors > 100, "{sectors}");
    assert!(walls > 100, "{walls}");
    assert!(things > 1000, "{things}");
}

#[test]
fn a_turn_of_the_players_own_is_seen_at_once() {
    let mut turned = 0;
    play("DEMO1", |was, before, world| {
        let (old, new) = (was.view(0).angle, world.view(0).angle);
        turned += (old != new) as i32;
        // All of the turn is his own, and then half of it.
        let all = world.view_between(before, 0, Fixed::ZERO, new - old);
        assert_eq!(all.angle, new);
        let half = Angle(((new - old).0 as i32 / 2) as u32);
        let view = world.view_between(before, 0, Fixed::ZERO, half);
        assert_eq!(view.angle, old + half);
        assert_eq!((view.x, view.y), (was.view(0).x, was.view(0).y));
    });
    assert!(turned > 100, "{turned}");
}

/// The player walks into the teleporter of E1M5, as in
/// `tests/scenario_teleport.rs`.
const TELEPORT: Scenario = Scenario {
    name: "teleport",
    skill: 3,
    map: 5,
    changes: &[
        Change::Thing(0, [-800, 1620, 270, 1]),
        Change::Thing(1, [160, -32, 90, 3001]),
    ],
    script: &[
        run(5, 0, 0, 0, 0),
        run(40, 25, 0, 0, 0),
        run(100, 0, 0, 0, 0),
        run(100, 25, 0, 0, 0),
    ],
    start: include_str!("demos/teleport.txt"),
    hash: 0x0ebf9055,
};

#[test]
fn there_is_no_way_between_the_two_ends_of_a_teleporter() {
    let landing = (Fixed::from_int(160), Fixed::from_int(-32));
    let mut before = Before::default();
    let mut teleports = 0;
    let mut after = 0;
    TELEPORT.check(|world| {
        let (view, scene) = between(world, &before, HALF);
        let now = world.view(0);
        if !world.teleported.is_empty() {
            teleports += 1;
            assert_eq!((now.x, now.y), landing);
            assert_eq!(view, now);
            // And the fog at both ends, which is new, does not move.
            let fogs = |scene: &Scene| {
                let things = scene.things.iter().flatten();
                let fog = STATES[S_TFOG].sprite;
                let fogs: Vec<_> = things.filter(|t| t.sprite == fog).copied().collect();
                fogs
            };
            assert_eq!(fogs(&scene), fogs(&world.scene(0)));
            assert_eq!(fogs(&scene).len(), 2);
        } else if teleports > 0 && now.x != landing.0 {
            // He goes on walking, and is drawn on his way again.
            after += (view.x != now.x) as i32;
        }
        before.note(world);
    });
    assert_eq!(teleports, 1);
    assert!(after > 10, "{after}");
}

#[test]
fn without_a_tic_before_there_is_no_way() {
    let nothing = Before::default();
    play("DEMO3", |_, _, world| {
        let (view, scene) = between(world, &nothing, Fixed::ZERO);
        assert_eq!(view, world.view(0));
        assert_eq!(scene, world.scene(0));
    });
}
