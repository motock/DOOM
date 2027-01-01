//! Takes a picture of the screen in the middle of DEMO1 and compares
//! the file with the C game's, which `traces/record.sh` has it take at
//! the same tic (`-script shot`).

mod common;

use std::path::PathBuf;

use common::shareware_wad;
use rustdoom::doom::Doom;
use rustdoom::play::GameMode;
use rustdoom::video::pcx::pcx_file;
use rustdoom::wad::Wad;

/// The length and FNV-1a of the C game's `shot.pcx`.
const LENGTH: usize = 65263;
const HASH: u32 = 0x41e5ecfb;

fn directory(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rustdoom-{name}-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    dir
}

/// Plays DEMO1 and wants a picture at tic 100.
fn shoot(dir: PathBuf, wad: &Wad) -> Doom<'_> {
    let mut doom = Doom::new(wad, GameMode::Shareware).unwrap();
    doom.menu.save_dir = dir;
    doom.play_demo("DEMO1").unwrap();
    while doom.game.gametic <= 100 {
        if doom.game.gametic == 100 {
            doom.game.screen_shot();
        }
        doom.tick().unwrap();
        doom.wipegamestate = Some(doom.game.state);
        doom.display().unwrap();
    }
    doom
}

fn message(doom: &Doom) -> Option<&'static str> {
    doom.game.world.as_ref().unwrap().players[0].message
}

#[test]
fn a_screen_shot_is_the_c_games_file() {
    let wad = shareware_wad();
    let dir = directory("shot");
    let doom = shoot(dir.clone(), &wad);
    let pcx = std::fs::read(dir.join("DOOM00.pcx")).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    let hash = pcx.iter().fold(2166136261u32, |hash, &byte| {
        (hash ^ byte as u32).wrapping_mul(16777619)
    });
    assert_eq!((pcx.len(), hash), (LENGTH, HASH), "{hash:08x}");
    assert!(!doom.quit);
}

#[test]
fn a_screen_shot_takes_the_first_free_number() {
    let wad = shareware_wad();
    let dir = directory("second-shot");
    std::fs::write(dir.join("DOOM00.pcx"), b"first").unwrap();
    shoot(dir.clone(), &wad);
    assert_eq!(std::fs::read(dir.join("DOOM00.pcx")).unwrap(), b"first");
    assert!(dir.join("DOOM01.pcx").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn without_a_free_number_the_game_goes_on_with_a_message() {
    let wad = shareware_wad();
    let dir = directory("no-shot");
    for i in 0..100 {
        std::fs::write(dir.join(format!("DOOM{i:02}.pcx")), b"").unwrap();
    }
    let doom = shoot(dir.clone(), &wad);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(message(&doom), Some("no room for another screen shot!"));
}

#[test]
fn pixels_that_look_like_counts_are_runs_of_one() {
    let pcx = pcx_file(&[0, 0xbf, 0xc0, 0xff], 2, 2, &[7; 768]);
    assert_eq!(pcx[128..135], [0, 0xbf, 0xc1, 0xc0, 0xc1, 0xff, 0x0c]);
    assert_eq!(pcx[135..], [7; 768]);
}
