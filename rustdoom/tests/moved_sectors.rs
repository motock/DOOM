//! Floors, ceilings and walls drawn in another place than the level has
//! them, as on their way between two tics: the picture has to be that
//! of a level that has them there.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::fixed::Fixed;
use rustdoom::level::Level;
use rustdoom::play::{GameMode, GameSettings, Skill, World};
use rustdoom::rdata::{Pictures, RenderData};
use rustdoom::render::{Renderer, Scene, SCREENHEIGHT, SCREENWIDTH};
use rustdoom::wad::Wad;

/// The start of a map, and what draws it.
struct Start {
    wad: Wad,
    data: RenderData,
    world: World,
}

impl Start {
    fn new() -> Start {
        let wad = shareware_wad();
        let data = RenderData::new(&wad).unwrap();
        let settings = GameSettings::single_player(GameMode::Shareware, Skill::Medium, 1, 1);
        let pictures = Pictures {
            wad: &wad,
            data: &data,
        };
        let mut world = World::new(&wad, &pictures, settings).unwrap();
        // The eyes are set with the first tic.
        world.ticker();
        Start { wad, data, world }
    }

    /// The view of the player, with this level and these other places.
    fn picture(&mut self, level: &Level, scene: &Scene) -> Vec<u8> {
        let view = self.world.view(0);
        let mut renderer = Renderer::new(&self.wad, &self.data).unwrap();
        let mut screen = vec![0; SCREENWIDTH * SCREENHEIGHT];
        let (wad, data) = (&self.wad, &mut self.data);
        renderer.render_player_view(&mut level.clone(), wad, data, &view, scene, &mut screen);
        screen
    }
}

/// Every floor four units lower and every ceiling eight higher.
fn move_sectors(level: &mut Level) {
    for sector in &mut level.sectors {
        sector.floorheight -= Fixed::from_int(4);
        sector.ceilingheight += Fixed::from_int(8);
    }
}

fn heights(level: &Level) -> Vec<(Fixed, Fixed)> {
    let sectors = level.sectors.iter();
    sectors.map(|s| (s.floorheight, s.ceilingheight)).collect()
}

fn offsets(level: &Level) -> Vec<Fixed> {
    level.sides.iter().map(|side| side.textureoffset).collect()
}

#[test]
fn sectors_are_drawn_at_the_heights_that_are_given() {
    let mut start = Start::new();
    let level = start.world.level.clone();
    let mut moved = level.clone();
    move_sectors(&mut moved);

    let scene = start.world.scene(0);
    let between = Scene {
        heights: heights(&moved),
        ..scene.clone()
    };
    let drawn = start.picture(&level, &between);
    assert_eq!(drawn, start.picture(&moved, &scene));
    assert_ne!(drawn, start.picture(&level, &scene));
}

#[test]
fn walls_are_drawn_with_the_offsets_that_are_given() {
    let mut start = Start::new();
    let level = start.world.level.clone();
    let mut moved = level.clone();
    for side in &mut moved.sides {
        side.textureoffset += Fixed::from_int(5);
    }

    let scene = start.world.scene(0);
    let between = Scene {
        offsets: offsets(&moved),
        ..scene.clone()
    };
    let drawn = start.picture(&level, &between);
    assert_eq!(drawn, start.picture(&moved, &scene));
    assert_ne!(drawn, start.picture(&level, &scene));
}

#[test]
fn the_places_of_the_level_change_nothing() {
    let mut start = Start::new();
    let level = start.world.level.clone();
    let scene = start.world.scene(0);
    let same = Scene {
        heights: heights(&level),
        offsets: offsets(&level),
        ..scene.clone()
    };
    assert_eq!(start.picture(&level, &same), start.picture(&level, &scene));
}
