//! Makes maps out of a text that a person can write, and review in a
//! diff. [`text`] tells how such a text is written. The original has
//! nothing like it: its maps came from an editor and a node builder that
//! were not released with it.
//!
//! - [`text`]: reads the text
//! - [`lines`]: makes its areas into lines with sides
//! - [`nodes`]: divides the map into convex pieces, for drawing
//! - [`lumps`]: writes all this as the game reads it

use std::fmt;

pub mod lines;
pub mod lumps;
pub mod nodes;
pub mod text;

/// What is wrong with a text, and where.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MapError {
    /// The line of the text, from 1, or 0 for the whole of it.
    pub line: usize,
    pub what: String,
}

impl MapError {
    pub(crate) fn new(line: usize, what: impl Into<String>) -> MapError {
        MapError {
            line,
            what: what.into(),
        }
    }
}

impl fmt::Display for MapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            0 => write!(f, "{}", self.what),
            line => write!(f, "line {line}: {}", self.what),
        }
    }
}

impl std::error::Error for MapError {}

/// A corner, in the units of the map.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{},{}", self.x, self.y)
    }
}

impl Point {
    /// On which side of the line from `a` to `b` it is: more than 0 on
    /// the left, 0 on the line, less on the right. The size is the
    /// distance times the length of the line.
    pub(crate) fn side(self, a: Point, b: Point) -> i64 {
        (b.x - a.x) as i64 * (self.y - a.y) as i64 - (b.y - a.y) as i64 * (self.x - a.x) as i64
    }
}
