//! The whole way of a sound, from the game to the samples: what comes
//! out of the mixer is what `tests/channels.rs` checks piece by piece.

mod common;

use std::sync::{Arc, Mutex};

use common::shareware_wad;
use rustdoom::doom::Doom;
use rustdoom::music::{MusicPlayer, NullMusic};
use rustdoom::play::GameMode;
use rustdoom::sounds::mixer::{Mixer, SAMPLERATE};
use rustdoom::sounds::player::{lock, SoundPlayer};

#[test]
fn a_demo_is_heard_as_in_the_c_game() {
    let wad = shareware_wad();
    let mut doom = Doom::new(&wad, GameMode::Shareware).unwrap();
    doom.play_demo("DEMO1").unwrap();
    let mixer = Arc::new(Mutex::new(Mixer::new(&wad, SAMPLERATE).unwrap()));
    let music = MusicPlayer::new(Box::new(NullMusic), 8);
    let mut player = SoundPlayer::new(mixer.clone(), 3, music);

    // The last field of a line is FNV-1a of the samples of its tic.
    for theirs in include_str!("demos/mix1.txt").lines() {
        doom.tick().unwrap();
        player.tick(&doom).unwrap();
        player.update(&doom);
        let mut buffer = [0i16; 630];
        lock(&mixer).mix(&mut buffer);
        let hash = buffer
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .fold(2166136261u32, |hash, byte| {
                (hash ^ byte as u32).wrapping_mul(16777619)
            });
        assert_eq!(
            format!("{hash:08x}"),
            theirs.rsplit(' ').next().unwrap(),
            "tic {}",
            doom.game.gametic
        );
    }
}

#[test]
fn the_mixer_can_be_locked_after_a_thread_died_with_it() {
    let wad = shareware_wad();
    let mixer = Arc::new(Mutex::new(Mixer::new(&wad, SAMPLERATE).unwrap()));
    let held = mixer.clone();
    let died = std::thread::spawn(move || {
        let _held = held.lock().unwrap();
        panic!("on purpose");
    });
    assert!(died.join().is_err());
    assert_eq!(lock(&mixer).playing().flatten().count(), 0);
}
