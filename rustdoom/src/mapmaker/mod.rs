//! Makes maps out of a text that a person can write, and review in a
//! diff. [`text`] tells how such a text is written. The original has
//! nothing like it: its maps came from an editor and a node builder that
//! were not released with it.
//!
//! - [`text`]: reads the text
//! - [`lines`]: makes its areas into lines with sides
//! - [`nodes`]: divides the map into convex pieces, for drawing
//! - [`lumps`]: writes all this as the game reads it
//! - [`things`]: the names of weapons and other things

use std::fmt;

use crate::addons::check_map_data;
use crate::level::MapThing;
use crate::play::GameMode;
use crate::rdata::{PictureLookup, Pictures, RenderData};
use crate::wad::{lump_name, Wad};
use text::Source;

pub mod lines;
pub mod lumps;
pub mod nodes;
pub mod text;
pub mod things;

/// The options of a thing: there at every skill.
const ALWAYS: i16 = 7;
/// How many places to start at a deathmatch has to have, and can have.
const STARTS: std::ops::RangeInclusive<usize> = 4..=10;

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

/// The things of a map, each in one of its sectors.
fn placed(source: &Source, game: &Wad) -> Result<Vec<MapThing>, MapError> {
    let mut placed = Vec::new();
    for thing in &source.things {
        let bad = |what: String| Err(MapError::new(thing.line, what));
        let Some(kind) = things::number(&thing.name, game) else {
            return bad(format!("this game has no {} to place", thing.name));
        };
        if lines::sector_at(source, thing.at)?.is_none() {
            return bad(format!("{} at {} is outside", thing.name, thing.at));
        }
        placed.push(MapThing {
            x: thing.at.x as i16,
            y: thing.at.y as i16,
            angle: thing.angle,
            kind,
            options: ALWAYS,
        });
    }
    let count = |name: &str| source.things.iter().filter(|t| t.name == name).count();
    for player in ["player1", "player2", "player3", "player4"] {
        if count(player) != 1 {
            let what = format!("the map has {} things {player}, not 1", count(player));
            return Err(MapError::new(0, what));
        }
    }
    let starts = count("deathmatch");
    if !STARTS.contains(&starts) {
        let what = format!("the map has {starts} things deathmatch, not 4 to 10");
        return Err(MapError::new(0, what));
    }
    Ok(placed)
}

/// Makes a file with a map out of its text, with the pictures of a game.
/// The same text always gives the same bytes. What comes out has been
/// loaded as the game loads it.
pub fn compile(
    text: &str,
    game: &Wad,
    pictures: &RenderData,
    mode: GameMode,
) -> Result<Vec<u8>, MapError> {
    let source = Source::parse(text)?;
    let by_name = Pictures {
        wad: game,
        data: pictures,
    };
    for sector in &source.sectors {
        for flat in [&sector.floor.1, &sector.ceiling.1] {
            by_name
                .flat_num_for_name(&lump_name(flat))
                .map_err(|_| MapError::new(sector.line, format!("there is no flat {flat}")))?;
        }
    }
    let lines = lines::lines(&source, pictures)?;
    let placed = placed(&source, game)?;
    let tree = nodes::build(&lines)?;
    let tags = lines::tags(&source);
    let lumps = lumps::lumps(&placed, &source.sectors, &tags, &lines, &tree)?;
    let file = lumps::file(&source.name, &lumps);
    check_map_data(
        game,
        pictures,
        mode,
        file.clone(),
        "the game does not take it",
    )
    .map_err(|err| MapError::new(0, err.to_string()))?;
    Ok(file)
}
