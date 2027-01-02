//! A map written as the lumps that the game reads, and read by the game.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::angle::{Angle, ANG180, ANG270, ANG90};
use rustdoom::fixed::Fixed;
use rustdoom::level::{Level, MapThing, ML_TWOSIDED};
use rustdoom::mapmaker::lines::{lines, tags};
use rustdoom::mapmaker::lumps::{file, lumps};
use rustdoom::mapmaker::nodes::build;
use rustdoom::mapmaker::text::Source;
use rustdoom::mapmaker::MapError;
use rustdoom::rdata::{Pictures, RenderData};
use rustdoom::render::point_in_subsector;

/// A hall with a lower part in the middle, a corner cut off.
const PIT: &str = "\
map E1M1
sector hall
floor 0 FLOOR4_8
ceiling 128 CEIL3_5
light 144
wall STARTAN3
area -256,-256 -256,256 200,256 256,200 256,-256
hole -64,-64 -64,64 64,64 64,-64
sector pit
floor -24 NUKAGE1
ceiling 128 CEIL3_5
special 7
tag pit
wall BROWN1
area -64,-64 -64,64 64,64 64,-64
line 64,64 64,-64 offset 3,5 special 88 pit
";

const START: MapThing = MapThing {
    x: -100,
    y: 30,
    angle: 90,
    kind: 1,
    options: 7,
};

fn made(text: &str) -> Result<Vec<u8>, MapError> {
    let data = RenderData::new(&shareware_wad()).unwrap();
    let source = Source::parse(text)?;
    let lines = lines(&source, &data)?;
    let tree = build(&lines)?;
    let lumps = lumps(&[START], &source.sectors, &tags(&source), &lines, &tree)?;
    Ok(file(&source.name, &lumps))
}

fn level(text: &str) -> Level {
    let mut wad = shareware_wad();
    wad.add_wad(made(text).unwrap(), "made").unwrap();
    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };
    Level::load(&wad, "E1M1", &pictures).unwrap()
}

fn sector_at(level: &Level, x: i32, y: i32) -> usize {
    let (x, y) = (Fixed::from_int(x), Fixed::from_int(y));
    level.subsectors[point_in_subsector(level, x, y)].sector
}

#[test]
fn the_sectors_and_things_are_those_of_the_text() {
    let level = level(PIT);
    assert_eq!(level.things, [START]);
    let heights = |i: usize| {
        let s = &level.sectors[i];
        (s.floorheight.to_int(), s.ceilingheight.to_int())
    };
    assert_eq!((heights(0), heights(1)), ((0, 128), (-24, 128)));
    let (hall, pit) = (&level.sectors[0], &level.sectors[1]);
    assert_eq!((hall.lightlevel, hall.special, hall.tag), (144, 0, 0));
    assert_eq!((pit.lightlevel, pit.special, pit.tag), (160, 7, 1));
    assert_eq!((hall.lines.len(), pit.lines.len()), (9, 4));
    // Nothing is ruled out between the two.
    assert_eq!(level.reject, [0]);
}

#[test]
fn the_game_finds_the_sector_of_a_place() {
    let level = level(PIT);
    for (x, y, sector) in [
        (0, 0, 1),
        (63, -63, 1),
        (65, 0, 0),
        (-200, 200, 0),
        (220, 220, 0),
    ] {
        assert_eq!(sector_at(&level, x, y), sector, "{x},{y}");
    }
}

#[test]
fn a_line_has_what_was_said_of_it() {
    let level = level(PIT);
    let line = level.lines.iter().find(|line| line.special != 0).unwrap();
    assert_eq!((line.special, line.tag, line.flags), (88, 1, ML_TWOSIDED));
    // Seen that way the pit is on the right, and so in front.
    assert_eq!((line.frontsector, line.backsector), (Some(1), Some(0)));
    let side = &level.sides[line.sidenum[0] as usize];
    assert_eq!(
        (side.textureoffset.to_int(), side.rowoffset.to_int()),
        (3, 5)
    );
}

#[test]
fn the_segs_know_their_way_and_how_far_along_they_are() {
    let level = level(PIT);
    for seg in &level.segs {
        let line = &level.lines[seg.linedef];
        let back = level.sides[seg.sidedef].sector != line.frontsector.unwrap()
            || line.sidenum[1] as usize == seg.sidedef;
        let start = level.vertexes[if back { line.v2 } else { line.v1 }];
        let (from, to) = (level.vertexes[seg.v1], level.vertexes[seg.v2]);
        let along = (from.x - start.x).to_int().abs() + (from.y - start.y).to_int().abs();
        let way = ((to.x - from.x).0.signum(), (to.y - from.y).0.signum());
        let angle = match way {
            (1, 0) => Angle(0),
            (0, 1) => ANG90,
            (-1, 0) => ANG180,
            (0, -1) => ANG270,
            // The corner that is cut off is not divided.
            _ => Angle(0xe000_0000),
        };
        assert_eq!((seg.angle, seg.offset.to_int()), (angle, along));
    }
}

#[test]
fn every_square_lists_the_lines_that_touch_it() {
    let level = level(PIT);
    let map = &level.blockmap;
    assert_eq!((map.width, map.height), (5, 5));
    assert_eq!((map.orgx.to_int(), map.orgy.to_int()), (-256, -256));
    let list = |x: i32, y: i32| {
        let at = map.offsets()[(y * map.width + x) as usize] as usize;
        let rest = map.lump[at..].iter();
        rest.take_while(|&&line| line != -1).count()
    };
    // The first is always there. This one is inside of the hall, at the
    // corner of the pit.
    assert_eq!(list(1, 1), 1 + 2);
    // The corner that is cut off, with the walls beside it.
    assert_eq!(list(3, 3), 1 + 3);
}

#[test]
fn the_same_text_gives_the_same_bytes() {
    assert_eq!(made(PIT), made(PIT));
}

#[test]
fn a_map_too_large_for_its_blockmap_is_refused() {
    let large = PIT
        .replace("-256,", "-8192,")
        .replace(",-256", ",-8192")
        .replace("200,256 256,200 256,", "8000,8192 8192,8000 8192,")
        .replace(",256 8000", ",8192 8000");
    assert_eq!(
        made(&large).unwrap_err().to_string(),
        "the map is too large for its blockmap"
    );
}
