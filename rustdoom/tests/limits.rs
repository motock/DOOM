//! Scenes with more in them than the C game has room for: 32 pieces of
//! solid wall side by side, 256 walls, 128 floors and ceilings, 128
//! things, and 20,480 columns of clipping. All of them are drawn.

mod common;

use common::spoil::{start, with_e1m1, MapLumps};
use rustdoom::play::World;
use rustdoom::rdata::RenderData;
use rustdoom::render::{Renderer, ThingView, SCREENHEIGHT, SCREENWIDTH};
use rustdoom::wad::{lump_name, Wad};

/// A colour that the shareware pictures in these tests do not have.
const NOTHING: u8 = 251;

/// A map in the making, which takes the place of E1M1. Line, seg and
/// side always have the same number.
#[derive(Default)]
struct Plan {
    vertexes: Vec<i16>,
    lines: Vec<[i16; 7]>,
    /// The sector of each side, and the picture in the middle of it.
    sides: Vec<(i16, &'static str)>,
    segs: Vec<[i16; 6]>,
    sectors: Vec<(i16, i16)>,
    /// The number of segs of each subsector. Each has its own sector.
    subsectors: Vec<i16>,
}

const SOUTH: i16 = i16::MIN; // the angle of a seg that runs west
const EAST: i16 = 0x4000;
const WEST: i16 = -0x4000;

impl Plan {
    /// A wall from one point to another with the sector on its right,
    /// and perhaps another behind it.
    fn wall(&mut self, from: [i16; 2], to: [i16; 2], angle: i16, sector: i16, back: Option<i16>) {
        let vertex = self.vertexes.len() as i16 / 2;
        self.vertexes.extend(from.into_iter().chain(to));
        let line = self.lines.len() as i16;
        let side = self.sides.len() as i16;
        let (flags, back) = match back {
            None => {
                self.sides.push((sector, "STARTAN3"));
                (1, -1)
            }
            // One can look through to what is behind.
            Some(back) => {
                self.sides.extend([(sector, "-"), (back, "-")]);
                (4, side + 1)
            }
        };
        self.lines
            .push([vertex, vertex + 1, flags, 0, 0, side, back]);
        self.segs.push([vertex, vertex + 1, angle, line, 0, 0]);
    }

    /// Writes the map. Its nodes cut off one subsector after the other,
    /// from the south, where each of these lines runs.
    fn write(&self, map: &mut MapLumps, cuts: &[i16]) {
        let bytes = |words: &[i16]| -> Vec<u8> {
            words.iter().flat_map(|word| word.to_le_bytes()).collect()
        };
        *map.lump("VERTEXES") = bytes(&self.vertexes);
        *map.lump("LINEDEFS") = bytes(&self.lines.concat());
        *map.lump("SEGS") = bytes(&self.segs.concat());

        let mut sides = Vec::new();
        for &(sector, middle) in &self.sides {
            sides.extend(bytes(&[0, 0]));
            for texture in ["STARTAN3", "STARTAN3", middle] {
                sides.extend(lump_name(texture));
            }
            sides.extend(bytes(&[sector]));
        }
        *map.lump("SIDEDEFS") = sides;

        let mut sectors = Vec::new();
        for &(floor, ceiling) in &self.sectors {
            sectors.extend(bytes(&[floor, ceiling]));
            sectors.extend(lump_name("FLOOR4_8"));
            sectors.extend(lump_name("CEIL3_5"));
            sectors.extend(bytes(&[255, 0, 0]));
        }
        *map.lump("SECTORS") = sectors;

        let mut first = 0;
        let mut subsectors = Vec::new();
        for &count in &self.subsectors {
            subsectors.extend(bytes(&[count, first]));
            first += count;
        }
        *map.lump("SSECTORS") = subsectors;

        // The last node is the root, and cuts off subsector 0.
        let subsector = |number: usize| i16::MIN | number as i16;
        let huge = [i16::MAX, i16::MIN, i16::MIN, i16::MAX];
        let mut nodes = Vec::new();
        for (i, &y) in cuts.iter().enumerate().rev() {
            let beyond = if i + 1 == cuts.len() {
                subsector(i + 1)
            } else {
                (cuts.len() - 2 - i) as i16
            };
            // A line to the west has what is north of it on its right.
            nodes.extend(bytes(&[0, y, -64, 0]));
            nodes.extend(bytes(&huge));
            nodes.extend(bytes(&huge));
            nodes.extend(bytes(&[beyond, subsector(i)]));
        }
        *map.lump("NODES") = nodes;

        // The player looks north.
        *map.lump("THINGS") = bytes(&[0, 0, 90, 1, 7]);
        map.lump("REJECT").clear();
        *map.lump("BLOCKMAP") = bytes(&[-64, -64, 1, 1, 5, 0, -1]);
    }
}

/// Draws the first view of a map on a screen that had nothing on it.
fn draw(wad: &Wad, world: &mut World, more: &[ThingView]) -> Vec<u8> {
    let mut data = RenderData::new(wad).unwrap();
    let mut renderer = Renderer::new(wad, &data).unwrap();
    renderer.set_view_size(11, 0);
    let mut screen = vec![NOTHING; SCREENWIDTH * SCREENHEIGHT];
    let mut view = world.view(0);
    view.z = world.level.sectors[0].floorheight + rustdoom::fixed::Fixed::from_int(41);
    let mut scene = world.scene(0);
    scene.weapon.clear();
    scene.things[0].extend(more);
    renderer.render_player_view(&mut world.level, wad, &mut data, &view, &scene, &mut screen);
    screen
}

fn holes(screen: &[u8]) -> usize {
    screen.iter().filter(|&&pixel| pixel == NOTHING).count()
}

/// A room whose north end is one wall after the other as wide as the
/// view, each a sector with a floor one unit lower than the last and a
/// ceiling one unit higher.
fn steps(map: &mut MapLumps, count: i16) {
    let mut plan = Plan::default();
    let (side, deep) = (8000, 8);
    let mut cuts = Vec::new();
    for i in 0..count {
        let south = if i == 0 { -32 } else { 32 + deep * i };
        let north = 32 + deep * (i + 1);
        plan.sectors.push((-i, 128 + i));
        let back = (i + 1 < count).then_some(i + 1);
        plan.wall([-side, south], [-side, north], EAST, i, None);
        plan.wall([-side, north], [side, north], 0, i, back);
        plan.wall([side, north], [side, south], WEST, i, None);
        plan.subsectors.push(3);
        if back.is_some() {
            cuts.push(north);
        }
    }
    plan.write(map, &cuts);
}

#[test]
fn a_long_stair_is_drawn_to_its_end() {
    // 300 walls, 300 floors and 300 ceilings, and two lists of 320
    // columns for each wall.
    let wad = with_e1m1(|map| steps(map, 300));
    let mut world = start(&wad).unwrap();
    let screen = draw(&wad, &mut world, &[]);
    assert_eq!(holes(&screen), 0);
}

/// A room with posts in a row in front of its north wall.
fn posts(map: &mut MapLumps, count: i16) {
    let mut plan = Plan::default();
    plan.sectors.push((0, 128));
    for i in 0..count {
        let x = 16 * (i - count / 2);
        plan.wall([x, 400], [x + 8, 400], 0, 0, None);
    }
    plan.wall([-1000, -32], [-1000, 500], EAST, 0, None);
    plan.wall([-1000, 500], [1000, 500], 0, 0, None);
    plan.wall([1000, 500], [1000, -32], WEST, 0, None);
    plan.wall([1000, -32], [-1000, -32], SOUTH, 0, None);
    plan.subsectors.push(count + 4);
    plan.write(map, &[]);
}

#[test]
fn fifty_posts_in_a_row_are_drawn_with_what_is_between_them() {
    let wad = with_e1m1(|map| posts(map, 50));
    let mut world = start(&wad).unwrap();
    let screen = draw(&wad, &mut world, &[]);
    assert_eq!(holes(&screen), 0);
}

#[test]
fn the_thing_after_200_others_is_drawn() {
    let wad = with_e1m1(|map| posts(map, 0));
    let mut world = start(&wad).unwrap();
    let barrel = |x: i32, y: i32| {
        let info = &rustdoom::info::MOBJINFO[rustdoom::info::MT_BARREL];
        let state = &rustdoom::info::STATES[info.spawnstate];
        ThingView {
            x: rustdoom::fixed::Fixed::from_int(x),
            y: rustdoom::fixed::Fixed::from_int(y),
            z: rustdoom::fixed::Fixed::ZERO,
            angle: rustdoom::angle::Angle(0),
            sprite: state.sprite,
            frame: state.frame,
            flags: 0,
        }
    };

    // All but the last stand in one another.
    let few = [barrel(-60, 300), barrel(60, 200)];
    let mut many = vec![few[0]; 200];
    many.push(few[1]);

    let empty = draw(&wad, &mut world, &[]);
    let with_few = draw(&wad, &mut world, &few);
    assert_ne!(with_few, empty);
    assert_eq!(draw(&wad, &mut world, &many), with_few);
    assert_ne!(draw(&wad, &mut world, &many[..200]), with_few);
}
