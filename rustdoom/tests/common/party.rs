//! Demos of several players who run about, shoot and press things
//! without a plan, for the rules of network games. The C game plays the
//! same demo with the same changed WAD; see `traces/README`.

use rustdoom::game::{Game, GameState};
use rustdoom::play::player::{TicCmd, MAXPLAYERS};
use rustdoom::play::GameMode;
use rustdoom::rdata::{Pictures, RenderData};
use rustdoom::wad::Wad;

use super::scenario::{change_wad, Change};

const DEMOMARKER: u8 = 0x80;

pub struct Party {
    /// Of the demo file and the C game's trace.
    pub name: &'static str,
    /// From 0.
    pub skill: u8,
    /// The map of the first episode.
    pub map: u8,
    /// 0, or 1 or 2 for the rules of a deathmatch.
    pub deathmatch: u8,
    pub players: usize,
    pub tics: usize,
    /// Another number gives other commands.
    pub seed: u32,
    pub changes: &'static [Change],
    /// Of the C game's trace: FNV-1a of its lines up to every ten
    /// seconds, and then of all of them.
    pub sums: &'static [u32],
}

/// The commands of one player.
struct Wanderer {
    seed: u32,
    command: [u8; 4],
}

impl Wanderer {
    fn below(&mut self, limit: u32) -> u32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) % limit
    }

    /// What is held for a while changes now and then.
    fn next(&mut self) -> [u8; 4] {
        if self.below(12) == 0 {
            let forward = [50i8, 50, 50, 25, 0, -50][self.below(6) as usize];
            let side = [0i8, 0, 0, 40, -40][self.below(5) as usize];
            let turn = [0i8, 0, 2, -2, 5, -5][self.below(6) as usize];
            // fire, use, both, or the weapon of a number
            let buttons = match self.below(8) {
                0..=3 => 1,
                4 | 5 => 2,
                6 => 4 | (self.below(7) as u8) << 3,
                _ => 0,
            };
            self.command = [forward as u8, side as u8, turn as u8, buttons];
        }
        self.command
    }
}

impl Party {
    /// The demo, as version 1.9 writes it.
    pub fn demo_lump(&self) -> Vec<u8> {
        let mut lump = vec![109, self.skill, 1, self.map, self.deathmatch, 0, 0, 0, 0];
        lump.extend((0..MAXPLAYERS).map(|i| (i < self.players) as u8));
        let mut players: Vec<Wanderer> = (1..=self.players as u32)
            .map(|i| Wanderer {
                seed: self.seed.wrapping_mul(0x9e37_79b9).wrapping_add(i),
                command: [0; 4],
            })
            .collect();
        for _ in 0..self.tics {
            for player in &mut players {
                lump.extend(player.next());
            }
        }
        lump.push(DEMOMARKER);
        lump
    }

    /// The shareware WAD with the changes of the map.
    pub fn wad_bytes(&self) -> Vec<u8> {
        let mut bytes = std::fs::read(super::shareware_path()).unwrap();
        change_wad(&mut bytes, self.map, self.changes);
        bytes
    }

    /// With `RUSTDOOM_SCENARIO_OUT` set to a directory, writes the demo
    /// and the changed WAD there for the C game.
    pub fn write_out(&self) {
        if let Some(out) = std::env::var_os("RUSTDOOM_SCENARIO_OUT") {
            let dir = std::path::Path::new(&out).join(self.name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("doom1.wad"), self.wad_bytes()).unwrap();
            let lump = self.demo_lump();
            std::fs::write(dir.join(format!("{}.lmp", self.name)), lump).unwrap();
        }
    }

    /// Plays the demo and compares it with the C game's trace. `look` is
    /// given the game after each tic, to check that what the party is
    /// for did happen.
    ///
    /// With `RUSTDOOM_TRACES` set to the directory that
    /// `traces/record.sh` wrote to, it compares every tic with the whole
    /// trace there, and prints the sums of that.
    pub fn check(&self, mut look: impl FnMut(&Game)) {
        self.write_out();
        let theirs = std::env::var_os("RUSTDOOM_TRACES").map(|dir| {
            let file = std::path::Path::new(&dir).join(format!("{}.txt", self.name));
            std::fs::read_to_string(&file).unwrap()
        });
        let theirs: Option<Vec<&str>> = theirs.as_ref().map(|trace| trace.lines().collect());

        let mut wad = Wad::new();
        wad.add_wad(self.wad_bytes(), "the changed doom1.wad")
            .unwrap();
        let data = RenderData::new(&wad).unwrap();
        let pictures = Pictures {
            wad: &wad,
            data: &data,
        };
        let mut game = Game::new(GameMode::Shareware);
        game.singledemo = true;
        game.defered_play_demo(self.demo_lump());

        let idle = [TicCmd::default(); MAXPLAYERS];
        let mut trace = Vec::new();
        while !game.quit {
            let gametic = game.gametic;
            game.ticker(&wad, &pictures, &idle).unwrap();
            if game.state == GameState::Level && game.demoplayback {
                let line = game.world.as_ref().unwrap().trace_line(gametic);
                if let Some(theirs) = &theirs {
                    assert_eq!(line, theirs[trace.len()], "{}", self.name);
                }
                trace.push(line);
                look(&game);
            }
        }
        if let Some(theirs) = &theirs {
            assert_eq!(trace.len(), theirs.len(), "{}", self.name);
            println!("{}: {:#010x?}", self.name, sums(theirs));
        } else if std::env::var_os("RUSTDOOM_SCENARIO_OUT").is_none() {
            let trace: Vec<&str> = trace.iter().map(String::as_str).collect();
            assert_eq!(sums(&trace), self.sums, "{}: sums", self.name);
        }
    }
}

/// FNV-1a of the lines of the trace, up to every ten seconds and then
/// up to the end.
fn sums(trace: &[&str]) -> Vec<u32> {
    let mut hash: u32 = 2166136261;
    let mut sums = Vec::new();
    for ten_seconds in trace.chunks(350) {
        for byte in ten_seconds
            .iter()
            .flat_map(|line| line.bytes().chain([b'\n']))
        {
            hash = (hash ^ byte as u32).wrapping_mul(16777619);
        }
        sums.push(hash);
    }
    sums
}
