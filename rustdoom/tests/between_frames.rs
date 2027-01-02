//! Frames drawn between two tics: what they show, and that the game
//! does not know of them.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::automap::KEY_TAB;
use rustdoom::doom::Doom;
use rustdoom::fixed::{Fixed, FRACUNIT};
use rustdoom::game::{Event, GameState, KEY_PAUSE, KEY_UPARROW};
use rustdoom::menu::KEY_ESCAPE;
use rustdoom::play::{GameMode, Skill};
use rustdoom::render::SCREENWIDTH;
use rustdoom::wad::Wad;

const HALF: Fixed = Fixed(FRACUNIT.0 / 2);

fn demo<'a>(wad: &'a Wad, name: &str) -> Doom<'a> {
    let mut doom = Doom::new(wad, GameMode::Shareware).unwrap();
    doom.play_demo(name).unwrap();
    doom
}

/// A game on E1M1, played so many tics with the key to walk held.
fn walking(wad: &Wad, tics: i32) -> Doom<'_> {
    let mut doom = Doom::new(wad, GameMode::Shareware).unwrap();
    doom.game.nomonsters = true;
    doom.start_game(Skill::Medium, 1, 1);
    tic(&mut doom);
    doom.post_event(Event::KeyDown(KEY_UPARROW));
    for _ in 1..tics {
        tic(&mut doom);
    }
    doom
}

/// A tic, after which no screen melts into another.
fn tic(doom: &mut Doom) {
    doom.tick().unwrap();
    doom.wipegamestate = Some(doom.game.state);
}

fn press(doom: &mut Doom, key: usize) {
    doom.post_event(Event::KeyDown(key));
    doom.post_event(Event::KeyUp(key));
    tic(doom);
}

fn frame_at(doom: &mut Doom, fraction: Fixed) -> Vec<u8> {
    doom.display_at(fraction).unwrap();
    doom.screen.clone()
}

/// The part of the screen with the view.
fn view(doom: &Doom) -> Vec<u8> {
    let (x, y, width, height) = doom.renderer.view_window();
    let rows = doom.screen.chunks(SCREENWIDTH).skip(y).take(height);
    rows.flat_map(|row| row[x..x + width].to_vec()).collect()
}

/// A line of the trace, and the random numbers that the play does not
/// use, which the drawing could have taken.
fn state(doom: &Doom) -> String {
    let world = doom.game.world.as_ref();
    world.map_or(String::new(), |world| {
        format!("{} {}", world.trace_line(0), world.rng.rndindex)
    })
}

#[test]
fn at_the_end_of_the_way_the_frame_is_the_one_of_the_tic() {
    let wad = shareware_wad();
    let (mut old, mut new) = (demo(&wad, "DEMO1"), demo(&wad, "DEMO1"));
    for _ in 0..1000 {
        tic(&mut old);
        tic(&mut new);
        old.display().unwrap();
        new.display_at(FRACUNIT).unwrap();
        assert!(old.screen == new.screen, "tic {}", old.game.gametic);
        assert_eq!(old.colors, new.colors);
    }
}

#[test]
fn the_game_is_the_same_with_frames_between_the_tics() {
    let wad = shareware_wad();
    let (mut alone, mut drawn) = (demo(&wad, "DEMO3"), demo(&wad, "DEMO3"));
    let mut moving = 0;
    for _ in 0..900 {
        tic(&mut alone);
        tic(&mut drawn);
        for fraction in [0, 21845, 43690] {
            drawn.display_at(Fixed(fraction)).unwrap();
        }
        moving += drawn.moves_between_tics() as i32;
        assert_eq!(state(&alone), state(&drawn));
    }
    assert!(moving > 800, "{moving}");
}

#[test]
fn a_frame_leaves_nothing_behind_in_the_next() {
    let wad = shareware_wad();
    let (mut few, mut many) = (demo(&wad, "DEMO2"), demo(&wad, "DEMO2"));
    for _ in 0..700 {
        tic(&mut few);
        tic(&mut many);
        for fraction in [0, 21845, 43690] {
            many.display_at(Fixed(fraction)).unwrap();
        }
        let last = frame_at(&mut many, FRACUNIT);
        assert!(last == frame_at(&mut few, FRACUNIT));
    }
}

#[test]
fn a_fraction_gives_the_same_frame_every_time() {
    let wad = shareware_wad();
    let mut doom = demo(&wad, "DEMO1");
    let mut between = 0;
    for _ in 0..300 {
        tic(&mut doom);
        let frame = frame_at(&mut doom, HALF);
        let end = frame_at(&mut doom, FRACUNIT);
        assert!(frame == frame_at(&mut doom, HALF));
        between += (frame != end) as i32;
    }
    assert!(between > 200, "{between}");
}

/// Puts back what changes from tic to tic without a way in between:
/// lights, and the pictures of walls, floors and things.
fn put_back(doom: &mut Doom, lights: &[i16], walls: &[i32], floors: &[i32], things: &[i32]) {
    doom.data.texturetranslation.copy_from_slice(walls);
    doom.data.flattranslation.copy_from_slice(floors);
    let world = doom.game.world.as_mut().unwrap();
    for (sector, &light) in world.level.sectors.iter_mut().zip(lights) {
        sector.lightlevel = light;
    }
    let ids: Vec<_> = world.thinkers.mobjs().map(|(id, _)| id).collect();
    assert_eq!(ids.len(), things.len());
    for (id, &frame) in ids.into_iter().zip(things) {
        world.thinkers.mobj_mut(id).frame = frame;
    }
}

#[test]
fn the_way_begins_with_the_view_of_the_tic_before() {
    let wad = shareware_wad();
    let mut doom = walking(&wad, 5);
    for _ in 0..60 {
        doom.display_at(FRACUNIT).unwrap();
        let before = view(&doom);
        let world = doom.game.world.as_ref().unwrap();
        let lights: Vec<_> = world.level.sectors.iter().map(|s| s.lightlevel).collect();
        let things: Vec<_> = world.thinkers.mobjs().map(|(_, mo)| mo.frame).collect();
        let walls = doom.data.texturetranslation.clone();
        let floors = doom.data.flattranslation.clone();

        tic(&mut doom);
        put_back(&mut doom, &lights, &walls, &floors, &things);
        doom.display_at(Fixed::ZERO).unwrap();
        assert!(view(&doom) == before, "tic {}", doom.game.gametic);
        doom.display_at(HALF).unwrap();
        assert!(view(&doom) != before, "tic {}", doom.game.gametic);
    }
}

#[test]
fn a_fraction_past_the_ends_is_taken_as_the_end() {
    let wad = shareware_wad();
    let mut doom = walking(&wad, 20);
    let first = frame_at(&mut doom, Fixed::ZERO);
    let last = frame_at(&mut doom, FRACUNIT);
    assert!(first != last);
    assert!(frame_at(&mut doom, Fixed(-1)) == first);
    assert!(frame_at(&mut doom, Fixed::MAX) == last);
}

#[test]
fn nothing_moves_from_one_level_to_another() {
    let wad = shareware_wad();
    let mut doom = walking(&wad, 20);
    assert!(doom.moves_between_tics());

    // Another level, in its first tic and in the one after.
    doom.start_game(Skill::Medium, 1, 2);
    tic(&mut doom);
    assert!(!doom.moves_between_tics());
    assert!(frame_at(&mut doom, Fixed::ZERO) == frame_at(&mut doom, FRACUNIT));
    tic(&mut doom);
    assert!(doom.moves_between_tics());
}

#[test]
fn nothing_moves_from_a_game_to_one_that_is_loaded() {
    let wad = shareware_wad();
    let mut doom = walking(&wad, 20);
    doom.game.do_save_game();
    let (_, save) = doom.game.saved.take().unwrap();
    // The same level, as old as it is when it is loaded.
    doom.game.load_game(save);
    tic(&mut doom);
    assert!(!doom.moves_between_tics());
    assert!(frame_at(&mut doom, Fixed::ZERO) == frame_at(&mut doom, FRACUNIT));
}

#[test]
fn nothing_moves_while_the_game_stands_still() {
    let wad = shareware_wad();
    let mut doom = walking(&wad, 20);
    for (key, what) in [(KEY_PAUSE, "pause"), (KEY_ESCAPE, "menu")] {
        press(&mut doom, key);
        assert!(!doom.moves_between_tics(), "{what}");
        let still = frame_at(&mut doom, Fixed::ZERO);
        assert!(still == frame_at(&mut doom, FRACUNIT), "{what}");
        press(&mut doom, key);
        tic(&mut doom);
        assert!(doom.moves_between_tics(), "after the {what}");
    }
}

#[test]
fn the_other_screens_have_no_frames_between() {
    let wad = shareware_wad();
    let mut doom = Doom::new(&wad, GameMode::Shareware).unwrap();
    tic(&mut doom);
    assert_eq!(doom.game.state, GameState::DemoScreen);
    assert!(!doom.moves_between_tics());

    let mut doom = walking(&wad, 20);
    press(&mut doom, KEY_TAB);
    assert!(!doom.moves_between_tics(), "the map");
    press(&mut doom, KEY_TAB);
    assert!(doom.moves_between_tics());

    doom.game.exit_level();
    // While the screens melt, and after it.
    doom.tick().unwrap();
    assert_eq!(doom.game.state, GameState::Intermission);
    doom.display_at(HALF).unwrap();
    assert!(doom.wiping() && !doom.moves_between_tics());
    tic(&mut doom);
    assert!(!doom.moves_between_tics());
}
