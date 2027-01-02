//! Plays against the C game over UDP on this computer, and compares
//! what both had in every tic.
//!
//! The C game is built first, and the tests are left out unless asked
//! for, since they take as long as the games do:
//!
//!     traces/cgame.sh /tmp/cgame
//!     cd rustdoom
//!     DOOM_C_GAME=/tmp/cgame/doom cargo test --test net_interop -- \
//!         --ignored --test-threads 1
//!
//! Each game has an end set for it, after which the test fails: a
//! computer that gives its player no time at all for so long fails too.

mod common;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use common::{shareware_path, shareware_wad};
use rustdoom::doom::Doom;
use rustdoom::game::{Event, KEY_LEFTARROW, KEY_RCTRL, KEY_RIGHTARROW, KEY_UPARROW};
use rustdoom::net::game::{NetGame, Table};
use rustdoom::net::setup::{Arbitration, NetStart};
use rustdoom::net::udp::{address, Udp};
use rustdoom::play::{GameMode, Skill};

/// How many tics are compared.
const TICS: usize = 350;
/// The C game goes on for two seconds more, and ends by itself.
const C_TICS: usize = TICS + 70;
/// How long all of a game may take.
const PATIENCE: Duration = Duration::from_secs(60);

const KEYS: [usize; 5] = [
    KEY_UPARROW,
    KEY_RCTRL,
    b' ' as usize,
    KEY_LEFTARROW,
    KEY_RIGHTARROW,
];

/// The C game, which is ended with the test if it has not ended.
struct CGame {
    child: Child,
    dir: PathBuf,
}

impl Drop for CGame {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl CGame {
    fn start(name: &str, options: &[&str]) -> CGame {
        let game = std::env::var_os("DOOM_C_GAME").expect("DOOM_C_GAME names the C game");
        let dir = std::env::temp_dir().join(format!("rustdoom-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = std::fs::File::create(dir.join("log")).unwrap();
        let child = Command::new(Path::new(&game))
            .current_dir(&dir)
            .env("HOME", &dir)
            .env("DOOMWADDIR", shareware_path().parent().unwrap())
            .env("SDL_VIDEODRIVER", "dummy")
            .args(["-nosound", "-script", "duel", "-trace", "trace"])
            .args(["-tics", &C_TICS.to_string()])
            .args(options)
            .stdin(Stdio::null())
            .stderr(log.try_clone().unwrap())
            .stdout(log)
            .spawn()
            .unwrap();
        CGame { child, dir }
    }

    fn read(&self, file: &str) -> String {
        std::fs::read_to_string(self.dir.join(file)).unwrap_or_default()
    }
}

/// Plays as the player `table` says with the C game as the other one.
fn play(name: &str, table: Table, mut start: NetStart, options: &[&str]) {
    // A port that is free now is for the C game.
    let theirs = Udp::open(0, vec![]).unwrap().port().unwrap();
    let other = address(&format!("127.0.0.1:{theirs}")).unwrap();
    let udp = Udp::open(0, vec![other]).unwrap();
    let ours = format!("127.0.0.1:{}", udp.port().unwrap());
    let number = (2 - table.consoleplayer).to_string();
    let theirs = theirs.to_string();
    let mut c = CGame::start(
        name,
        &[&["-net", &number, &ours, "-port", &theirs], options].concat(),
    );
    let mut net = NetGame::new(table, udp);

    let wad = shareware_wad();
    let mut doom = Doom::new(&wad, GameMode::Shareware).unwrap();
    let began = Instant::now();
    let in_time = |c: &CGame| {
        let log = c.read("log");
        assert!(began.elapsed() < PATIENCE, "it takes too long: {log}");
    };
    let mut arbitration = Arbitration::new();
    while !arbitration.round(&mut net, &mut start).unwrap() {
        in_time(&c);
        std::thread::sleep(Duration::from_millis(57));
    }
    doom.start_net_game(&table, &start).unwrap();

    let clock = Instant::now();
    let mut trace = Vec::new();
    let mut seed = 1u32;
    let mut keys = 0;
    while c.child.try_wait().unwrap().is_none() {
        in_time(&c);
        let time = (clock.elapsed().as_millis() * 35 / 1000) as i32;
        // Every 8 tics some of the keys go down or up.
        while keys <= time / 8 {
            keys += 1;
            for key in KEYS {
                seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
                doom.post_event(if seed >> 16 & 1 == 0 {
                    Event::KeyDown(key)
                } else {
                    Event::KeyUp(key)
                });
            }
        }
        let mut traced = common::wires::Traced(&mut doom, &mut trace);
        net.try_run_tics(time, &mut traced).unwrap();
        std::thread::sleep(Duration::from_millis(1));
    }

    let c_trace = c.read("trace");
    let c_trace: Vec<&str> = c_trace.lines().take(TICS).collect();
    assert_eq!(c_trace.len(), TICS, "the C game: {}", c.read("log"));
    for (ours, theirs) in trace.iter().zip(&c_trace) {
        assert_eq!(ours, theirs);
    }
    assert!(trace.len() >= TICS);
}

const E1M1: NetStart = NetStart {
    skill: Skill::Hard,
    episode: 1,
    map: 1,
    deathmatch: 1,
    nomonsters: false,
    respawn: false,
};

#[test]
#[ignore = "needs the C game: see above"]
fn the_first_player_with_the_c_game_as_the_second() {
    let table = Table {
        consoleplayer: 0,
        numnodes: 2,
        ticdup: 1,
        extratics: false,
    };
    // The C game is told the map and the rules.
    play("second", table, E1M1, &[]);
}

#[test]
#[ignore = "needs the C game: see above"]
fn the_second_player_with_the_c_game_as_the_first() {
    let table = Table {
        consoleplayer: 1,
        numnodes: 2,
        ticdup: 2,
        extratics: true,
    };
    let options = ["-dup", "2", "-extratic", "-skill", "4", "-warp", "1", "3"];
    // This is told the map and the rules.
    play("first", table, E1M1, &options);
}
