//! Works the title, the menu and a game with keys and compares what is
//! asked of the player of music with the C game, tic by tic.
//!
//! `traces/record.sh` writes `tests/demos/music.txt` with `-script
//! music` (see `traces/script.c`, which has the same keys): the calls
//! `s_sound.c` makes of `i_music.c`, each with its tic.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::shareware_wad;
use rustdoom::doom::Doom;
use rustdoom::game::{Event, KEY_DOWNARROW, KEY_LEFTARROW, KEY_PAUSE, KEY_RIGHTARROW};
use rustdoom::menu::{KEY_ENTER, KEY_ESCAPE, KEY_F4, KEY_F7};
use rustdoom::music::{MusicBackend, MusicPlayer, Song};
use rustdoom::play::sound::SoundEvent;
use rustdoom::play::GameMode;
use rustdoom::wad::Wad;

/// Writes down what it is asked to do.
#[derive(Clone, Default)]
struct Log(Rc<RefCell<Vec<String>>>);

impl Log {
    fn add(&self, what: String) {
        self.0.borrow_mut().push(what);
    }

    fn take(&self) -> Vec<String> {
        self.0.take()
    }
}

impl MusicBackend for Log {
    fn play(&mut self, song: Song, looping: bool) -> Result<(), String> {
        self.add(song.name[2..].to_lowercase());
        self.add(format!("play {}", looping as i32));
        Ok(())
    }
    fn stop(&mut self) {
        self.add("stop".to_string());
        self.add("unregister".to_string());
    }
    fn pause(&mut self) {
        self.add("pause".to_string());
    }
    fn resume(&mut self) {
        self.add("resume".to_string());
    }
    fn set_volume(&mut self, volume: i32) {
        self.add(format!("volume {volume}"));
    }
}

/// Plays nothing it is given.
struct Broken;

impl MusicBackend for Broken {
    fn play(&mut self, _: Song, _: bool) -> Result<(), String> {
        Err("no".to_string())
    }
    fn stop(&mut self) {}
    fn pause(&mut self) {}
    fn resume(&mut self) {}
    fn set_volume(&mut self, _: i32) {}
}

const KEYS: [(i32, usize); 25] = [
    (300, KEY_F4),
    (305, KEY_DOWNARROW),
    (310, KEY_RIGHTARROW),
    (315, KEY_RIGHTARROW),
    (320, KEY_LEFTARROW),
    (325, KEY_LEFTARROW),
    (330, KEY_LEFTARROW),
    (335, KEY_ESCAPE),
    (400, KEY_ESCAPE),
    (405, KEY_ENTER),
    (410, KEY_ENTER),
    (415, KEY_ENTER),
    (500, KEY_PAUSE),
    (520, KEY_PAUSE),
    (560, KEY_PAUSE),
    (580, KEY_PAUSE),
    (590, KEY_PAUSE),
    (600, KEY_PAUSE),
    (610, KEY_PAUSE),
    (620, KEY_ESCAPE),
    (625, KEY_ENTER),
    (630, KEY_ENTER),
    (635, KEY_ENTER),
    (1300, KEY_F7),
    (1305, b'y' as usize),
];
const TYPED: [(i32, &str); 10] = [
    (540, "idmus13"),
    (550, "idmus13"),
    (570, "idmus15"),
    (720, " "),
    (740, " "),
    (760, " "),
    (780, " "),
    (800, " "),
    (820, " "),
    (1000, "idclev18"),
];

/// The keys pressed in a tic.
fn keys(tic: i32) -> impl Iterator<Item = usize> {
    let pressed = KEYS.iter().filter(move |key| key.0 == tic).map(|key| key.1);
    let typed = TYPED.iter().filter(move |typed| typed.0 == tic);
    pressed.chain(typed.flat_map(|typed| typed.1.bytes().map(usize::from)))
}

#[test]
fn music_is_played_as_in_the_c_game() {
    let wad = shareware_wad();
    let mut doom = Doom::new(&wad, GameMode::Shareware).unwrap();
    let log = Log::default();
    let mut player = MusicPlayer::new(Box::new(log.clone()), 8);

    // `I_InitMusic` comes before the first tic.
    let mut ours: Vec<String> = log.take().iter().map(|what| format!("0 {what}")).collect();
    while doom.game.gametic < 1700 {
        let tic = doom.game.gametic;
        keys(tic - 1).for_each(|key| doom.post_event(Event::KeyDown(key)));
        keys(tic - 2).for_each(|key| doom.post_event(Event::KeyUp(key)));
        if tic == 700 || tic == 1100 {
            doom.game.exit_level();
        }
        doom.tick().unwrap();
        for event in &doom.game.sounds {
            player.event(event, &wad).unwrap();
        }
        ours.extend(log.take().iter().map(|what| format!("{tic} {what}")));
    }

    // The original sets every volume to 127 first, for the sake of the
    // DOS sound driver. A backend is not asked for that.
    let theirs: Vec<&str> = include_str!("demos/music.txt")
        .lines()
        .filter(|line| !line.ends_with(" volume 127"))
        .collect();
    assert_eq!(ours, theirs);
}

#[test]
fn a_song_that_is_not_there_is_an_error_and_the_next_one_plays() {
    let wad = shareware_wad();
    let log = Log::default();
    let mut player = MusicPlayer::new(Box::new(log.clone()), 8);
    log.take();
    let change = |music| SoundEvent::ChangeMusic {
        music,
        looping: true,
    };

    // "runnin" is in DOOM II only.
    let runnin = rustdoom::sounds::S_MUSIC
        .iter()
        .position(|&name| name == "runnin")
        .unwrap();
    let err = player.event(&change(runnin), &wad).unwrap_err();
    assert!(err.contains("D_RUNNIN"), "{err}");
    assert!(log.take().iter().all(|what| !what.starts_with("play")));

    player.event(&change(1), &wad).unwrap();
    assert!(log.take().contains(&"play 1".to_string()));
}

#[test]
fn a_backend_that_fails_is_named_with_its_song() {
    let wad: Wad = shareware_wad();
    let mut player = MusicPlayer::new(Box::new(Broken), 8);
    let event = SoundEvent::ChangeMusic {
        music: 1,
        looping: true,
    };
    assert_eq!(player.event(&event, &wad).unwrap_err(), "D_E1M1: no");
}
