//! Writes a map as the lumps that the game reads (`doomdata.h`).

use super::lines::{distance, Line, Side};
use super::nodes::{Bounds, Child, Tree};
use super::text::SectorText;
use super::{MapError, Point};
use crate::addons::MAPLUMPS;
use crate::level::{MapThing, MAPBLOCKUNITS, NF_SUBSECTOR};
use crate::wad::lump_name;

fn put(lump: &mut Vec<u8>, numbers: &[i32]) {
    for &number in numbers {
        // Numbers of lines and sides may need all 16 bits, and all else
        // was held to less when the text was read.
        lump.extend((number as u16).to_le_bytes());
    }
}

fn things(things: &[MapThing]) -> Vec<u8> {
    let mut lump = Vec::new();
    for t in things {
        put(
            &mut lump,
            &[t.x, t.y, t.angle, t.kind, t.options].map(i32::from),
        );
    }
    lump
}

/// The lines and their sides.
fn linedefs(lines: &[Line], corner: impl Fn(Point) -> i32) -> (Vec<u8>, Vec<u8>) {
    let (mut linedefs, mut sidedefs) = (Vec::new(), Vec::new());
    let mut count = 0;
    let mut add = |side: &Side| {
        put(&mut sidedefs, &[side.offset.x, side.offset.y]);
        for texture in [&side.top, &side.bottom, &side.middle] {
            sidedefs.extend(lump_name(texture.as_deref().unwrap_or("-")));
        }
        put(&mut sidedefs, &[side.sector as i32]);
        count += 1;
        count - 1
    };
    for line in lines {
        let front = add(&line.front);
        let back = line.back.as_ref().map_or(-1, &mut add);
        put(&mut linedefs, &[corner(line.from), corner(line.to)]);
        put(
            &mut linedefs,
            &[line.flags, line.special, line.tag].map(i32::from),
        );
        put(&mut linedefs, &[front, back]);
    }
    (linedefs, sidedefs)
}

fn sectors(sectors: &[SectorText], tags: &[&str]) -> Vec<u8> {
    let mut lump = Vec::new();
    for sector in sectors {
        put(
            &mut lump,
            &[sector.floor.0, sector.ceiling.0].map(i32::from),
        );
        lump.extend(lump_name(&sector.floor.1));
        lump.extend(lump_name(&sector.ceiling.1));
        let tag = tags
            .iter()
            .position(|tag| sector.tag.as_deref() == Some(tag));
        let tag = tag.map_or(0, |tag| tag as i32 + 1);
        put(
            &mut lump,
            &[sector.light as i32, sector.special as i32, tag],
        );
    }
    lump
}

/// The direction from one corner to another, as 65,536 parts of a turn.
fn angle(from: Point, to: Point) -> i32 {
    let (dx, dy) = ((to.x - from.x) as f64, (to.y - from.y) as f64);
    (dy.atan2(dx) / std::f64::consts::TAU * 65536.0).round() as i32
}

fn segs(tree: &Tree, lines: &[Line]) -> Vec<u8> {
    let mut lump = Vec::new();
    for seg in &tree.segs {
        let line = &lines[seg.line];
        // Which way the line runs, and not the piece, whose corners may be
        // a little beside it.
        let (start, end) = match seg.back {
            false => (line.from, line.to),
            true => (line.to, line.from),
        };
        put(&mut lump, &[seg.from as i32, seg.to as i32]);
        put(&mut lump, &[angle(start, end), seg.line as i32]);
        let along = distance(start, tree.corners[seg.from]);
        put(&mut lump, &[seg.back as i32, along]);
    }
    lump
}

fn nodes(tree: &Tree) -> Vec<u8> {
    let mut lump = Vec::new();
    for node in &tree.nodes {
        let (from, to) = (node.from, node.to);
        put(&mut lump, &[from.x, from.y, to.x - from.x, to.y - from.y]);
        for Bounds {
            top,
            bottom,
            left,
            right,
        } in node.bounds
        {
            put(&mut lump, &[top, bottom, left, right]);
        }
        put(
            &mut lump,
            &node.children.map(|child| match child {
                Child::Node(number) => number as i32,
                Child::Subsector(number) => number as i32 | NF_SUBSECTOR as i32,
            }),
        );
    }
    lump
}

/// Whether a line touches the square with this corner at its bottom left.
fn touches(line: &Line, x: i32, y: i32) -> bool {
    let (a, b) = (line.from, line.to);
    let (right, top) = (x + MAPBLOCKUNITS, y + MAPBLOCKUNITS);
    if a.x.max(b.x) < x || a.x.min(b.x) > right || a.y.max(b.y) < y || a.y.min(b.y) > top {
        return false;
    }
    let sides = [(x, y), (right, y), (x, top), (right, top)]
        .map(|(x, y)| Point { x, y }.side(a, b).signum());
    sides.iter().min() != Some(&1) && sides.iter().max() != Some(&-1)
}

/// The squares of the map, each with the lines that touch it.
fn blockmap(lines: &[Line]) -> Result<Vec<u8>, MapError> {
    let corners = || lines.iter().flat_map(|line| [line.from, line.to]);
    let range = |of: fn(Point) -> i32| {
        let least = corners().map(of).min().unwrap_or(0);
        let most = corners().map(of).max().unwrap_or(0);
        (least, (most - least) / MAPBLOCKUNITS + 1)
    };
    let ((left, columns), (bottom, rows)) = (range(|p| p.x), range(|p| p.y));

    let mut head = vec![left, bottom, columns, rows];
    let mut lists = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            head.push(4 + columns * rows + lists.len() as i32);
            let (x, y) = (left + column * MAPBLOCKUNITS, bottom + row * MAPBLOCKUNITS);
            // All node builders put a 0 first, and some games pass it over
            // without a look.
            lists.push(0);
            for (number, line) in lines.iter().enumerate() {
                if touches(line, x, y) {
                    lists.push(number as i32);
                }
            }
            lists.push(-1);
        }
    }
    if head.len() + lists.len() > i16::MAX as usize {
        return Err(MapError::new(0, "the map is too large for its blockmap"));
    }
    let mut lump = Vec::new();
    put(&mut lump, &head);
    put(&mut lump, &lists);
    Ok(lump)
}

/// A file with one map.
pub fn file(name: &str, lumps: &[Vec<u8>; 10]) -> Vec<u8> {
    let mut file = b"PWAD".to_vec();
    let total: usize = lumps.iter().map(Vec::len).sum();
    file.extend((1 + lumps.len() as u32).to_le_bytes());
    file.extend((12 + total as u32).to_le_bytes());
    file.extend(lumps.iter().flatten());
    let marker: &[u8] = &[];
    let named = MAPLUMPS.iter().zip(lumps.iter().map(Vec::as_slice));
    let mut position = 12u32;
    for (name, lump) in [(&name, marker)].into_iter().chain(named) {
        file.extend(position.to_le_bytes());
        file.extend((lump.len() as u32).to_le_bytes());
        file.extend(lump_name(name));
        position += lump.len() as u32;
    }
    file
}

/// The lumps of a map after its marker.
pub fn lumps(
    map_things: &[MapThing],
    map_sectors: &[SectorText],
    tags: &[&str],
    lines: &[Line],
    tree: &Tree,
) -> Result<[Vec<u8>; 10], MapError> {
    let corner = |p: Point| {
        let at = tree.corners.iter().position(|&corner| corner == p);
        at.expect("the tree has the corners of all lines") as i32
    };
    let (linedefs, sidedefs) = linedefs(lines, corner);
    let mut vertexes = Vec::new();
    for p in &tree.corners {
        put(&mut vertexes, &[p.x, p.y]);
    }
    let mut ssectors = Vec::new();
    for &(first, count) in &tree.subsectors {
        put(&mut ssectors, &[count as i32, first as i32]);
    }
    // Nothing is ruled out: whether one thing sees another is always
    // worked out.
    let pairs = map_sectors.len() * map_sectors.len();
    let reject = vec![0; pairs.div_ceil(8)];
    Ok([
        things(map_things),
        linedefs,
        sidedefs,
        vertexes,
        segs(tree, lines),
        ssectors,
        nodes(tree),
        sectors(map_sectors, tags),
        reject,
        blockmap(lines)?,
    ])
}
