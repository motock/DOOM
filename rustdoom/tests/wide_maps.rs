//! The automap on a level so wide that the distance from one side of it
//! to the other does not fit in a number.

mod common;

use common::spoil::with_e1m1;
use rustdoom::doom::Doom;
use rustdoom::game::Event;
use rustdoom::play::{GameMode, Skill};

const TAB: usize = 9;
const UP: usize = 173;
const DOWN: usize = 175;
const LEFT: usize = 172;
const RIGHT: usize = 174;

fn key(name: char) -> usize {
    name as usize
}

#[test]
fn the_automap_of_a_very_wide_level_is_drawn() {
    // A line from one corner to the other, like the first line in all
    // but its ends. Nothing of the game comes near to it.
    let wad = with_e1m1(|map| {
        let corners = (map.lump("VERTEXES").len() / 4) as i16;
        for corner in [-20000i16, -20000, 20000, 20000] {
            map.lump("VERTEXES").extend(corner.to_le_bytes());
        }
        let mut line = map.lump("LINEDEFS")[..14].to_vec();
        line[0..2].copy_from_slice(&corners.to_le_bytes());
        line[2..4].copy_from_slice(&(corners + 1).to_le_bytes());
        map.lump("LINEDEFS").extend(line);
    });
    let mut doom = Doom::new(&wad, GameMode::Shareware).unwrap();
    doom.start_game(Skill::Medium, 1, 1);
    doom.tick().unwrap();

    for pressed in [
        TAB,
        key('g'),
        key('i'),
        key('d'),
        key('d'),
        key('t'),
        key('m'),
    ] {
        doom.post_event(Event::KeyDown(pressed));
        doom.tick().unwrap();
        doom.display().unwrap();
    }

    // All the way out and in, and then far off in each direction.
    for held in [
        key('-'),
        key('='),
        key('f'),
        UP,
        RIGHT,
        DOWN,
        LEFT,
        key('-'),
        key('0'),
        key('0'),
    ] {
        doom.post_event(Event::KeyDown(held));
        for _ in 0..150 {
            doom.tick().unwrap();
            doom.display().unwrap();
        }
        doom.post_event(Event::KeyUp(held));
    }
    assert!(doom.game.automap.active);
}
