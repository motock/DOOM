//! Plays the shareware demos with their sounds and compares, after
//! every tic, the sound channels, the mixer's channels and the samples
//! that come out with the C game's.
//!
//! `traces/record.sh` writes the C game's side with `traces/sound.c`,
//! which opens no device: after each tic it mixes the 315 pairs of
//! samples of a tic by hand. A line has the number of the next tic,
//! for each channel of `s_sound.c` the sound and its handle, for each
//! of `i_sound.c` the sound, handle, left and right volume, step,
//! samples left and the tic it was started, and FNV-1a of the samples.
//! `tests/demos/mix*.txt` hold the first 200 lines.

mod common;

use std::fmt::Write;

use common::shareware_wad;
use rustdoom::game::Game;
use rustdoom::play::player::TicCmd;
use rustdoom::play::GameMode;
use rustdoom::rdata::{Pictures, RenderData};
use rustdoom::sounds::channels::Channels;
use rustdoom::sounds::mixer::{Mixer, SAMPLERATE};

/// Left and right samples of a tic.
const TICSAMPLES: usize = 2 * SAMPLERATE as usize / 35;

struct Expected {
    lump: &'static str,
    /// `snd_channels`
    channels: usize,
    /// The volume from the tic given on.
    volumes: &'static [(i32, i32)],
    start: &'static str,
    tics: usize,
    /// FNV-1a of all the lines, each with its line end.
    hash: u32,
}

fn fnv(hash: u32, bytes: impl Iterator<Item = u8>) -> u32 {
    bytes.fold(hash, |hash, byte| {
        (hash ^ byte as u32).wrapping_mul(16777619)
    })
}

/// The line `T_UpdateSounds` writes.
fn line(gametic: i32, channels: &Channels, mixer: &mut Mixer) -> String {
    let mut line = gametic.to_string();
    for channel in channels.channels() {
        match channel {
            Some(c) => write!(line, " {}:{}", c.sfx, c.handle).unwrap(),
            None => line += " -",
        }
    }
    line += " |";
    for playing in mixer.playing() {
        match playing {
            Some(p) => write!(
                line,
                " {}:{}:{}:{}:{}:{}:{}",
                p.id, p.handle, p.leftvol, p.rightvol, p.step, p.left, p.start
            )
            .unwrap(),
            None => line += " -",
        }
    }
    let mut buffer = [0; TICSAMPLES];
    mixer.mix(&mut buffer);
    let samples = buffer.iter().flat_map(|sample| sample.to_le_bytes());
    write!(line, " {:08x}", fnv(2166136261, samples)).unwrap();
    line
}

fn check(expected: &Expected) {
    let wad = shareware_wad();
    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };
    let mut game = Game::new(GameMode::Shareware);
    game.singledemo = true;
    let (_, mut volume) = expected.volumes[0];
    game.set_sfx_volume(volume);
    game.defered_play_demo(wad.lump_by_name(expected.lump).unwrap().to_vec());

    let mut mixer = Mixer::new(&wad, SAMPLERATE).unwrap();
    let mut channels = Channels::new(expected.channels);
    let mut theirs = expected.start.lines();
    let mut hash = 2166136261;
    let mut tics = 0;
    loop {
        let gametic = game.gametic;
        if let Some(&(_, to)) = expected.volumes.iter().find(|(tic, _)| *tic == gametic) {
            volume = to;
            game.set_sfx_volume(volume);
        }
        game.sounds.clear();
        game.ticker(&wad, &pictures, &[TicCmd::default(); 4])
            .unwrap();
        if game.quit {
            break;
        }
        for event in &game.sounds {
            channels.event(event, &mut mixer, gametic);
        }
        channels.update(game.world.as_ref(), volume, &mut mixer);

        let ours = line(game.gametic, &channels, &mut mixer);
        if let Some(theirs) = theirs.next() {
            assert_eq!(ours, theirs);
        }
        hash = fnv(hash, ours.bytes().chain(*b"\n"));
        tics += 1;
    }
    assert_eq!(theirs.next(), None);
    assert_eq!(tics, expected.tics);
    assert_eq!(hash, expected.hash, "{:08x}", hash);
}

#[test]
fn demo1_sounds_as_in_the_c_game() {
    check(&Expected {
        lump: "DEMO1",
        channels: 3,
        volumes: &[(0, 8)],
        start: include_str!("demos/mix1.txt"),
        tics: 5026,
        hash: 0x0f2f9906,
    });
}

#[test]
fn demo2_sounds_as_in_the_c_game() {
    check(&Expected {
        lump: "DEMO2",
        channels: 3,
        volumes: &[(0, 8)],
        start: include_str!("demos/mix2.txt"),
        tics: 3836,
        hash: 0xece4a209,
    });
}

#[test]
fn demo3_sounds_as_in_the_c_game() {
    check(&Expected {
        lump: "DEMO3",
        channels: 3,
        volumes: &[(0, 8)],
        start: include_str!("demos/mix3.txt"),
        tics: 2134,
        hash: 0xd67dd8d9,
    });
}

/// Sixteen channels for the eight of the mixer, which are all in use
/// in 173 of the tics, and the volume changed while sounds play.
#[test]
fn a_loud_crowd_sounds_as_in_the_c_game() {
    check(&Expected {
        lump: "DEMO1",
        channels: 16,
        volumes: &[(0, 15), (500, 4), (900, 0), (1300, 15)],
        start: include_str!("demos/mixloud.txt"),
        tics: 5026,
        hash: 0x16bce62b,
    });
}
