//! The files the menu finds where saved games should be.

mod common;

use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::time::Duration;

use common::shareware_wad;
use rustdoom::doom::Doom;
use rustdoom::game::Event;
use rustdoom::menu::{MenuId, KEY_ENTER, KEY_F3};
use rustdoom::misc::read_file;
use rustdoom::play::{GameMode, Skill};

/// A new directory of a test's own.
fn directory(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rustdoom-{name}-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    dir
}

#[test]
fn no_more_is_read_of_a_file_than_wanted() {
    let dir = directory("read");
    let file = dir.join("file");
    std::fs::write(&file, b"0123456789").unwrap();

    assert_eq!(read_file(&file, 4).unwrap(), b"0123");
    assert_eq!(read_file(&file, 10).unwrap(), b"0123456789");
    assert_eq!(read_file(&file, 1000).unwrap(), b"0123456789");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn only_files_are_read() {
    let dir = directory("no-file");
    assert!(read_file(&dir, 4).is_err());
    assert!(read_file(&dir.join("none"), 4).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Brings up the menu of saved games with this directory, loads the one
/// in the first slot, and tells whether a message is shown then. Gives
/// up after a while.
fn load_first(dir: &Path) -> bool {
    let (done, outcome) = channel();
    let dir = dir.to_path_buf();
    std::thread::spawn(move || {
        let wad = shareware_wad();
        let mut doom = Doom::new(&wad, GameMode::Shareware).unwrap();
        doom.menu.save_dir = dir;
        doom.start_game(Skill::Medium, 1, 1);
        doom.tick().unwrap();
        doom.post_event(Event::KeyDown(KEY_F3));
        doom.tick().unwrap();
        assert_eq!(doom.menu.position().0, MenuId::Load);
        doom.display().unwrap();
        doom.post_event(Event::KeyDown(KEY_ENTER));
        doom.tick().unwrap();
        done.send(doom.menu.message_shown()).unwrap();
    });
    outcome
        .recv_timeout(Duration::from_secs(20))
        .expect("the menu should not wait for a file")
}

#[cfg(unix)]
#[test]
fn the_menu_does_not_wait_for_a_pipe() {
    let dir = directory("pipe");
    let made = std::process::Command::new("mkfifo")
        .arg(dir.join("doomsav0.dsg"))
        .status()
        .unwrap();
    assert!(made.success());

    // The slot is an empty one, which can not be chosen.
    assert!(!load_first(&dir));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_file_that_is_no_saved_game_gives_a_message() {
    let dir = directory("other");
    std::fs::write(dir.join("doomsav0.dsg"), b"a letter").unwrap();
    assert!(load_first(&dir));
    std::fs::remove_dir_all(&dir).unwrap();
}
