//! Reads the text of a map. Here it is only taken apart: whether its
//! sectors fit together is looked at when its lines are made, and whether
//! there is such a texture, flat or thing when it is put into a WAD.
//!
//! One thing is said in a line, in words with spaces between them.
//! Everything after a `#` is a comment. A point is two numbers with a
//! comma between them, such as `64,-128`, each from -8192 to 8192.
//!
//! ```text
//! map E1M2                    # the map it takes the place of
//! sector room                 # a new sector, with a name of its own
//! sector hall like room       # or one like another but for its areas and tag
//! floor -8 FLOOR4_8           # height, from -4096 to 4096, and flat
//! ceiling 120 CEIL3_5         # the same; not below the floor
//! light 160                   # 0 to 255; 160 unless it is said
//! special 0                   # 0 to 17; 0 unless it is said
//! tag up                      # for the specials of lines to find it
//! wall STARTAN3               # where there is nothing behind
//! step STEP1                  # where the floor behind is higher; as wall
//! top STARTAN3                # where the ceiling behind is lower; as wall
//! area 0,0 0,256 256,256 256,0    # three corners or more
//! hole 96,96 160,96 160,160 96,160
//! line 0,0 0,256 texture BROWN1 offset 8,-4 special 97 away block
//! thing player1 64,64 90      # angle 0, 45 ... 315; 0 (east) unless said
//! ```
//!
//! `map` comes once. Every sector has a floor, a ceiling, a wall and an
//! area that is not a hole; the lines from `floor` to `hole` are of the
//! sector above them. A `line` says something of the right side of the
//! wall from its first point to its second: a `texture` in place of all
//! three of the sector, an `offset`, a `special` from 1 to 141 with the
//! tag of the sectors it works on or `-` for none, and `block` for one
//! that nothing walks through. Names of pictures have at most eight
//! letters and are read in capitals.
//!
//! A map has at most 1000 sectors, 4000 corners, 4000 lines and 1000
//! things.

use std::str::{FromStr, SplitWhitespace};

use super::{MapError, Point};
use crate::level::map_numbers;

/// How far from the middle a corner may be. The distances between things
/// wrap around at twice this.
pub const MOSTFAR: i32 = 8192;
/// How much of each there may be. The time it takes to make a map grows
/// with the square of its corners.
pub const MOSTPOINTS: usize = 4000;
pub const MOSTSECTORS: usize = 1000;
pub const MOSTTHINGS: usize = 1000;

/// A map as it is written.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Source {
    /// The map it takes the place of, such as E1M1.
    pub name: String,
    pub sectors: Vec<SectorText>,
    pub lines: Vec<LineText>,
    pub things: Vec<ThingText>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SectorText {
    /// Where it is in the text.
    pub line: usize,
    pub name: String,
    /// Height and flat.
    pub floor: (i16, String),
    pub ceiling: (i16, String),
    pub light: i16,
    pub special: i16,
    pub tag: Option<String>,
    /// The textures of its walls: where there is nothing behind, where
    /// the floor behind is higher, and where the ceiling behind is lower.
    pub wall: String,
    pub step: String,
    pub top: String,
    pub areas: Vec<Area>,
}

/// A piece of a sector, or a hole in it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Area {
    pub line: usize,
    pub hole: bool,
    pub points: Vec<Point>,
}

/// What is said of the right side of a wall, seen from `from` to `to`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LineText {
    pub line: usize,
    pub from: Point,
    pub to: Point,
    /// In place of all three textures of the sector.
    pub texture: Option<String>,
    pub offset: Option<Point>,
    /// The special, and the tag of the sectors it works on.
    pub special: Option<(i16, Option<String>)>,
    pub block: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ThingText {
    pub line: usize,
    pub name: String,
    pub at: Point,
    /// In degrees: 0 is east, 90 north.
    pub angle: i16,
}

/// The words of a line that are still to be read.
struct Words<'a> {
    line: usize,
    words: SplitWhitespace<'a>,
}

impl<'a> Words<'a> {
    fn bad<T>(&self, what: impl Into<String>) -> Result<T, MapError> {
        Err(MapError::new(self.line, what))
    }

    fn word(&mut self, what: &str) -> Result<&'a str, MapError> {
        match self.words.next() {
            Some(word) => Ok(word),
            None => self.bad(format!("{what} is missing")),
        }
    }

    fn number<T: FromStr + PartialOrd + std::fmt::Display>(
        &mut self,
        what: &str,
        (least, most): (T, T),
    ) -> Result<T, MapError> {
        let word = self.word(what)?;
        match word.parse() {
            Ok(number) if number >= least && number <= most => Ok(number),
            _ => self.bad(format!("{what} is {word}, and not {least} to {most}")),
        }
    }

    fn point_of(&self, word: &str) -> Result<Point, MapError> {
        let near = |n: &i32| (-MOSTFAR..=MOSTFAR).contains(n);
        let number = |text: &str| text.parse().ok().filter(near);
        match word.split_once(',').map(|(x, y)| (number(x), number(y))) {
            Some((Some(x), Some(y))) => Ok(Point { x, y }),
            _ => self.bad(format!(
                "{word} is not a point such as 64,-128, with numbers up to {MOSTFAR}"
            )),
        }
    }

    fn point(&mut self) -> Result<Point, MapError> {
        let word = self.word("a point")?;
        self.point_of(word)
    }

    /// The name of a texture or a flat, of at most eight letters.
    fn picture(&mut self, what: &str) -> Result<String, MapError> {
        let word = self.word(what)?;
        if word.len() > 8 || !word.bytes().all(|c| c.is_ascii_graphic()) || word == "-" {
            return self.bad(format!("{word} is not the name of a picture"));
        }
        Ok(word.to_ascii_uppercase())
    }

    /// Nothing may follow.
    fn end(&mut self) -> Result<(), MapError> {
        match self.words.next() {
            Some(word) => self.bad(format!("{word} is too much here")),
            None => Ok(()),
        }
    }
}

/// A sector of which not everything has been said yet.
struct Unfinished {
    line: usize,
    name: String,
    floor: Option<(i16, String)>,
    ceiling: Option<(i16, String)>,
    light: i16,
    special: i16,
    tag: Option<String>,
    wall: Option<String>,
    step: Option<String>,
    top: Option<String>,
    areas: Vec<Area>,
}

impl Unfinished {
    /// A new one, or one like another but for its areas and its tag.
    fn new(line: usize, name: &str, like: Option<&SectorText>) -> Unfinished {
        Unfinished {
            line,
            name: name.to_string(),
            floor: like.map(|like| like.floor.clone()),
            ceiling: like.map(|like| like.ceiling.clone()),
            light: like.map_or(160, |like| like.light),
            special: like.map_or(0, |like| like.special),
            tag: None,
            wall: like.map(|like| like.wall.clone()),
            step: like.map(|like| like.step.clone()),
            top: like.map(|like| like.top.clone()),
            areas: Vec::new(),
        }
    }

    fn finish(self) -> Result<SectorText, MapError> {
        let missing = |what| MapError::new(self.line, format!("{} has no {what}", self.name));
        let floor = self.floor.ok_or_else(|| missing("floor"))?;
        let ceiling = self.ceiling.ok_or_else(|| missing("ceiling"))?;
        let wall = self.wall.ok_or_else(|| missing("wall"))?;
        if self.areas.iter().all(|area| area.hole) {
            return Err(missing("area"));
        }
        if floor.0 > ceiling.0 {
            let what = format!("the floor of {} is above its ceiling", self.name);
            return Err(MapError::new(self.line, what));
        }
        Ok(SectorText {
            line: self.line,
            name: self.name,
            floor,
            ceiling,
            light: self.light,
            special: self.special,
            tag: self.tag,
            step: self.step.unwrap_or_else(|| wall.clone()),
            top: self.top.unwrap_or_else(|| wall.clone()),
            wall,
            areas: self.areas,
        })
    }
}

/// The heights a sector can have, with room for what moves.
const HEIGHTS: (i16, i16) = (-4096, 4096);

fn read_line(words: &mut Words) -> Result<LineText, MapError> {
    let (from, to) = (words.point()?, words.point()?);
    if from == to {
        return words.bad("the line has no length");
    }
    let mut line = LineText {
        line: words.line,
        from,
        to,
        texture: None,
        offset: None,
        special: None,
        block: false,
    };
    let mut nothing = true;
    while let Some(word) = words.words.next() {
        nothing = false;
        match word {
            "texture" => line.texture = Some(words.picture("the texture")?),
            "offset" => line.offset = Some(words.point()?),
            "block" => line.block = true,
            "special" => {
                let number = words.number("the special", (1, 141))?;
                let tag = words.word("the tag, or - for none,")?;
                line.special = Some((number, Some(tag.to_string()).filter(|tag| tag != "-")));
            }
            _ => return words.bad(format!("{word} can not be said of a line")),
        }
    }
    if nothing {
        return words.bad("nothing is said of the line");
    }
    Ok(line)
}

impl Source {
    /// Reads a text, or says what is wrong in which line.
    pub fn parse(text: &str) -> Result<Source, MapError> {
        let mut source = Source::default();
        let mut sector: Option<Unfinished> = None;
        let mut points = 0;
        for (number, line) in text.lines().enumerate() {
            let line = line.split('#').next().unwrap_or_default();
            let mut words = Words {
                line: number + 1,
                words: line.split_whitespace(),
            };
            let Some(first) = words.words.next() else {
                continue;
            };
            match first {
                "map" => {
                    let name = words.word("the name of the map")?.to_ascii_uppercase();
                    if map_numbers(&name, false).is_none() {
                        return words.bad(format!("{name} is not a map such as E1M1"));
                    }
                    if !source.name.is_empty() {
                        return words.bad("there is a map already");
                    }
                    source.name = name;
                }
                "sector" => {
                    if let Some(done) = sector.take() {
                        source.sectors.push(done.finish()?);
                    }
                    if source.sectors.len() == MOSTSECTORS {
                        return words.bad(format!("more than {MOSTSECTORS} sectors"));
                    }
                    let name = words.word("the name of the sector")?;
                    let known = |name: &str| source.sectors.iter().find(|s| s.name == name);
                    if known(name).is_some() {
                        return words.bad(format!("there is a sector {name} already"));
                    }
                    let like = match words.words.next() {
                        None => None,
                        Some("like") => {
                            let other = words.word("the other sector")?;
                            match known(other) {
                                None => return words.bad(format!("no sector {other} before this")),
                                like => like,
                            }
                        }
                        Some(word) => return words.bad(format!("{word} is too much here")),
                    };
                    sector = Some(Unfinished::new(words.line, name, like));
                }
                "line" => {
                    // A wall runs between two corners of an area, and the
                    // areas have no more walls than corners.
                    if source.lines.len() == MOSTPOINTS {
                        return words.bad(format!("more than {MOSTPOINTS} lines"));
                    }
                    source.lines.push(read_line(&mut words)?);
                }
                "thing" => {
                    if source.things.len() == MOSTTHINGS {
                        return words.bad(format!("more than {MOSTTHINGS} things"));
                    }
                    let name = words.word("the name of the thing")?.to_string();
                    let at = words.point()?;
                    let mut angle = 0;
                    if words.words.clone().next().is_some() {
                        angle = words.number("the angle", (0, 359))?;
                        if angle % 45 != 0 {
                            return words.bad("things look in one of eight directions: 0, 45...");
                        }
                    }
                    source.things.push(ThingText {
                        line: words.line,
                        name,
                        at,
                        angle,
                    });
                }
                _ => {
                    let Some(sector) = sector.as_mut() else {
                        return words.bad(format!("{first} before the first sector"));
                    };
                    match first {
                        "floor" => {
                            let height = words.number("the height", HEIGHTS)?;
                            sector.floor = Some((height, words.picture("the flat")?));
                        }
                        "ceiling" => {
                            let height = words.number("the height", HEIGHTS)?;
                            sector.ceiling = Some((height, words.picture("the flat")?));
                        }
                        "light" => sector.light = words.number("the light", (0, 255))?,
                        "special" => sector.special = words.number("the special", (0, 17))?,
                        "tag" => sector.tag = Some(words.word("the tag")?.to_string()),
                        "wall" => sector.wall = Some(words.picture("the texture")?),
                        "step" => sector.step = Some(words.picture("the texture")?),
                        "top" => sector.top = Some(words.picture("the texture")?),
                        "area" | "hole" => {
                            let mut area = Area {
                                line: words.line,
                                hole: first == "hole",
                                points: Vec::new(),
                            };
                            while let Some(word) = words.words.next() {
                                area.points.push(words.point_of(word)?);
                                points += 1;
                                if points > MOSTPOINTS {
                                    return words.bad(format!("more than {MOSTPOINTS} corners"));
                                }
                            }
                            if area.points.len() < 3 {
                                return words.bad("an area has three corners or more");
                            }
                            sector.areas.push(area);
                        }
                        _ => return words.bad(format!("what is {first}?")),
                    }
                }
            }
            words.end()?;
        }
        if let Some(done) = sector.take() {
            source.sectors.push(done.finish()?);
        }
        if source.name.is_empty() {
            return Err(MapError::new(0, "the text does not say which map it is"));
        }
        if source.sectors.is_empty() {
            return Err(MapError::new(0, "the map has no sectors"));
        }
        Ok(source)
    }
}
