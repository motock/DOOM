//! Turning with the mouse between two tics: seen at once, and neither
//! turned twice nor known to the game before its command is run.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use common::wires::{computers, Computer, Trouble};
use rustdoom::angle::Angle;
use rustdoom::doom::Doom;
use rustdoom::fixed::{Fixed, FRACUNIT};
use rustdoom::game::{Event, KEY_LEFTARROW, KEY_PAUSE, KEY_RALT, KEY_UPARROW};
use rustdoom::menu::KEY_ESCAPE;
use rustdoom::net::setup::NetStart;
use rustdoom::play::{GameMode, Skill};
use rustdoom::wad::Wad;

const HALF: Fixed = Fixed(FRACUNIT.0 / 2);

fn playing(wad: &Wad) -> Doom<'_> {
    let mut doom = Doom::new(wad, GameMode::Shareware).unwrap();
    doom.game.nomonsters = true;
    doom.start_game(Skill::Medium, 1, 1);
    for _ in 0..30 {
        doom.tick().unwrap();
    }
    doom
}

/// Where the player on the screen looks.
fn angle(doom: &Doom, fraction: Fixed) -> Angle {
    doom.view_at(fraction).unwrap().angle
}

/// What a movement of the mouse turns him at the speed the mouse begins
/// with: `x * (5 + 5) / 10 * 8` in the numbers of a command.
fn turn(x: i32) -> Angle {
    Angle(((x * -8) << 16) as u32)
}

#[test]
fn a_turn_is_seen_before_its_tic_and_only_once() {
    let wad = shareware_wad();
    let mut doom = playing(&wad);
    let start = angle(&doom, FRACUNIT);

    doom.move_mouse(0, 40, 0);
    assert_eq!(angle(&doom, HALF), start + turn(40));
    doom.move_mouse(0, 20, 0);
    assert_eq!(angle(&doom, HALF), start + turn(60));
    // The game does not know of it.
    let mo = doom.game.world.as_ref().unwrap().players[0].mo.unwrap();
    let body = |doom: &Doom| doom.game.world.as_ref().unwrap().thinkers.mobj(mo).angle;
    assert_eq!(body(&doom), start);

    doom.tick().unwrap();
    assert_eq!(body(&doom), start + turn(60));
    for fraction in [Fixed::ZERO, HALF, FRACUNIT] {
        assert_eq!(angle(&doom, fraction), start + turn(60));
    }
}

#[test]
fn the_keys_turn_on_the_way_and_the_mouse_at_once() {
    let wad = shareware_wad();
    let mut doom = playing(&wad);
    let start = angle(&doom, FRACUNIT);
    doom.post_event(Event::KeyDown(KEY_LEFTARROW));
    doom.move_mouse(0, 40, 0);
    doom.tick().unwrap();

    let end = angle(&doom, FRACUNIT);
    let key = end - start - turn(40);
    assert_ne!(key, Angle(0));
    assert_eq!(angle(&doom, Fixed::ZERO), start + turn(40));
    assert_eq!(angle(&doom, HALF), start + turn(40) + Angle(key.0 / 2));
}

#[test]
fn pieces_of_a_movement_make_the_command_of_the_whole() {
    let wad = shareware_wad();
    let (mut pieces, mut whole) = (playing(&wad), playing(&wad));
    for doom in [&mut pieces, &mut whole] {
        doom.post_event(Event::KeyDown(KEY_UPARROW));
    }
    for tic in 0..200 {
        let (x, y) = (tic * 7 % 31 - 15, tic * 5 % 23 - 11);
        pieces.move_mouse(0, x, 0);
        pieces.display_at(HALF).unwrap();
        pieces.move_mouse(0, 3, y);
        pieces.display_at(FRACUNIT).unwrap();
        whole.post_event(Event::Mouse {
            buttons: 0,
            x: x + 3,
            y,
        });
        pieces.tick().unwrap();
        whole.tick().unwrap();
        let line = |doom: &Doom| doom.game.world.as_ref().unwrap().trace_line(tic);
        assert_eq!(line(&pieces), line(&whole));
    }
}

#[test]
fn a_button_let_go_between_two_tics_is_known_to_the_next() {
    let wad = shareware_wad();
    let mut doom = playing(&wad);
    let ammo = |doom: &Doom| doom.game.world.as_ref().unwrap().players[0].ammo[0];
    let full = ammo(&doom);
    doom.move_mouse(1, 0, 0);
    for _ in 0..20 {
        doom.tick().unwrap();
    }
    let shot = ammo(&doom);
    assert!(shot < full);
    doom.move_mouse(0, 0, 0);
    for _ in 0..40 {
        doom.tick().unwrap();
    }
    assert!(ammo(&doom) >= shot - 1);
}

#[test]
fn what_does_not_turn_the_player_does_not_turn_the_view() {
    let wad = shareware_wad();
    let mut doom = playing(&wad);
    let start = angle(&doom, FRACUNIT);

    // He steps sideways.
    doom.post_event(Event::KeyDown(KEY_RALT));
    doom.tick().unwrap();
    doom.move_mouse(0, 40, 0);
    assert_eq!(angle(&doom, HALF), start);
    doom.post_event(Event::KeyUp(KEY_RALT));
    doom.tick().unwrap();

    // The game stands still, or the menu is up.
    for key in [KEY_PAUSE, KEY_ESCAPE] {
        doom.post_event(Event::KeyDown(key));
        doom.post_event(Event::KeyUp(key));
        doom.tick().unwrap();
        let still = angle(&doom, FRACUNIT);
        doom.move_mouse(0, 40, 0);
        assert_eq!(angle(&doom, HALF), still);
        doom.tick().unwrap();
        assert_eq!(angle(&doom, HALF), still);
        doom.post_event(Event::KeyDown(key));
        doom.post_event(Event::KeyUp(key));
        doom.tick().unwrap();
    }

    // He has just come out of a teleporter, or is dead.
    let start = angle(&doom, FRACUNIT);
    let world = doom.game.world.as_mut().unwrap();
    let mo = world.players[0].mo.unwrap();
    world.thinkers.mobj_mut(mo).reactiontime = 18;
    doom.move_mouse(0, 40, 0);
    assert_eq!(angle(&doom, HALF), start);
    doom.tick().unwrap();
    assert_eq!(angle(&doom, HALF), start);
}

#[test]
fn the_player_of_a_demo_is_not_turned() {
    let wad = shareware_wad();
    let demo = || {
        let mut doom = Doom::new(&wad, GameMode::Shareware).unwrap();
        doom.play_demo("DEMO1").unwrap();
        doom
    };
    let (mut doom, mut other) = (demo(), demo());
    for _ in 0..200 {
        doom.tick().unwrap();
        other.tick().unwrap();
        doom.move_mouse(0, 40, 0);
        assert_eq!(doom.view_at(HALF), other.view_at(HALF));
    }
}

const DEATHMATCH: NetStart = NetStart {
    skill: Skill::Hard,
    episode: 1,
    map: 1,
    deathmatch: 1,
    nomonsters: true,
    respawn: false,
};

/// Two computers over slow wires, of which the first moves the mouse in
/// every command. Nothing else turns its player, so his view is always
/// where the mouse has been moved to.
fn turn_over_a_network(ticdup: i32) -> usize {
    let wad = shareware_wad();
    let slow = Trouble {
        delay: 120,
        ..Trouble::default()
    };
    let (wires, mut computers) = computers(&wad, 2, &DEATHMATCH, ticdup, slow);
    let mut expected = None;
    let mut ahead = 0;
    for ms in (0..10_000).step_by(5) {
        wires.borrow_mut().ms = ms;
        for computer in &mut computers {
            computer.turn(ms).unwrap();
        }
        // After the first tics, when all is under way.
        if ms < 1000 {
            continue;
        }
        let Computer { doom, .. } = &mut computers[0];
        let expected = expected.get_or_insert_with(|| angle(doom, FRACUNIT));
        if ms % 30 == 0 {
            doom.move_mouse(0, 4, 0);
            for _ in 0..ticdup {
                *expected += turn(4);
            }
        }
        for fraction in [Fixed::ZERO, HALF, FRACUNIT] {
            assert_eq!(angle(doom, fraction), *expected, "{ms} ms");
        }
        let world = doom.game.world.as_ref().unwrap();
        ahead += (world.view(0).angle != *expected) as usize;
    }
    // The other computer has come to the same game.
    let tics = computers[0].trace.len().min(computers[1].trace.len());
    assert!(computers[0].trace[..tics] == computers[1].trace[..tics]);
    assert!(tics > 150, "{tics}");
    ahead
}

#[test]
fn a_turn_is_seen_before_the_others_know_of_it() {
    let ahead = turn_over_a_network(1);
    assert!(ahead > 500, "{ahead}");
}

#[test]
fn a_command_for_two_tics_turns_twice_as_far() {
    let ahead = turn_over_a_network(2);
    assert!(ahead > 500, "{ahead}");
}
