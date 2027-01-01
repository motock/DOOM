//! Works the heads-up display through a demo and compares it, tic by
//! tic, with the C game.
//!
//! linuxdoom-1.10 played DEMO1 under a debugger. The demo's player
//! picks things up, which gives messages. At the tics listed in
//! `KEYS` keys were pressed or let go, through `G_Responder`: the last
//! message is called back, the map is brought up (which shows the
//! name of the level) and gives messages of its own, cheat codes give
//! more, and lines of chat are typed, sent, given up and rubbed out.
//! For the chat keys the game was told, for as long as the key took,
//! that it was a network game.
//!
//! Before every other tic the state of the display was noted, and up
//! to the 2,000th tic `HU_Erase` and `HU_Drawer` were called as well,
//! on a screen that is not cleared in between, with the view made
//! small so that there is a border to rub text out of. The border's
//! picture was all of colour 7, and the top lines of the view were
//! blanked each time, as drawing the view would do.
//! `tests/demos/hud1.txt` has a line for each tic: the tic, whether a
//! message shows, the tics it has left, its length, whether chat is
//! being typed, and FNV-1a of the 168 lines of screen above the
//! status bar (`-` where nothing was drawn).
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::game::{Event, Game, GameState};
use rustdoom::hud::View;
use rustdoom::play::player::TicCmd;
use rustdoom::play::GameMode;
use rustdoom::rdata::{Pictures, RenderData};

/// Tic, whether the key goes down, the key, and whether the game was
/// told it was a network game meanwhile.
const KEYS: [(i32, bool, usize, bool); 235] = [
    (100, true, 13, false),
    (500, true, 9, false),
    (520, true, 102, false),
    (540, true, 102, false),
    (560, true, 103, false),
    (580, true, 109, false),
    (700, true, 9, false),
    (800, true, 13, false),
    (900, true, 105, false),
    (900, true, 100, false),
    (900, true, 98, false),
    (900, true, 101, false),
    (900, true, 104, false),
    (900, true, 111, false),
    (900, true, 108, false),
    (900, true, 100, false),
    (900, true, 97, false),
    (950, true, 105, false),
    (950, true, 100, false),
    (950, true, 98, false),
    (950, true, 101, false),
    (950, true, 104, false),
    (950, true, 111, false),
    (950, true, 108, false),
    (950, true, 100, false),
    (1000, true, 116, true),
    (1000, true, 104, true),
    (1000, true, 101, true),
    (1000, true, 108, true),
    (1000, true, 108, true),
    (1000, true, 111, true),
    (1000, true, 32, true),
    (1000, true, 182, true),
    (1000, true, 49, true),
    (1000, true, 47, true),
    (1000, false, 182, true),
    (1000, true, 127, true),
    (1000, true, 50, true),
    (1000, true, 61, true),
    (1040, true, 13, true),
    (1100, true, 116, true),
    (1100, true, 120, true),
    (1120, true, 27, true),
    (1200, true, 116, true),
    (1200, true, 116, true),
    (1200, true, 104, true),
    (1200, true, 101, true),
    (1200, true, 32, true),
    (1200, true, 113, true),
    (1200, true, 117, true),
    (1200, true, 105, true),
    (1200, true, 99, true),
    (1200, true, 107, true),
    (1200, true, 32, true),
    (1200, true, 98, true),
    (1200, true, 114, true),
    (1200, true, 111, true),
    (1200, true, 119, true),
    (1200, true, 110, true),
    (1200, true, 32, true),
    (1200, true, 102, true),
    (1200, true, 111, true),
    (1200, true, 120, true),
    (1200, true, 32, true),
    (1200, true, 106, true),
    (1200, true, 117, true),
    (1200, true, 109, true),
    (1200, true, 112, true),
    (1200, true, 115, true),
    (1200, true, 32, true),
    (1200, true, 111, true),
    (1200, true, 118, true),
    (1200, true, 101, true),
    (1200, true, 114, true),
    (1200, true, 32, true),
    (1200, true, 116, true),
    (1200, true, 104, true),
    (1200, true, 101, true),
    (1200, true, 32, true),
    (1200, true, 108, true),
    (1200, true, 97, true),
    (1200, true, 122, true),
    (1200, true, 121, true),
    (1200, true, 32, true),
    (1200, true, 100, true),
    (1200, true, 111, true),
    (1200, true, 103, true),
    (1200, true, 32, true),
    (1200, true, 48, true),
    (1200, true, 49, true),
    (1200, true, 50, true),
    (1200, true, 51, true),
    (1200, true, 52, true),
    (1200, true, 53, true),
    (1200, true, 54, true),
    (1200, true, 55, true),
    (1200, true, 56, true),
    (1200, true, 57, true),
    (1200, true, 32, true),
    (1200, true, 116, true),
    (1200, true, 104, true),
    (1200, true, 101, true),
    (1200, true, 32, true),
    (1200, true, 113, true),
    (1200, true, 117, true),
    (1200, true, 105, true),
    (1200, true, 99, true),
    (1200, true, 107, true),
    (1200, true, 32, true),
    (1200, true, 98, true),
    (1200, true, 114, true),
    (1200, true, 111, true),
    (1200, true, 119, true),
    (1200, true, 110, true),
    (1200, true, 32, true),
    (1200, true, 102, true),
    (1200, true, 111, true),
    (1200, true, 120, true),
    (1200, true, 32, true),
    (1200, true, 106, true),
    (1200, true, 117, true),
    (1200, true, 109, true),
    (1200, true, 112, true),
    (1200, true, 115, true),
    (1200, true, 32, true),
    (1200, true, 111, true),
    (1200, true, 118, true),
    (1200, true, 101, true),
    (1200, true, 114, true),
    (1200, true, 32, true),
    (1200, true, 116, true),
    (1200, true, 104, true),
    (1200, true, 101, true),
    (1200, true, 32, true),
    (1200, true, 108, true),
    (1200, true, 97, true),
    (1200, true, 122, true),
    (1200, true, 121, true),
    (1200, true, 32, true),
    (1200, true, 100, true),
    (1200, true, 111, true),
    (1200, true, 103, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1210, true, 127, true),
    (1230, true, 13, true),
    (1300, true, 9, false),
    (1400, true, 9, false),
];

#[test]
fn the_heads_up_display_is_drawn_as_in_the_c_game() {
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
    let background = vec![7u8; 320 * 200];
    let view = View::new(16, 12, 288, 144);
    let mut ours = Vec::new();
    while !game.quit {
        let gametic = game.gametic;
        let mut pressed = false;
        for &(_, down, key, net) in KEYS.iter().filter(|(tic, ..)| *tic == gametic) {
            game.netgame = net;
            game.responder(if down {
                Event::KeyDown(key)
            } else {
                Event::KeyUp(key)
            });
            game.netgame = false;
            pressed = true;
        }
        if !pressed && game.state == GameState::Level && gametic >= 1 {
            let hash = if gametic <= 2000 {
                for y in 12..20 {
                    screen[y * 320 + 16..y * 320 + 304].fill(0);
                }
                let map = game.automap.active;
                game.hud.erase(&mut screen, &background, view, map);
                game.hud.drawer(&wad, &mut screen, map).unwrap();
                let mut hash: u32 = 2166136261;
                for &byte in &screen[..320 * 168] {
                    hash = (hash ^ byte as u32).wrapping_mul(16777619);
                }
                format!("{hash:08x}")
            } else {
                "-".to_string()
            };
            ours.push(format!("{gametic} {} {hash}", game.hud.state()));
        }

        // As the C game's loop does each tic, also while a demo plays:
        // this takes a chat character out of the queue.
        game.build_ticcmd();
        game.ticker(&wad, &pictures, &idle).unwrap();
    }

    let theirs: Vec<&str> = include_str!("demos/hud1.txt").lines().collect();
    for (ours, theirs) in ours.iter().zip(&theirs) {
        assert_eq!(ours, theirs);
    }
    assert_eq!(ours.len(), theirs.len());
}
