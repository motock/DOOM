//! Compares the sounds started in the three demos with the C game's.
//!
//! linuxdoom-1.10 ran `-timedemo demoN -nodraw` under a debugger,
//! which wrote a line for each sound that `S_StartSoundAtVolume` went
//! on to play: the tic, the number of the sound, how loud it is, from
//! which side it comes and its pitch. Sounds that can not be heard
//! from where the player stands are not in the list, and the pitch
//! comes from the random numbers that do not affect play, so the
//! lists show that every sound is started in the same place, in the
//! same order.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::game::Game;
use rustdoom::play::player::TicCmd;
use rustdoom::play::sound::SoundEvent;
use rustdoom::play::GameMode;
use rustdoom::rdata::{Pictures, RenderData};

fn sounds_of(demo: &str, theirs: &str) {
    let Some(wad) = shareware_wad() else { return };
    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };

    let mut game = Game::new(GameMode::Shareware);
    game.singledemo = true;
    game.defered_play_demo(wad.lump_by_name(demo).unwrap().to_vec());

    let idle = [TicCmd::default(); 4];
    let mut ours = Vec::new();
    while !game.quit {
        let gametic = game.gametic;
        game.ticker(&wad, &pictures, &idle).unwrap();
        for event in game.sounds.drain(..) {
            if let SoundEvent::Start {
                sfx,
                volume,
                sep,
                pitch,
                ..
            } = event
            {
                ours.push(format!("{gametic} {sfx} {volume} {sep} {pitch}"));
            }
        }
    }

    let theirs: Vec<&str> = theirs.lines().collect();
    for (ours, theirs) in ours.iter().zip(&theirs) {
        assert_eq!(ours, theirs, "{demo}");
    }
    assert_eq!(ours.len(), theirs.len(), "{demo}");
}

#[test]
fn demo1_sounds_as_in_the_c_game() {
    sounds_of("DEMO1", include_str!("demos/sound1.txt"));
}

#[test]
fn demo2_sounds_as_in_the_c_game() {
    sounds_of("DEMO2", include_str!("demos/sound2.txt"));
}

#[test]
fn demo3_sounds_as_in_the_c_game() {
    sounds_of("DEMO3", include_str!("demos/sound3.txt"));
}
