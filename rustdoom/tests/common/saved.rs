//! Saved levels with some of their bytes changed.

use rustdoom::play::saveg::Reader;
use rustdoom::play::World;

/// A level of the shareware game as it lies in a saved game. The player
/// comes first, then the sectors, the lines with their sides, the
/// things and the movers.
pub struct Saved {
    pub bytes: Vec<u8>,
    /// The level as it was when it started.
    start: World,
}

/// The size of a player in a saved game.
pub const PLAYER: usize = 320;

impl Saved {
    /// `world` is saved, and will be loaded into `start`.
    pub fn new(world: &World, start: World) -> Saved {
        let mut bytes = Vec::new();
        world.archive(&mut bytes);
        Saved { bytes, start }
    }

    /// E1M1 as it starts, but for this.
    pub fn e1m1(change: impl FnOnce(&mut World)) -> Saved {
        let start = super::spoil::start(&super::shareware_wad()).unwrap();
        let mut world = start.clone();
        change(&mut world);
        Saved::new(&world, start)
    }

    /// Where a sector is.
    pub fn sector(&self, sector: usize) -> usize {
        PLAYER + 14 * sector
    }

    /// Where a line is. Each has three numbers, and five more for each
    /// of its sides.
    pub fn line(&self, line: usize) -> usize {
        let level = &self.start.level;
        let before = level.lines[..line].iter();
        let sides = before.flat_map(|l| l.sidenum).filter(|&side| side != -1);
        self.sector(level.sectors.len()) + 6 * line + 10 * sides.count()
    }

    /// Where the first thing is, after the byte that says it is one.
    pub fn first_thing(&self) -> usize {
        let class = self.line(self.start.level.lines.len());
        (class + 1).next_multiple_of(4)
    }

    /// Loads it with the bytes from `at` on changed.
    pub fn with(&self, at: usize, changed: &[u8]) -> Result<World, String> {
        let mut bytes = self.bytes.clone();
        bytes[at..at + changed.len()].copy_from_slice(changed);

        let mut world = self.start.clone();
        let mut reader = Reader::new(&bytes, 0);
        world.unarchive(&mut reader)?;
        assert_eq!(reader.pos, bytes.len());
        Ok(world)
    }

    /// What is said to a number of 16 bits there.
    pub fn short(&self, at: usize, value: i16) -> Result<(), String> {
        self.with(at, &value.to_le_bytes()).map(|_| ())
    }

    /// What is said to a number of 32 bits there.
    pub fn long(&self, at: usize, value: i32) -> Result<(), String> {
        self.with(at, &value.to_le_bytes()).map(|_| ())
    }
}
