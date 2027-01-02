//! Whole games joined by wires (`tests/common/wires.rs`): whatever
//! happens to the packets, every computer has to come to the same game
//! in every tic.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use common::wires::{computers, Computer, Trouble};
use rustdoom::game::{Event, KEY_LEFTARROW, KEY_RCTRL, KEY_RIGHTARROW, KEY_UPARROW};
use rustdoom::menu::KEY_ESCAPE;
use rustdoom::net::game::NetError;
use rustdoom::net::setup::NetStart;
use rustdoom::play::Skill;

const DEATHMATCH: NetStart = NetStart {
    skill: Skill::Hard,
    episode: 1,
    map: 1,
    deathmatch: 1,
    nomonsters: false,
    respawn: false,
};

const KEYS: [usize; 5] = [
    KEY_UPARROW,
    KEY_RCTRL,
    b' ' as usize,
    KEY_LEFTARROW,
    KEY_RIGHTARROW,
];

/// Presses and lets go of keys, others for each player.
fn play(computer: &mut Computer, player: usize, ms: u32) {
    let time = ms / 200;
    for (i, &key) in KEYS.iter().enumerate() {
        let seed = (time * 7 + player as u32 * 13 + 1).wrapping_mul(2654435761);
        let down = seed >> (i + 9) & 1 != 0;
        computer.doom.post_event(if down {
            Event::KeyDown(key)
        } else {
            Event::KeyUp(key)
        });
    }
}

/// Plays for some seconds and compares the games.
fn play_together(count: usize, ticdup: i32, trouble: Trouble, seconds: u32) -> usize {
    let wad = shareware_wad();
    let (wires, mut computers) = computers(&wad, count, &DEATHMATCH, ticdup, trouble);
    for ms in (0..seconds * 1000).step_by(5) {
        wires.borrow_mut().ms = ms;
        for (player, computer) in computers.iter_mut().enumerate() {
            if ms % 200 == 0 {
                play(computer, player, ms);
            }
            computer.turn(ms).unwrap();
        }
    }
    let tics = computers.iter().map(|one| one.trace.len()).min().unwrap();
    for computer in &computers {
        for (ours, first) in computer.trace[..tics].iter().zip(&computers[0].trace) {
            assert_eq!(ours, first);
        }
    }
    // All the same, but not standing still.
    let world = computers[0].doom.game.world.as_ref().unwrap();
    assert!(world.players[0].ammo != [50, 0, 0, 0] || world.bodyqueslot > 0);
    tics
}

#[test]
fn two_computers_play_the_same_game() {
    let tics = play_together(2, 1, Trouble::default(), 20);
    // As fast as the clock goes, but for a few on their way.
    assert!((680..=700).contains(&tics), "{tics} tics in 20 seconds");
}

#[test]
fn four_computers_with_bad_wires_play_the_same_game() {
    let trouble = Trouble {
        lost: 10,
        doubled: 10,
        delay: 60,
    };
    let tics = play_together(4, 1, trouble, 20);
    assert!(tics > 200, "{tics} tics in 20 seconds");
}

#[test]
fn a_command_for_three_tics_plays_the_same_game() {
    let trouble = Trouble {
        delay: 30,
        ..Trouble::default()
    };
    let tics = play_together(2, 3, trouble, 20);
    assert!(tics > 500, "{tics} tics in 20 seconds");
}

#[test]
fn a_game_that_has_changed_is_noticed() {
    let wad = shareware_wad();
    let (wires, mut computers) = computers(&wad, 2, &DEATHMATCH, 1, Trouble::default());
    let mut err = None;
    for ms in (0..10_000).step_by(5) {
        wires.borrow_mut().ms = ms;
        if ms == 2000 {
            // The first computer has the second player somewhere else.
            let world = computers[0].doom.game.world.as_mut().unwrap();
            let body = world.players[1].mo.unwrap();
            world.thinkers.mobj_mut(body).x.0 += 1;
        }
        let result = computers[0].turn(ms).and(computers[1].turn(ms));
        if let Err(stopped) = result {
            err = Some(stopped);
            break;
        }
    }
    assert!(matches!(err, Some(NetError::Consistency(failure)) if failure.player == 1));
}

#[test]
fn the_others_play_on_when_one_leaves() {
    let wad = shareware_wad();
    let (wires, mut computers) = computers(&wad, 3, &DEATHMATCH, 1, Trouble::default());
    for ms in (0..4000).step_by(5) {
        wires.borrow_mut().ms = ms;
        for computer in &mut computers {
            computer.turn(ms).unwrap();
        }
    }
    let mut gone = computers.pop().unwrap();
    gone.net.send_exit();
    for ms in (4000..8000).step_by(5) {
        wires.borrow_mut().ms = ms;
        for computer in &mut computers {
            computer.turn(ms).unwrap();
        }
    }
    for computer in &computers {
        assert_eq!(computer.doom.game.playeringame, [true, true, false, false]);
        assert!(computer.trace.len() > 270);
    }
    let tics = computers[0].trace.len().min(computers[1].trace.len());
    assert_eq!(computers[0].trace[..tics], computers[1].trace[..tics]);
}

#[test]
fn the_menu_works_while_another_computer_is_silent() {
    let wad = shareware_wad();
    let (wires, mut computers) = computers(&wad, 2, &DEATHMATCH, 1, Trouble::default());
    let Computer { doom, net, trace } = &mut computers[0];
    let mut heard = 0;
    for ms in (0..5000).step_by(5) {
        wires.borrow_mut().ms = ms;
        if ms == 2000 {
            doom.post_event(Event::KeyDown(KEY_ESCAPE));
        }
        doom.net_tics(net, (ms * 35 / 1000) as i32).unwrap();
        heard += doom.game.sounds.len();
    }
    assert!(trace.is_empty());
    assert!(doom.game.menuactive);
    assert_eq!(doom.game.gametic, 0);
    // the menu coming up
    assert_eq!(heard, 1);
}
