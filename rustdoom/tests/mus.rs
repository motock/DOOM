//! Turns every song of the shareware WAD into a MIDI file and compares
//! it with what `I_MusToMidi` of the C game makes of it.
//!
//! `traces/midi.sh` writes `tests/demos/midi.txt`: for each song its
//! lump, and the length and FNV-1a of the MIDI file.

mod common;

use common::shareware_wad;
use rustdoom::music::mus::mus_to_midi;

#[test]
fn every_song_is_turned_into_the_c_games_midi_file() {
    let wad = shareware_wad();
    let theirs: Vec<&str> = include_str!("demos/midi.txt").lines().collect();
    assert_eq!(theirs.len(), 13);
    for theirs in theirs {
        let name = theirs.split(' ').next().unwrap();
        let midi = mus_to_midi(wad.lump_by_name(name).unwrap()).unwrap();
        let hash = midi.iter().fold(2166136261u32, |hash, &byte| {
            (hash ^ byte as u32).wrapping_mul(16777619)
        });
        assert_eq!(format!("{name} {} {hash:08x}", midi.len()), theirs);
    }
}

#[test]
fn a_song_cut_short_anywhere_is_refused() {
    let wad = shareware_wad();
    let song = wad.lump_by_name("D_INTROA").unwrap();
    for length in 0..song.len() {
        assert!(mus_to_midi(&song[..length]).is_err(), "{length} bytes");
    }
}

#[test]
fn what_is_not_a_song_is_refused() {
    assert!(mus_to_midi(b"MThd\0\0\0\x06\0\0\0\x01\0\x60 and so on").is_err());
}

/// The original reads on past the end of a damaged song.
#[test]
fn a_damaged_song_does_no_harm() {
    let wad = shareware_wad();
    let good = wad.lump_by_name("D_INTROA").unwrap();
    let mut random: u32 = 1;
    for _ in 0..20_000 {
        let mut song = good.to_vec();
        for _ in 0..4 {
            random = random.wrapping_mul(1664525).wrapping_add(1013904223);
            let at = (random >> 8) as usize % song.len();
            song[at] = random as u8;
        }
        // An error or not, but no panic.
        let _ = mus_to_midi(&song);
    }
}
