//! Divides a map into convex pieces, the subsectors, and makes the tree
//! of nodes that leads to them: what the node builder of the original
//! did before the game saw a map.
//!
//! A line of the map divides everything in two, and then other lines the
//! halves, until no line has anything on its left any more. What is left
//! over then is convex, and since the lines face their sectors with their
//! right sides, all of it is in one sector.
//!
//! The lines that are cut get a new corner, and a corner has whole
//! numbers, so that it is often a little beside the line. Nothing is
//! worked out from such a corner: a piece of a line knows as fractions of
//! the line where it starts and ends, and so everything is exact until
//! the corners are written down. Lines are preferred whose cuts come out
//! even all the same.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use super::lines::Line;
use super::{MapError, Point};

/// How deep the tree may become. That of a map that is not made to be
/// bad has some dozens of levels; the game takes 1,024.
const MOSTDEEP: usize = 256;
/// The numbers of corners and segs have 15 bits.
const MOST: usize = 0x7fff;

/// What a line costs that divides a map, next to how uneven the halves
/// are: for each line it cuts, and more if the cut is not even.
const CUT: i64 = 8;
const UNEVEN: i64 = 1000;

/// A piece of a line, seen from one of its sides.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Seg {
    /// The corners, the one on the left first: the sector is on its right.
    pub from: usize,
    pub to: usize,
    pub line: usize,
    /// Seen from the back of the line.
    pub back: bool,
}

/// A rectangle around corners.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Bounds {
    pub top: i32,
    pub bottom: i32,
    pub left: i32,
    pub right: i32,
}

/// What a node leads to.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Child {
    Node(usize),
    Subsector(usize),
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Node {
    /// The line that divides.
    pub from: Point,
    pub to: Point,
    /// What is on its right and on its left.
    pub bounds: [Bounds; 2],
    pub children: [Child; 2],
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Tree {
    /// The corners of the lines, and those that were made by cuts.
    pub corners: Vec<Point>,
    pub segs: Vec<Seg>,
    /// The first seg of each subsector, and how many there are.
    pub subsectors: Vec<(usize, usize)>,
    /// The last one is the root. There is none when all is convex.
    pub nodes: Vec<Node>,
}

/// A place on a line, as a fraction of the way from its start to its end.
#[derive(Copy, Clone, PartialEq, Eq)]
struct Fraction {
    over: i64,
    /// More than 0.
    under: i64,
}

const START: Fraction = Fraction { over: 0, under: 1 };
const END: Fraction = Fraction { over: 1, under: 1 };

impl Fraction {
    /// Where a line is cut whose ends have these sides of the one that
    /// cuts it (see `Point::side`).
    fn between(a: i64, b: i64) -> Fraction {
        let sign = (a - b).signum();
        Fraction {
            over: a * sign,
            under: (a - b) * sign,
        }
    }

    /// The corner there, and whether it is right on the line.
    fn corner(self, line: &Line) -> (Point, bool) {
        let (over, under) = (self.over as i128, self.under as i128);
        let part = |from: i32, to: i32| {
            let part = over * (to - from) as i128;
            let nearest = (2 * part + under).div_euclid(2 * under);
            (from + nearest as i32, part % under == 0)
        };
        let (x, even_x) = part(line.from.x, line.to.x);
        let (y, even_y) = part(line.from.y, line.to.y);
        (Point { x, y }, even_x && even_y)
    }
}

/// A piece of a line while the map is divided.
#[derive(Copy, Clone)]
struct Piece {
    line: usize,
    back: bool,
    from: Fraction,
    to: Fraction,
}

/// Where a piece is, seen from a line that divides.
#[derive(Copy, Clone)]
enum Place {
    Right,
    Left,
    Cut { at: Fraction, left_first: bool },
}

struct Builder<'a> {
    lines: &'a [Line],
    tree: Tree,
    numbers: BTreeMap<Point, usize>,
}

impl Builder<'_> {
    fn corner(&mut self, p: Point) -> usize {
        *self.numbers.entry(p).or_insert_with(|| {
            self.tree.corners.push(p);
            self.tree.corners.len() - 1
        })
    }

    fn place(&self, piece: &Piece, by: &Line) -> Place {
        let line = &self.lines[piece.line];
        let (a, b) = (line.from.side(by.from, by.to), line.to.side(by.from, by.to));
        if a == 0 && b == 0 {
            // On the same line. What faces the other way is on the left.
            let along = |p: Point, q: Point| {
                let (dx, dy) = ((by.to.x - by.from.x) as i64, (by.to.y - by.from.y) as i64);
                (q.x - p.x) as i64 * dx + (q.y - p.y) as i64 * dy > 0
            };
            return if along(line.from, line.to) != piece.back {
                Place::Right
            } else {
                Place::Left
            };
        }
        let side = |at: Fraction| {
            let (over, under) = (at.over as i128, at.under as i128);
            (a as i128 * (under - over) + b as i128 * over).cmp(&0)
        };
        match (side(piece.from), side(piece.to)) {
            (Ordering::Less | Ordering::Equal, Ordering::Less | Ordering::Equal) => Place::Right,
            (Ordering::Greater | Ordering::Equal, Ordering::Greater | Ordering::Equal) => {
                Place::Left
            }
            (from, _) => Place::Cut {
                at: Fraction::between(a, b),
                left_first: from == Ordering::Greater,
            },
        }
    }

    /// The line that divides these best, or none if nothing is on the
    /// left of any.
    fn best(&self, pieces: &[Piece]) -> Option<usize> {
        let mut candidates: Vec<usize> = pieces.iter().map(|piece| piece.line).collect();
        candidates.sort_unstable();
        candidates.dedup();
        let mut best = None;
        for &candidate in &candidates {
            let by = &self.lines[candidate];
            let (mut right, mut left, mut cost) = (0i64, 0i64, 0);
            for piece in pieces {
                match self.place(piece, by) {
                    Place::Right => right += 1,
                    Place::Left => left += 1,
                    Place::Cut { at, .. } => {
                        right += 1;
                        left += 1;
                        let (_, even) = at.corner(&self.lines[piece.line]);
                        cost += if even { CUT } else { UNEVEN };
                    }
                }
                if best.is_some_and(|(least, _)| cost >= least) {
                    break;
                }
            }
            if right == 0 || left == 0 {
                continue;
            }
            cost += (right - left).abs();
            if best.is_none_or(|(least, _)| cost < least) {
                best = Some((cost, candidate));
            }
        }
        best.map(|(_, candidate)| candidate)
    }

    fn bounds(&self, pieces: &[Piece]) -> Bounds {
        let corners = pieces.iter().flat_map(|piece| {
            let line = &self.lines[piece.line];
            [piece.from.corner(line).0, piece.to.corner(line).0]
        });
        let none = Bounds {
            top: i32::MIN,
            bottom: i32::MAX,
            left: i32::MAX,
            right: i32::MIN,
        };
        corners.fold(none, |bounds, Point { x, y }| Bounds {
            top: bounds.top.max(y),
            bottom: bounds.bottom.min(y),
            left: bounds.left.min(x),
            right: bounds.right.max(x),
        })
    }

    /// Writes down the segs of a convex piece of the map. Those shorter
    /// than the distance between two corners are left out, and if there
    /// are no others there is nothing to be seen here.
    fn subsector(&mut self, pieces: &[Piece]) -> Option<Child> {
        let first = self.tree.segs.len();
        for piece in pieces {
            let line = &self.lines[piece.line];
            let (from, to) = (piece.from.corner(line).0, piece.to.corner(line).0);
            if from != to {
                let seg = Seg {
                    from: self.corner(from),
                    to: self.corner(to),
                    line: piece.line,
                    back: piece.back,
                };
                self.tree.segs.push(seg);
            }
        }
        let count = self.tree.segs.len() - first;
        (count > 0).then(|| {
            self.tree.subsectors.push((first, count));
            Child::Subsector(self.tree.subsectors.len() - 1)
        })
    }

    fn divide(&mut self, pieces: &[Piece], deep: usize) -> Result<Option<Child>, MapError> {
        let Some(best) = self.best(pieces) else {
            return Ok(self.subsector(pieces));
        };
        if deep == MOSTDEEP {
            let what = "the map has too many lines one behind another";
            return Err(MapError::new(0, what));
        }
        let by = &self.lines[best];
        let (mut right, mut left) = (Vec::new(), Vec::new());
        for &piece in pieces {
            match self.place(&piece, by) {
                Place::Right => right.push(piece),
                Place::Left => left.push(piece),
                Place::Cut { at, left_first } => {
                    let (first, second) = (Piece { to: at, ..piece }, Piece { from: at, ..piece });
                    let (on_left, on_right) = if left_first {
                        (first, second)
                    } else {
                        (second, first)
                    };
                    left.push(on_left);
                    right.push(on_right);
                }
            }
        }
        let bounds = [self.bounds(&right), self.bounds(&left)];
        let right = self.divide(&right, deep + 1)?;
        let left = self.divide(&left, deep + 1)?;
        let (Some(right), Some(left)) = (right, left) else {
            return Ok(right.or(left));
        };
        self.tree.nodes.push(Node {
            from: by.from,
            to: by.to,
            bounds,
            children: [right, left],
        });
        Ok(Some(Child::Node(self.tree.nodes.len() - 1)))
    }
}

/// Makes the tree for these lines.
pub fn build(lines: &[Line]) -> Result<Tree, MapError> {
    let mut builder = Builder {
        lines,
        tree: Tree::default(),
        numbers: BTreeMap::new(),
    };
    let mut pieces = Vec::new();
    for (number, line) in lines.iter().enumerate() {
        builder.corner(line.from);
        builder.corner(line.to);
        pieces.push(Piece {
            line: number,
            back: false,
            from: START,
            to: END,
        });
        if line.back.is_some() {
            pieces.push(Piece {
                line: number,
                back: true,
                from: END,
                to: START,
            });
        }
    }
    if pieces.is_empty() {
        return Err(MapError::new(0, "the map has no lines"));
    }
    builder.divide(&pieces, 0)?;
    let tree = builder.tree;
    if tree.corners.len() > MOST || tree.segs.len() > MOST {
        return Err(MapError::new(0, "the map has too many lines"));
    }
    Ok(tree)
}
