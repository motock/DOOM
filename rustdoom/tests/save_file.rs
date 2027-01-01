//! Writing the file of a saved game: what happens when it can not be.

mod common;

use std::path::PathBuf;

use common::shareware_wad;
use rustdoom::doom::Doom;
use rustdoom::misc::write_file;
use rustdoom::play::{GameMode, Skill};
use rustdoom::wad::Wad;

/// A new directory of a test's own.
fn directory(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rustdoom-{name}-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    dir
}

fn names(dir: &PathBuf) -> Vec<String> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect()
}

fn game_in(dir: PathBuf, wad: &Wad) -> Doom<'_> {
    let mut doom = Doom::new(wad, GameMode::Shareware).unwrap();
    doom.menu.save_dir = dir;
    doom.start_game(Skill::Medium, 1, 1);
    for _ in 0..10 {
        doom.tick().unwrap();
    }
    doom
}

fn message(doom: &Doom) -> Option<&'static str> {
    doom.game.world.as_ref().unwrap().players[0].message
}

#[test]
fn a_game_that_can_not_be_saved_goes_on_with_a_message() {
    let wad = shareware_wad();
    let dir = directory("no-save");
    // A directory is in the way, and it is not empty.
    std::fs::create_dir(dir.join("doomsav0.dsg")).unwrap();
    std::fs::write(dir.join("doomsav0.dsg/file"), b"").unwrap();
    let mut doom = game_in(dir.clone(), &wad);

    doom.game.save_game(0, "one");
    doom.tick().unwrap();
    doom.tick().unwrap();

    assert_eq!(message(&doom), Some("the game could not be saved!"));
    assert!(!doom.quit);
    assert_eq!(names(&dir), ["doomsav0.dsg"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_saved_game_takes_the_place_of_the_one_before() {
    let wad = shareware_wad();
    let dir = directory("save");
    std::fs::write(dir.join("doomsav1.dsg"), b"before").unwrap();
    let mut doom = game_in(dir.clone(), &wad);

    doom.game.save_game(1, "two");
    doom.tick().unwrap();
    doom.tick().unwrap();

    let saved = std::fs::read(dir.join("doomsav1.dsg")).unwrap();
    assert!(saved.starts_with(b"two\0"));
    assert_eq!(names(&dir), ["doomsav1.dsg"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_file_without_a_name_is_an_error() {
    assert!(write_file(&PathBuf::from("/"), b"").is_err());
    assert!(write_file(&PathBuf::from("/no/such/directory/file"), b"").is_err());
}
