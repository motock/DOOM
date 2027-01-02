//! Makes the areas of the sectors into lines with sides.
//!
//! Where the edges of two areas lie on each other there is a line with
//! two sides, and where an edge is alone a wall. The corners of one area
//! may lie in the middle of another's edge, which is cut there.

use std::collections::BTreeMap;

use super::text::{LineText, SectorText, Source, MOSTPOINTS};
use super::{MapError, Point};
use crate::level::{ML_BLOCKING, ML_DONTPEGBOTTOM, ML_DONTPEGTOP, ML_TWOSIDED};
use crate::rdata::RenderData;
use crate::wad::lump_name;

/// The flat that is drawn as the sky.
const SKY: &str = "F_SKY1";
/// Only textures this high go on from their end to their start.
const WHOLE: i32 = 128;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Side {
    pub offset: Point,
    /// Of a wall over, under and in the middle of it, or nothing.
    pub top: Option<String>,
    pub bottom: Option<String>,
    pub middle: Option<String>,
    pub sector: usize,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Line {
    pub from: Point,
    pub to: Point,
    pub flags: i16,
    pub special: i16,
    pub tag: i16,
    /// On the right of it.
    pub front: Side,
    pub back: Option<Side>,
}

/// An edge of an area, or the piece of one between two corners. The
/// sector is on its right.
#[derive(Copy, Clone)]
struct Edge {
    from: Point,
    to: Point,
    sector: usize,
    /// Where the area is in the text.
    line: usize,
    /// How far from the start of the edge that this is a piece of.
    along: i32,
}

/// (A square root is the same on every computer, unlike `hypot`.)
pub(super) fn distance(a: Point, b: Point) -> i32 {
    let (dx, dy) = ((b.x - a.x) as i64, (b.y - a.y) as i64);
    ((dx * dx + dy * dy) as f64).sqrt().round() as i32
}

/// Whether a point that is on the line through `a` and `b` is between
/// them.
fn between(p: Point, a: Point, b: Point) -> bool {
    let along = |p: Point| {
        (b.x - a.x) as i64 * (p.x - a.x) as i64 + (b.y - a.y) as i64 * (p.y - a.y) as i64
    };
    along(p) > 0 && along(p) < along(b)
}

/// All edges, in the order of the text, with their sectors on the right.
fn edges(sectors: &[SectorText]) -> Result<Vec<Edge>, MapError> {
    let mut edges = Vec::new();
    for (sector, text) in sectors.iter().enumerate() {
        for area in &text.areas {
            let next = |i: usize| area.points[(i + 1) % area.points.len()];
            let mut twice = 0;
            for (i, &p) in area.points.iter().enumerate() {
                let q = next(i);
                if p == q {
                    return Err(MapError::new(area.line, format!("{p} is there twice")));
                }
                twice += p.x as i64 * q.y as i64 - q.x as i64 * p.y as i64;
            }
            if twice == 0 {
                return Err(MapError::new(area.line, "there is nothing in this area"));
            }
            // Clockwise an area is on the right of its edges, and what is
            // around a hole when it is the other way round.
            let turn = (twice > 0) != area.hole;
            for (i, &p) in area.points.iter().enumerate() {
                let (from, to) = if turn { (next(i), p) } else { (p, next(i)) };
                edges.push(Edge {
                    from,
                    to,
                    sector,
                    line: area.line,
                    along: 0,
                });
            }
        }
    }
    Ok(edges)
}

/// Cuts the edges at every corner that lies on them.
fn cut(edges: &[Edge]) -> Result<Vec<Edge>, MapError> {
    let mut pieces = Vec::new();
    for edge in edges {
        let mut corners: Vec<Point> = edges
            .iter()
            .map(|other| other.from)
            .filter(|p| p.side(edge.from, edge.to) == 0 && between(*p, edge.from, edge.to))
            .collect();
        corners.sort_by_key(|&p| (p.x - edge.from.x).abs() + (p.y - edge.from.y).abs());
        corners.dedup();
        corners.push(edge.to);
        let mut from = edge.from;
        for to in corners {
            pieces.push(Edge {
                from,
                to,
                along: distance(edge.from, from),
                ..*edge
            });
            from = to;
        }
        // Only edges that lie on each other can be cut so often.
        if pieces.len() > 2 * MOSTPOINTS {
            return Err(MapError::new(edge.line, "too many corners lie on edges"));
        }
    }
    Ok(pieces)
}

/// How much larger the numbers are for a point just beside a line.
const FINE: i128 = 1 << 32;

/// The sectors that have the point just to the right of the middle of a
/// line.
fn sectors_right_of(edges: &[Edge], from: Point, to: Point) -> Vec<usize> {
    let x = (from.x + to.x) as i128 * FINE / 2 + (to.y - from.y) as i128;
    let y = (from.y + to.y) as i128 * FINE / 2 - (to.x - from.x) as i128;
    sectors_at(edges, x, y)
}

/// The sectors around a point, by how often a ray from it crosses their
/// edges.
fn sectors_at(edges: &[Edge], x: i128, y: i128) -> Vec<usize> {
    let mut inside: BTreeMap<usize, bool> = BTreeMap::new();
    for edge in edges {
        let (a, b) = (edge.from, edge.to);
        let (ay, by) = (a.y as i128 * FINE, b.y as i128 * FINE);
        if (ay > y) == (by > y) {
            continue;
        }
        let side = (b.x - a.x) as i128 * (y - ay) - (b.y - a.y) as i128 * (x - a.x as i128 * FINE);
        if (side > 0) == (b.y > a.y) {
            *inside.entry(edge.sector).or_default() ^= true;
        }
    }
    let found = inside.into_iter().filter(|&(_, inside)| inside);
    found.map(|(sector, _)| sector).collect()
}

/// No two edges cross each other, and nothing is in two areas or in a
/// hole that is outside.
fn check(source: &Source, edges: &[Edge], pieces: &[Edge]) -> Result<(), MapError> {
    for (i, a) in pieces.iter().enumerate() {
        for b in &pieces[..i] {
            let apart = |p: Point, q: Point, a: Point, b: Point| {
                p.side(a, b).signum() * q.side(a, b).signum() < 0
            };
            if apart(a.from, a.to, b.from, b.to) && apart(b.from, b.to, a.from, a.to) {
                let what = format!(
                    "{} {} crosses {} {} of line {}",
                    a.from, a.to, b.from, b.to, b.line
                );
                return Err(MapError::new(a.line, what));
            }
        }
    }
    for piece in pieces {
        let right = sectors_right_of(edges, piece.from, piece.to);
        if right != [piece.sector] {
            let name = |&sector: &usize| source.sectors[sector].name.as_str();
            let names: Vec<&str> = right.iter().map(name).collect();
            let what = match names[..] {
                [] | [_] => format!("the area at {} {} does not add up", piece.from, piece.to),
                _ => format!(
                    "{} lie on each other at {} {}",
                    names.join(" and "),
                    piece.from,
                    piece.to
                ),
            };
            return Err(MapError::new(piece.line, what));
        }
    }
    Ok(())
}

/// The sector around a point of the map, if there is one.
pub fn sector_at(source: &Source, p: Point) -> Result<Option<usize>, MapError> {
    let edges = edges(&source.sectors)?;
    let found = sectors_at(&edges, p.x as i128 * FINE, p.y as i128 * FINE);
    Ok(found.first().copied())
}

/// The numbers of the tags, in the order of the sectors that have them.
pub fn tags(source: &Source) -> Vec<&str> {
    let mut tags: Vec<&str> = Vec::new();
    for tag in source.sectors.iter().filter_map(|s| s.tag.as_deref()) {
        if !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    tags
}

/// What makes the sides of a line out of its sectors and what is said of
/// it.
struct Maker<'a> {
    source: &'a Source,
    pictures: &'a RenderData,
}

impl Maker<'_> {
    /// A texture that covers so many units, from this row of it on. One
    /// that is less high has nothing below its end, and the game would
    /// draw what is behind it in memory.
    fn texture(&self, line: usize, name: &str, row: i32, units: i32) -> Result<String, MapError> {
        let number = self.pictures.check_texture_num_for_name(&lump_name(name));
        if number <= 0 {
            return Err(MapError::new(line, format!("there is no texture {name}")));
        }
        let height = self.pictures.textures[number as usize].height as i32;
        if height != WHOLE && (row < 0 || row + units > height) {
            let what = format!("{name} is {height} high, too low for {units} from {row} on");
            return Err(MapError::new(line, what));
        }
        Ok(name.to_string())
    }

    /// The side of an edge, with what is behind it.
    fn side(
        &self,
        edge: &Edge,
        behind: Option<usize>,
        said: Option<&LineText>,
    ) -> Result<Side, MapError> {
        let front = &self.source.sectors[edge.sector];
        let line = said.map_or(front.line, |said| said.line);
        let offset = said.and_then(|said| said.offset);
        let Point { x, y } = offset.unwrap_or(Point { x: 0, y: 0 });
        let of = |name: &str, units: i32| {
            let name = said
                .and_then(|said| said.texture.as_deref())
                .unwrap_or(name);
            self.texture(line, name, y, units).map(Some)
        };
        let (floor, ceiling) = (front.floor.0 as i32, front.ceiling.0 as i32);
        let (mut top, mut bottom, mut middle) = (None, None, None);
        match behind.map(|sector| &self.source.sectors[sector]) {
            None => middle = of(&front.wall, ceiling - floor)?,
            Some(back) => {
                // What moves may leave a wall where there is none yet.
                let moves = front.tag.is_some() || back.tag.is_some();
                let sky = front.ceiling.1 == SKY && back.ceiling.1 == SKY;
                let (over, under) = (ceiling - back.ceiling.0 as i32, back.floor.0 as i32 - floor);
                if moves || (over > 0 && !sky) {
                    top = of(&front.top, over.max(0))?;
                }
                if moves || under > 0 {
                    bottom = of(&front.step, under.max(0))?;
                }
            }
        }
        Ok(Side {
            offset: Point {
                x: x + edge.along,
                y,
            },
            top,
            bottom,
            middle,
            sector: edge.sector,
        })
    }

    /// Whether a texture can start anywhere.
    fn whole(&self, texture: &Option<String>) -> bool {
        texture.as_ref().is_none_or(|name| {
            let number = self.pictures.check_texture_num_for_name(&lump_name(name));
            self.pictures.textures[number as usize].height as i32 == WHOLE
        })
    }
}

/// The lines of a map, in the order of its text.
pub fn lines(source: &Source, pictures: &RenderData) -> Result<Vec<Line>, MapError> {
    let edges = edges(&source.sectors)?;
    let pieces = cut(&edges)?;
    let mut by_ends: BTreeMap<(Point, Point), &Edge> = BTreeMap::new();
    for piece in &pieces {
        if let Some(other) = by_ends.insert((piece.from, piece.to), piece) {
            let name = |edge: &Edge| &source.sectors[edge.sector].name;
            let what = format!(
                "{} and {} lie on each other at {} {}",
                name(other),
                name(piece),
                piece.from,
                piece.to
            );
            return Err(MapError::new(piece.line, what));
        }
    }
    check(source, &edges, &pieces)?;

    let on = |said: &LineText, edge: &Edge| {
        let within = |p: Point| {
            p.side(said.from, said.to) == 0
                && (p == said.from || p == said.to || between(p, said.from, said.to))
        };
        within(edge.from) && within(edge.to) && {
            let (dx, dy) = (said.to.x - said.from.x, said.to.y - said.from.y);
            (edge.to.x - edge.from.x) * dx.signum() + (edge.to.y - edge.from.y) * dy.signum() > 0
        }
    };
    // Of two things said of one wall the later one counts.
    let said_of = |edge: &Edge| source.lines.iter().rev().find(|said| on(said, edge));
    for said in &source.lines {
        if !pieces.iter().any(|edge| on(said, edge)) {
            let what = format!(
                "no sector has a wall from {} to {} on its right",
                said.from, said.to
            );
            return Err(MapError::new(said.line, what));
        }
    }

    let maker = Maker { source, pictures };
    let tags = tags(source);
    let mut lines = Vec::new();
    for piece in &pieces {
        let other = by_ends.get(&(piece.to, piece.from)).copied();
        let (said, other_said) = (said_of(piece), other.and_then(said_of));
        if said.or(other_said).is_none() && other.is_some_and(|o| o.sector == piece.sector) {
            // Two areas of one sector: there is nothing to see here.
            continue;
        }
        // Each line is made once, at one of its two edges. If one has a
        // special it is that one, for it works from its right side.
        let has_special = |said: Option<&LineText>| said.is_some_and(|said| said.special.is_some());
        if let Some(other) = other {
            let earlier = (other.from, other.to) < (piece.from, piece.to);
            match (has_special(said), has_special(other_said)) {
                (true, true) => {
                    let what = "the other side of this line has a special too";
                    return Err(MapError::new(said.map_or(0, |said| said.line), what));
                }
                (false, true) => continue,
                (false, false) if earlier => continue,
                _ => {}
            }
        }

        let front = maker.side(piece, other.map(|other| other.sector), said)?;
        let back = other.map(|other| maker.side(other, Some(piece.sector), other_said));
        let back = back.transpose()?;
        let mut flags = match &back {
            None => ML_BLOCKING,
            Some(_) => ML_TWOSIDED,
        };
        if [said, other_said]
            .into_iter()
            .flatten()
            .any(|said| said.block)
        {
            flags |= ML_BLOCKING;
        }
        if let Some(back) = &back {
            // The textures go on from those of the walls beside them,
            // which start at the ceiling. Those of what moves go with it.
            let moves = |side: &Side| source.sectors[side.sector].tag.is_some();
            if !moves(&front) && !moves(back) {
                flags |= ML_DONTPEGTOP;
                if maker.whole(&front.bottom) && maker.whole(&back.bottom) {
                    flags |= ML_DONTPEGBOTTOM;
                }
            }
        }
        let (mut special, mut tag) = (0, 0);
        if let Some((line, (number, name))) =
            said.and_then(|said| Some((said.line, said.special.as_ref()?)))
        {
            special = *number;
            if let Some(name) = name {
                let Some(at) = tags.iter().position(|tag| tag == name) else {
                    return Err(MapError::new(line, format!("no sector has the tag {name}")));
                };
                tag = at as i16 + 1;
            }
        }
        lines.push(Line {
            from: piece.from,
            to: piece.to,
            flags,
            special,
            tag,
            front,
            back,
        });
    }
    Ok(lines)
}
