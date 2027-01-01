//! Draws the status bar through a demo with cheat codes typed into
//! it, and compares every tic with the C game.
//!
//! linuxdoom-1.10 played DEMO1 under a debugger with `-trace` (see
//! `tests/demo.rs`). At the tics listed in `CHEATS` the keys of a
//! cheat code were handed to `ST_Responder`. Before every other tic up
//! to the 2,500th, `ST_Drawer` was called to draw what had changed.
//! `tests/demos/stbar1.txt` has a line for each of those: the tic, the
//! palette the bar asked for, the number of the face it showed, and
//! FNV-1a of the 32 lines of the screen that the bar takes up.
//!
//! The codes give weapons, keys, armour and powers, so the numbers,
//! the key boxes, the weapon numbers, the faces and the colouring of
//! the screen all come by, and the demo's player, hurt no more, goes
//! another way than in the plain demo: the trace of all 5,026 tics is
//! compared as well.
//!
//! The C game's sounds were switched off for this: starting one takes
//! a number from the same random numbers that pick the face, and
//! sound is not written here yet.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::game::{Event, Game, GameState};
use rustdoom::play::player::TicCmd;
use rustdoom::play::GameMode;
use rustdoom::rdata::{Pictures, RenderData};
use rustdoom::status_bar::ST_Y;

const CHEATS: [(i32, &str); 14] = [
    (400, "idkfa"),
    (600, "iddqd"),
    (800, "idbeholdr"),
    (1000, "idbeholds"),
    (1200, "idchoppers"),
    (1400, "iddqd"),
    (1500, "idbeholdv"),
    (1600, "idfa"),
    (1700, "idspispopd"),
    (1800, "idbeholdi"),
    (1900, "idmus13"),
    (2000, "idbehold"),
    (2100, "idmypos"),
    (2200, "idspispopd"),
];

/// The number of lines in the C game's trace, FNV-1a of it as text,
/// and its last line.
const LINES: usize = 5026;
const HASH: u32 = 0xf267a3e4;
const LAST: &str =
    "5025 129 8 215 a249ef30 -18779146 -31604829 0 536870912 14778 21055 0 100 0 0 0 0";

#[test]
fn the_status_bar_is_drawn_as_in_the_c_game() {
    let Some(wad) = shareware_wad() else { return };
    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };

    let mut game = Game::new(GameMode::Shareware);
    // The C game's sounds were cut out when it was recorded.
    game.set_sound_starts(false);
    game.singledemo = true;
    game.defered_play_demo(wad.lump_by_name("DEMO1").unwrap().to_vec());

    let idle = [TicCmd::default(); 4];
    let mut screen = vec![0u8; 320 * 200];
    let mut bars = Vec::new();
    let mut trace = Vec::new();
    while !game.quit {
        let gametic = game.gametic;
        let cheat = CHEATS.iter().find(|(tic, _)| *tic == gametic);
        if let Some((_, keys)) = cheat {
            for key in keys.bytes() {
                game.responder(Event::KeyDown(key as usize));
            }
        } else if game.state == GameState::Level && (1..=2500).contains(&gametic) {
            let world = game.world.as_ref().unwrap();
            let plyr = &world.players[0];
            game.status_bar
                .drawer(&wad, plyr, &mut screen, false, false, false)
                .unwrap();
            let mut hash: u32 = 2166136261;
            for &byte in &screen[ST_Y as usize * 320..] {
                hash = (hash ^ byte as u32).wrapping_mul(16777619);
            }
            bars.push(format!(
                "{gametic} {} {} {hash:08x}",
                game.status_bar.palette,
                game.status_bar.face()
            ));
        }

        game.ticker(&wad, &pictures, &idle).unwrap();

        if game.state == GameState::Level && game.demoplayback {
            trace.push(game.world.as_ref().unwrap().trace_line(gametic));
        }
    }

    assert_eq!(game.unported, [] as [&str; 0]);

    let theirs: Vec<&str> = include_str!("demos/stbar1.txt").lines().collect();
    for (ours, theirs) in bars.iter().zip(&theirs) {
        assert_eq!(ours, theirs);
    }
    assert_eq!(bars.len(), theirs.len());

    // The music code did nothing, here as there: the code before it
    // ended in an "i", which its own first "i" was then taken to
    // follow wrongly.
    assert_eq!(game.status_bar.music, None);

    assert_eq!(trace.len(), LINES);
    assert_eq!(trace.last().map(String::as_str), Some(LAST));
    let mut hash: u32 = 2166136261;
    for line in &trace {
        for byte in line.bytes().chain([b'\n']) {
            hash = (hash ^ byte as u32).wrapping_mul(16777619);
        }
    }
    assert_eq!(hash, HASH, "hash of the whole trace");
}
