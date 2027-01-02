//! The tree that divides a map. Whether it is right is looked at from the
//! map: its pieces are convex, lie on the lines and cover them, and lead
//! from any place to the sector that the text has there.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::random_map::random_map;
use common::shareware_wad;
use rustdoom::mapmaker::lines::{lines, sector_at, Line};
use rustdoom::mapmaker::nodes::{build, Child, Node, Tree};
use rustdoom::mapmaker::text::Source;
use rustdoom::mapmaker::Point;
use rustdoom::rdata::RenderData;

fn made(text: &str) -> (Source, Vec<Line>, Tree) {
    let data = RenderData::new(&shareware_wad()).unwrap();
    let source = Source::parse(text).unwrap();
    let lines = lines(&source, &data).unwrap();
    let tree = build(&lines).unwrap();
    (source, lines, tree)
}

/// How far a point is on the left of the line through two others.
fn left_of(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = ((b.x - a.x) as f64, (b.y - a.y) as f64);
    (dx * (p.y - a.y) as f64 - dy * (p.x - a.x) as f64) / dx.hypot(dy)
}

fn length(a: Point, b: Point) -> f64 {
    ((b.x - a.x) as f64).hypot((b.y - a.y) as f64)
}

fn sector(lines: &[Line], tree: &Tree, seg: usize) -> usize {
    let seg = &tree.segs[seg];
    match &lines[seg.line].back {
        Some(back) if seg.back => back.sector,
        _ => lines[seg.line].front.sector,
    }
}

/// Every seg lies on its line and runs its way, and those of a side are
/// as long together as the line.
fn check_segs(lines: &[Line], tree: &Tree) {
    let mut lengths = vec![[0.0; 2]; lines.len()];
    for seg in &tree.segs {
        let (from, to) = (tree.corners[seg.from], tree.corners[seg.to]);
        let line = &lines[seg.line];
        let (start, end) = match seg.back {
            false => (line.from, line.to),
            true => (line.to, line.from),
        };
        for p in [from, to] {
            assert!(left_of(p, start, end).abs() < 1.0, "{p} {start} {end}");
        }
        let (a, b) = (length(start, from), length(start, to));
        assert!(a < b && b < length(start, end) + 1.0);
        lengths[seg.line][seg.back as usize] += b - a;
    }
    for (line, lengths) in lines.iter().zip(lengths) {
        let wanted =
            [1.0, line.back.is_some() as i32 as f64].map(|n| n * length(line.from, line.to));
        for (length, wanted) in lengths.iter().zip(wanted) {
            assert!((length - wanted).abs() < 1.5, "{length} {wanted}");
        }
    }
}

/// Every seg is in one subsector, and no corner of a subsector is on the
/// left of any of its segs.
fn check_subsectors(lines: &[Line], tree: &Tree) {
    let mut next = 0;
    for &(first, count) in &tree.subsectors {
        assert_eq!(first, next);
        assert!(count > 0);
        next += count;
        for i in first..next {
            assert_eq!(sector(lines, tree, i), sector(lines, tree, first));
            let wall = &lines[tree.segs[i].line];
            let (a, b) = match tree.segs[i].back {
                false => (wall.from, wall.to),
                true => (wall.to, wall.from),
            };
            for other in &tree.segs[first..next] {
                for corner in [other.from, other.to] {
                    let p = tree.corners[corner];
                    assert!(left_of(p, a, b) <= 1.0, "{p} is left of {a} {b}");
                }
            }
        }
    }
    assert_eq!(next, tree.segs.len());
}

/// The corners below a node are in the rectangle that it has for them.
fn check_bounds(tree: &Tree, node: &Node) -> Vec<Point> {
    let mut all = Vec::new();
    for (child, bounds) in node.children.iter().zip(node.bounds) {
        let corners = match *child {
            Child::Node(node) => check_bounds(tree, &tree.nodes[node]),
            Child::Subsector(i) => {
                let (first, count) = tree.subsectors[i];
                let segs = tree.segs[first..first + count].iter();
                segs.flat_map(|seg| [tree.corners[seg.from], tree.corners[seg.to]])
                    .collect()
            }
        };
        for p in &corners {
            assert!(p.x >= bounds.left && p.x <= bounds.right);
            assert!(p.y >= bounds.bottom && p.y <= bounds.top);
        }
        all.extend(corners);
    }
    all
}

/// The sector that the tree leads to, as `R_PointInSubsector` walks it.
fn walked(lines: &[Line], tree: &Tree, p: Point) -> usize {
    let mut child = match tree.nodes.len() {
        0 => Child::Subsector(0),
        count => Child::Node(count - 1),
    };
    loop {
        match child {
            Child::Subsector(i) => return sector(lines, tree, tree.subsectors[i].0),
            Child::Node(i) => {
                let node = &tree.nodes[i];
                let left = left_of(p, node.from, node.to) > 0.0;
                child = node.children[left as usize];
            }
        }
    }
}

/// From places all over the map, but for those too near to a line to
/// tell. Returns how many were looked at.
fn check_places(source: &Source, lines: &[Line], tree: &Tree) -> usize {
    let rows = (-50..1050).step_by(23);
    let places = rows.flat_map(|y| (-50..1050).step_by(23).map(move |x| Point { x, y }));
    let mut looked = 0;
    for p in places {
        let near = |line: &Line| left_of(p, line.from, line.to).abs() < 2.0;
        let Some(sector) = sector_at(source, p).unwrap() else {
            continue;
        };
        if !lines.iter().any(near) {
            assert_eq!(walked(lines, tree, p), sector, "{p}");
            looked += 1;
        }
    }
    looked
}

fn check(text: &str) -> usize {
    let (source, lines, tree) = made(text);
    check_segs(&lines, &tree);
    check_subsectors(&lines, &tree);
    if let Some(root) = tree.nodes.last() {
        assert_eq!(check_bounds(&tree, root).len(), 2 * tree.segs.len());
    }
    check_places(&source, &lines, &tree)
}

const SQUARE: &str = "\
map E1M1
sector hall
floor 0 FLOOR4_8
ceiling 128 CEIL3_5
wall STARTAN3
area 0,0 0,512 512,512 512,0
";

#[test]
fn a_square_room_is_one_subsector_without_nodes() {
    let (_, _, tree) = made(SQUARE);
    assert_eq!(tree.subsectors, [(0, 4)]);
    assert!(tree.nodes.is_empty());
    assert!(check(SQUARE) > 300);
}

#[test]
fn a_room_around_a_pillar_is_divided_without_a_corner_out_of_place() {
    let text = format!("{SQUARE}hole 128,256 256,384 384,256 256,128\n");
    let (_, _, tree) = made(&text);
    // Its sides meet the walls of the room in whole numbers.
    let odd = |p: &Point| p.x % 128 != 0 || p.y % 128 != 0;
    assert!(!tree.corners.iter().any(odd));
    assert!(tree.subsectors.len() >= 4);
    assert!(check(&text) > 300);
}

#[test]
fn a_sector_inside_of_another_is_found() {
    let text = format!(
        "{SQUARE}hole 128,256 256,384 384,256 256,128\n\
         sector pit like hall\nfloor -32 FLOOR4_8\narea 128,256 256,384 384,256 256,128\n"
    );
    assert!(check(&text) > 300);
}

#[test]
fn maps_made_by_chance_are_divided_right() {
    let mut looked = 0;
    for seed in 0..60 {
        looked += check(&random_map(seed));
    }
    assert!(looked > 20_000, "{looked}");
}

#[test]
fn the_same_map_gives_the_same_tree() {
    let text = random_map(7);
    assert_eq!(made(&text).2, made(&text).2);
}

#[test]
fn a_map_without_lines_is_refused() {
    assert_eq!(build(&[]).unwrap_err().to_string(), "the map has no lines");
}

#[test]
fn a_map_too_deep_to_divide_is_refused() {
    // Each side of a round pillar has all the others on its left.
    let corners: Vec<String> = (0..300)
        .map(|i| (i as f64 * std::f64::consts::TAU / 300.0).sin_cos())
        .map(|(x, y)| format!("{:.0},{:.0}", x * 4000.0, y * 4000.0))
        .collect();
    let text = SQUARE.replace(
        "0,0 0,512 512,512 512,0",
        "-5000,-5000 -5000,5000 5000,5000 5000,-5000",
    );
    let text = format!("{text}hole {}\n", corners.join(" "));
    let data = RenderData::new(&shareware_wad()).unwrap();
    let lines = lines(&Source::parse(&text).unwrap(), &data).unwrap();
    let err = build(&lines).unwrap_err();
    assert_eq!(
        err.to_string(),
        "the map has too many lines one behind another"
    );
}
