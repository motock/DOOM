//! Works the automap through a demo and compares it, tic by tic, with
//! the C game.
//!
//! linuxdoom-1.10 played DEMO1 under a debugger. At the tics listed in
//! `KEYS` a key was pressed or let go, through `G_Responder`: the map
//! is brought up and taken away, zoomed all the way in and out, moved
//! about, marked, given its grid, told to show everything, and the
//! player is given the map of the whole level. Before every other tic
//! the state of the map was noted, and up to the 1,500th tic the map
//! was drawn as well. `tests/demos/automap1.txt` has a line for each:
//! the tic, whether the map is up, where its corner is on the level,
//! its scale, the state of its cheat code, whether it follows the
//! player, and FNV-1a of the 168 lines of screen it draws on (`-`
//! where it was not drawn).
//!
//! The demo's player dies with the map up, near the end, and the map
//! goes away by itself.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::game::{Event, Game, GameState};
use rustdoom::play::player::TicCmd;
use rustdoom::play::GameMode;
use rustdoom::rdata::{Pictures, RenderData};

/// Tic, whether the key goes down, and the key.
const KEYS: [(i32, bool, usize); 52] = [
    (300, true, 9),
    (320, true, 103),
    (340, true, 61),
    (370, false, 61),
    (380, true, 102),
    (390, true, 174),
    (420, false, 174),
    (425, true, 173),
    (450, false, 173),
    (455, true, 109),
    (460, true, 172),
    (500, false, 172),
    (505, true, 109),
    (510, true, 45),
    (600, false, 45),
    (610, true, 48),
    (640, true, 48),
    (650, true, 102),
    (660, true, 105),
    (660, true, 100),
    (660, true, 100),
    (660, true, 116),
    (700, true, 105),
    (700, true, 100),
    (700, true, 100),
    (700, true, 116),
    (730, true, 109),
    (760, true, 99),
    (800, true, 9),
    (850, true, 9),
    (900, true, 105),
    (900, true, 100),
    (900, true, 100),
    (900, true, 116),
    (920, true, 103),
    (1000, true, 105),
    (1000, true, 100),
    (1000, true, 98),
    (1000, true, 101),
    (1000, true, 104),
    (1000, true, 111),
    (1000, true, 108),
    (1000, true, 100),
    (1000, true, 97),
    (1050, true, 61),
    (1200, false, 61),
    (1210, true, 102),
    (1215, true, 175),
    (1290, false, 175),
    (1300, true, 45),
    (1340, false, 45),
    (1350, true, 102),
];

#[test]
fn the_map_is_drawn_as_in_the_c_game() {
    let Some(wad) = shareware_wad() else { return };
    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };

    let mut game = Game::new(GameMode::Shareware);
    game.singledemo = true;
    game.defered_play_demo(wad.lump_by_name("DEMO1").unwrap().to_vec());

    let idle = [TicCmd::default(); 4];
    let mut screen = vec![0u8; 320 * 200];
    let mut ours = Vec::new();
    while !game.quit {
        let gametic = game.gametic;
        let mut pressed = false;
        for &(_, down, key) in KEYS.iter().filter(|(tic, _, _)| *tic == gametic) {
            game.responder(if down {
                Event::KeyDown(key)
            } else {
                Event::KeyUp(key)
            });
            pressed = true;
        }
        if !pressed && game.state == GameState::Level && gametic >= 1 {
            let hash = if game.automap.active && gametic <= 1500 {
                game.automap.drawer(&wad, &game, &mut screen).unwrap();
                let mut hash: u32 = 2166136261;
                for &byte in &screen[..320 * 168] {
                    hash = (hash ^ byte as u32).wrapping_mul(16777619);
                }
                format!("{hash:08x}")
            } else {
                "-".to_string()
            };
            ours.push(format!("{gametic} {} {hash}", game.automap.state()));
        }

        game.ticker(&wad, &pictures, &idle).unwrap();
    }

    let theirs: Vec<&str> = include_str!("demos/automap1.txt").lines().collect();
    for (ours, theirs) in ours.iter().zip(&theirs) {
        assert_eq!(ours, theirs);
    }
    assert_eq!(ours.len(), theirs.len());
}
