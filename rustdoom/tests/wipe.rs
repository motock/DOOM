//! Melts one screen into the next and compares the frames with the C
//! game's.
//!
//! linuxdoom-1.10 ran `-timedemo demo1` under a debugger for 1,100
//! tics, drawing every frame, with its sounds switched off (see
//! `tests/doom.rs`). It melts from the title to the level with the
//! first frame; at tics 300 and 1000 `wipegamestate` was set to -1,
//! which forces a melt, and for the second of those the menu was up
//! (Escape at tic 995, and again at 1010). Every frame given to
//! `I_FinishUpdate` was taken from `screens[0]`. `tests/demos/wipe1.txt`
//! has a line for each: the tic, the tics the melt was moved on by (0
//! for a frame of the game itself) and FNV-1a of the frame.
//!
//! The melt takes 320 random numbers from the ones that also pick the
//! status bar's face, so the frames after it show that they were taken
//! alike.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::doom::Doom;
use rustdoom::game::Event;
use rustdoom::play::GameMode;

fn fnv(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 2166136261;
    for &byte in bytes {
        hash = (hash ^ byte as u32).wrapping_mul(16777619);
    }
    hash
}

#[test]
fn screens_melt_as_in_the_c_game() {
    let Some(wad) = shareware_wad() else { return };
    let mut doom = Doom::new(&wad, GameMode::Shareware).unwrap();
    // The C game's sounds were cut out when it was recorded.
    doom.game.set_sound_starts(false);
    doom.play_demo("DEMO1").unwrap();

    let mut theirs = include_str!("demos/wipe1.txt").lines().map(|line| {
        let fields: Vec<&str> = line.split(' ').collect();
        let tic: i32 = fields[0].parse().unwrap();
        let ticks: i32 = fields[1].parse().unwrap();
        (tic, ticks, fields[2])
    });
    let mut melted = 0;
    while doom.game.gametic < 1100 {
        if matches!(doom.game.gametic, 995 | 1010) {
            doom.post_event(Event::KeyDown(27));
        }
        doom.tick().unwrap();
        let gametic = doom.game.gametic;
        if matches!(gametic, 300 | 1000) {
            doom.wipegamestate = None;
        }
        doom.display().unwrap();

        if doom.wiping() {
            while doom.wiping() {
                let (tic, ticks, hash) = theirs.next().expect("a frame too many");
                assert_eq!(tic, gametic);
                assert!(ticks > 0, "no melt at tic {gametic} in the C game");
                doom.wipe(ticks).unwrap();
                let ours = format!("{:08x}", fnv(&doom.screen));
                assert_eq!(ours, hash, "melting at tic {gametic}");
                melted += 1;
            }
        } else {
            let (tic, ticks, hash) = theirs.next().expect("a frame too many");
            assert_eq!((tic, ticks), (gametic, 0));
            // Frame 232 is one of those that differ: see `tests/doom.rs`.
            if gametic != 232 {
                assert_eq!(format!("{:08x}", fnv(&doom.screen)), hash, "tic {gametic}");
            }
        }
    }
    assert!(theirs.next().is_none());
    assert_eq!(melted, 118);
}
