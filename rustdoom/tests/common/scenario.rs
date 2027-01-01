//! Demos written by a program, for what the shipped demos never
//! reach. A scenario is a script of commands, played on a map of the
//! shareware WAD in which some things and lines may have been changed.
//! The C game plays the same demo with the same changed WAD; see
//! `traces/README`.

use rustdoom::play::demo::Demo;
use rustdoom::play::{GameMode, World};
use rustdoom::rdata::{Pictures, RenderData};
use rustdoom::wad::Wad;

/// The same command for a number of tics.
pub struct Run {
    pub tics: usize,
    pub forward: i8,
    pub side: i8,
    /// The high byte of the turn: 256 would be a full turn.
    pub turn: i8,
    pub buttons: u8,
}

pub const fn run(tics: usize, forward: i8, side: i8, turn: i8, buttons: u8) -> Run {
    Run {
        tics,
        forward,
        side,
        turn,
        buttons,
    }
}

/// A demo of version 1.9 for one player on a map of the first episode,
/// without monsters respawning or being fast.
pub fn demo_lump(skill: u8, map: u8, script: &[Run]) -> Vec<u8> {
    let mut lump = vec![109, skill, 1, map, 0, 0, 0, 0, 0, 1, 0, 0, 0];
    for run in script {
        for _ in 0..run.tics {
            lump.extend([
                run.forward as u8,
                run.side as u8,
                run.turn as u8,
                run.buttons,
            ]);
        }
    }
    lump.push(0x80);
    lump
}

/// A change to a map in the WAD. Sizes stay as they are.
pub enum Change {
    /// The thing with this number: x, y, angle and kind, as in the
    /// THINGS lump. It appears at every skill.
    Thing(usize, [i16; 4]),
    /// The line with this number: its special and tag.
    Line(usize, i16, i16),
    /// The sector with this number: its tag.
    Sector(usize, i16),
}

/// Where a lump starts in the file, `after` lumps behind the one
/// named, and how long it is.
fn lump_range(wad: &[u8], name: &str, after: usize) -> std::ops::Range<usize> {
    let int = |at: usize| u32::from_le_bytes(wad[at..at + 4].try_into().unwrap()) as usize;
    let mut wanted = [0u8; 8];
    wanted[..name.len()].copy_from_slice(name.as_bytes());

    let (count, directory) = (int(4), int(8));
    let lump = (0..count)
        .find(|i| wad[directory + 16 * i + 8..directory + 16 * i + 16] == wanted)
        .unwrap_or_else(|| panic!("no lump {name}"));
    let entry = directory + 16 * (lump + after);
    int(entry)..int(entry) + int(entry + 4)
}

pub fn change_wad(wad: &mut [u8], map: u8, changes: &[Change]) {
    let name = format!("E1M{map}");
    let things = lump_range(wad, &name, 1);
    let lines = lump_range(wad, &name, 2);
    let sectors = lump_range(wad, &name, 8);

    for change in changes {
        let (range, offset, values) = match *change {
            Change::Thing(i, [x, y, angle, kind]) => {
                (things.clone(), 10 * i, vec![x, y, angle, kind, 7])
            }
            Change::Line(i, special, tag) => (lines.clone(), 14 * i + 6, vec![special, tag]),
            Change::Sector(i, tag) => (sectors.clone(), 26 * i + 24, vec![tag]),
        };
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        let lump = &mut wad[range];
        lump[offset..offset + bytes.len()].copy_from_slice(&bytes);
    }
}

pub struct Scenario {
    /// Of the demo file, and of the trace in `tests/demos`.
    pub name: &'static str,
    pub skill: u8,
    pub map: u8,
    pub changes: &'static [Change],
    pub script: &'static [Run],
    /// The first 200 lines of the C game's trace.
    pub start: &'static str,
    /// FNV-1a of the whole trace of the C game, as text.
    pub hash: u32,
}

impl Scenario {
    /// Plays the scenario and compares every tic with the C game's.
    /// `look` is given the world after each tic, to check that what
    /// the scenario is for did happen.
    ///
    /// With `RUSTDOOM_SCENARIO_OUT` set to a directory, the demo and
    /// the changed WAD are written there for the C game, and the
    /// scenario is played without comparing.
    pub fn check(&self, mut look: impl FnMut(&World)) {
        let mut bytes = std::fs::read(super::shareware_path()).unwrap();
        change_wad(&mut bytes, self.map, self.changes);
        let lump = demo_lump(self.skill, self.map, self.script);

        let out = std::env::var_os("RUSTDOOM_SCENARIO_OUT");
        if let Some(out) = &out {
            let dir = std::path::Path::new(out).join(self.name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("doom1.wad"), &bytes).unwrap();
            std::fs::write(dir.join(format!("{}.lmp", self.name)), &lump).unwrap();
        }

        let mut wad = Wad::new();
        wad.add_wad(bytes, "the changed doom1.wad").unwrap();
        let data = RenderData::new(&wad).unwrap();
        let pictures = Pictures {
            wad: &wad,
            data: &data,
        };
        let demo = Demo::parse(&lump, GameMode::Shareware).unwrap();
        let mut world = World::new(&wad, &pictures, demo.settings).unwrap();

        let mut theirs = self.start.lines();
        let mut hash: u32 = 2166136261;
        for (tic, cmds) in demo.tics.iter().enumerate() {
            world.run_demo_tic(cmds);
            look(&world);

            let line = world.trace_line(tic as i32);
            if out.is_some() {
                continue;
            }
            if let Some(theirs) = theirs.next() {
                assert_eq!(line, theirs, "{}: tic {tic}", self.name);
            }
            for byte in line.bytes().chain([b'\n']) {
                hash = (hash ^ byte as u32).wrapping_mul(16777619);
            }
        }
        if out.is_some() {
            return;
        }
        assert_eq!(theirs.next(), None, "{}: the C game went on", self.name);
        assert_eq!(hash, self.hash, "{}: hash of the whole trace", self.name);
    }
}
