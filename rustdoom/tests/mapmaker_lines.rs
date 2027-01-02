//! The areas of a map made into lines with sides.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::level::{ML_BLOCKING, ML_DONTPEGBOTTOM, ML_DONTPEGTOP, ML_TWOSIDED};
use rustdoom::mapmaker::lines::{lines, Line};
use rustdoom::mapmaker::text::Source;
use rustdoom::mapmaker::{MapError, Point};
use rustdoom::rdata::RenderData;

/// A hall with a step at its right, twice as long as the hall.
const TWO: &str = "\
map E1M1
sector hall
floor 0 FLOOR4_8
ceiling 128 CEIL3_5
wall STARTAN3
area 0,0 0,128 128,128 128,0
sector stage
floor 16 FLOOR4_8
ceiling 96 CEIL3_5
wall BROWN1
step STEP4
area 128,-64 128,192 256,192 256,-64
";

fn made(text: &str) -> Result<Vec<Line>, MapError> {
    let data = RenderData::new(&shareware_wad()).unwrap();
    lines(&Source::parse(text).unwrap(), &data)
}

fn refusal(text: &str) -> String {
    made(text).expect_err("the map is made").to_string()
}

/// The line between two corners, whichever way it goes.
fn find(lines: &[Line], a: (i32, i32), b: (i32, i32)) -> &Line {
    let ends = [a, b].map(|(x, y)| Point { x, y });
    lines
        .iter()
        .find(|l| [l.from, l.to] == ends || [l.to, l.from] == ends)
        .unwrap_or_else(|| panic!("no line {a:?} {b:?}"))
}

#[test]
fn a_wall_without_anything_behind_has_one_side() {
    let lines = made(TWO).unwrap();
    let wall = find(&lines, (0, 0), (0, 128));
    assert_eq!(wall.flags, ML_BLOCKING);
    assert_eq!(wall.front.middle.as_deref(), Some("STARTAN3"));
    assert_eq!((&wall.front.top, &wall.front.bottom), (&None, &None));
    assert_eq!(wall.back, None);
    // The hall is on its right.
    assert_eq!((wall.from.y, wall.to.y), (0, 128));
}

#[test]
fn an_area_may_be_written_either_way_round() {
    let other = TWO.replace("0,0 0,128 128,128 128,0", "128,0 128,128 0,128 0,0");
    let ends = |lines: Vec<Line>| {
        let mut ends: Vec<_> = lines.iter().map(|l| (l.from, l.to)).collect();
        ends.sort();
        ends
    };
    assert_eq!(ends(made(&other).unwrap()), ends(made(TWO).unwrap()));
}

#[test]
fn an_edge_is_cut_at_the_corners_of_others() {
    let lines = made(TWO).unwrap();
    assert_eq!(lines.len(), 9);
    for (a, b) in [((128, -64), (128, 0)), ((128, 128), (128, 192))] {
        assert_eq!(find(&lines, a, b).back, None);
    }
    // The texture goes on where the edge was cut.
    assert_eq!(find(&lines, (128, 128), (128, 192)).front.offset.x, 192);
}

#[test]
fn between_two_sectors_the_walls_are_where_one_sees_them() {
    let lines = made(TWO).unwrap();
    let border = find(&lines, (128, 0), (128, 128));
    let back = border.back.as_ref().unwrap();
    let (hall, stage) = match border.front.sector {
        0 => (&border.front, back),
        _ => (back, &border.front),
    };
    assert_eq!(hall.bottom.as_deref(), Some("STARTAN3"));
    assert_eq!(hall.top.as_deref(), Some("STARTAN3"));
    assert_eq!(hall.middle, None);
    assert_eq!(
        (&stage.top, &stage.bottom, &stage.middle),
        (&None, &None, &None)
    );
    assert_eq!(border.flags, ML_TWOSIDED | ML_DONTPEGTOP | ML_DONTPEGBOTTOM);
}

#[test]
fn a_low_texture_starts_at_the_top_of_its_step() {
    let text = TWO.replace("wall STARTAN3", "wall STARTAN3\nstep STEP4");
    let border = find(&made(&text).unwrap(), (128, 0), (128, 128)).clone();
    assert_eq!(border.flags, ML_TWOSIDED | ML_DONTPEGTOP);
}

#[test]
fn a_texture_that_does_not_cover_its_wall_is_refused() {
    let text = TWO.replace("wall STARTAN3", "wall STARTAN3\ntop STEP4");
    assert_eq!(
        refusal(&text),
        "line 2: STEP4 is 16 high, too low for 32 from 0 on"
    );
}

#[test]
fn what_moves_has_walls_on_both_sides_that_go_with_it() {
    let text = format!("{TWO}tag lift\n").replace("step STEP4\n", "");
    let border = find(&made(&text).unwrap(), (128, 0), (128, 128)).clone();
    for side in [&border.front, border.back.as_ref().unwrap()] {
        assert!(side.top.is_some() && side.bottom.is_some());
    }
    assert_eq!(border.flags, ML_TWOSIDED);
}

#[test]
fn the_sky_goes_over_the_wall_between_two_yards() {
    let text = TWO.replace("CEIL3_5", "F_SKY1");
    let border = find(&made(&text).unwrap(), (128, 0), (128, 128)).clone();
    assert!(border.front.top.is_none() && border.back.unwrap().top.is_none());
}

#[test]
fn what_is_said_of_a_line_holds_on_its_right() {
    let text = format!(
        "{TWO}tag away\nline 128,128 128,0 texture BROWN96 offset 4,8 special 97 away block\n"
    );
    let border = find(&made(&text).unwrap(), (128, 0), (128, 128)).clone();
    // Seen from there the hall is on the right.
    assert_eq!((border.from.y, border.front.sector), (128, 0));
    assert_eq!((border.special, border.tag), (97, 1));
    assert_eq!(border.front.bottom.as_deref(), Some("BROWN96"));
    assert_eq!(border.front.offset, Point { x: 4, y: 8 });
    assert_ne!(border.back.unwrap().bottom.as_deref(), Some("BROWN96"));
    assert_ne!(border.flags & ML_BLOCKING, 0);
}

#[test]
fn a_hole_is_a_pillar_or_has_a_sector_in_it() {
    let hole = TWO.replace(
        "128,0\nsector",
        "128,0\nhole 32,32 64,32 64,64 32,64\nsector",
    );
    let lines = made(&hole).unwrap();
    assert_eq!(find(&lines, (32, 32), (32, 64)).back, None);
    let filled = format!("{hole}sector table like hall\narea 32,32 64,32 64,64 32,64\n");
    let lines = made(&filled).unwrap();
    assert!(find(&lines, (32, 32), (32, 64)).back.is_some());
}

#[test]
fn between_two_areas_of_one_sector_there_is_no_line() {
    let text = TWO.replace(
        "128,0\nsector",
        "128,0\narea 0,0 128,0 128,-32 0,-32\nsector",
    );
    let lines = made(&text).unwrap();
    assert!(lines.iter().all(|l| (l.from.y, l.to.y) != (0, 0)));
}

#[test]
fn areas_that_do_not_fit_together_are_refused() {
    let with = |area: &str| refusal(&format!("{TWO}sector more like hall\narea {area}\n"));
    assert_eq!(
        with("64,64 64,300 200,300"),
        "line 14: 64,64 64,300 crosses 0,128 128,128 of line 6"
    );
    assert_eq!(
        with("32,32 32,64 64,64"),
        "line 14: hall and more lie on each other at 32,32 32,64"
    );
    assert_eq!(
        with("0,0 0,128 128,128 128,0"),
        "line 14: hall and more lie on each other at 0,0 0,128"
    );
    assert_eq!(
        with("-9,0 -9,9 -99,0 -99,99"),
        "line 14: -99,99 -9,0 crosses -9,9 -99,0 of line 14"
    );
}

#[test]
fn an_area_that_is_none_is_refused() {
    let with = |area: &str| refusal(&TWO.replace("0,0 0,128 128,128 128,0", area));
    assert_eq!(
        with("0,0 0,64 0,128"),
        "line 6: there is nothing in this area"
    );
    assert_eq!(with("0,0 0,0 0,128 9,9"), "line 6: 0,0 is there twice");
    let outside = TWO.replace("128,0\nsector", "128,0\nhole -64,0 -32,0 -32,32\nsector");
    assert_eq!(
        refusal(&outside),
        "line 7: the area at -64,0 -32,0 does not add up"
    );
}

#[test]
fn what_is_said_of_no_wall_or_names_nothing_is_refused() {
    assert_eq!(
        refusal(&format!("{TWO}line 0,128 0,0 block\n")),
        "line 13: no sector has a wall from 0,128 to 0,0 on its right"
    );
    assert_eq!(
        refusal(&format!("{TWO}line 0,0 0,128 special 97 away\n")),
        "line 13: no sector has the tag away"
    );
    assert_eq!(
        refusal(&format!("{TWO}line 0,0 0,128 texture PLASMA\n")),
        "line 13: there is no texture PLASMA"
    );
    assert_eq!(
        refusal(&TWO.replace("STARTAN3", "NOSUCH")),
        "line 2: there is no texture NOSUCH"
    );
}

#[test]
fn edges_that_lie_on_each_other_many_times_come_to_an_end() {
    // Each triangle stands on the same line, a little further along.
    let mut text = TWO.to_string();
    for i in 0..1000 {
        text += &format!("area {},-500 {},-500 {},-900\n", -4000 + i, 4000 + i, i);
    }
    assert!(refusal(&text).ends_with("too many corners lie on edges"));
}
