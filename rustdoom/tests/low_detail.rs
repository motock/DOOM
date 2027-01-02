//! Draws DEMO1 in low detail, in views of several sizes, and compares
//! every frame with the C game's.
//!
//! `traces/record.sh` writes `tests/demos/detail1.txt` with `-script
//! detail` (see `traces/script.c`, which has the same views and cheat
//! code): the number of the next tic, the left edge and the height of
//! the view, and FNV-1a of the screen.

mod common;

use common::shareware_wad;
use rustdoom::doom::Doom;
use rustdoom::game::{Event, KEY_DOWNARROW};
use rustdoom::menu::{process_event, Request, KEY_ENTER, KEY_ESCAPE};
use rustdoom::play::{GameMode, Skill};

/// From which tic, `screenblocks` and `detaillevel`.
const VIEWS: [(i32, i32, i32); 7] = [
    (0, 9, 1),
    (300, 11, 1),
    (600, 10, 1),
    (900, 5, 1),
    (1200, 3, 1),
    (1500, 9, 0),
    (1600, 9, 1),
];

/// Three frames in which a column of a thing has another top pixel, for
/// the reason given in `tests/doom.rs`: the C game draws there what is
/// in its memory behind the picture. In the first, two builds of the C
/// game do not agree with each other either.
const BEYOND: [i32; 3] = [2881, 4256, 4261];

#[test]
fn low_detail_is_drawn_as_in_the_c_game() {
    let wad = shareware_wad();
    let mut doom = Doom::new(&wad, GameMode::Shareware).unwrap();
    doom.play_demo("DEMO1").unwrap();

    let mut theirs = include_str!("demos/detail1.txt").lines();
    loop {
        let gametic = doom.game.gametic;
        if let Some(&(_, blocks, detail)) = VIEWS.iter().find(|view| view.0 == gametic) {
            doom.menu.set_screenblocks(blocks);
            doom.menu.detail_level = detail;
            doom.menu.requests.push(Request::SetViewSize);
        }
        if gametic == 400 {
            for key in "idbeholdi".bytes() {
                doom.post_event(Event::KeyDown(key as usize));
            }
        }
        doom.tick().unwrap();
        if doom.quit {
            break;
        }
        doom.wipegamestate = Some(doom.game.state);
        doom.display().unwrap();

        let gametic = doom.game.gametic;
        let hash = doom.screen.iter().fold(2166136261u32, |hash, &pixel| {
            (hash ^ pixel as u32).wrapping_mul(16777619)
        });
        let (x, _, _, height) = doom.renderer.view_window();
        let ours = format!("{gametic} {x} {height} {hash:08x}");
        let theirs = theirs.next().expect("a frame too many");
        if BEYOND.contains(&gametic) {
            // All but the frame's hash.
            assert_eq!(
                ours.rsplit_once(' ').unwrap().0,
                theirs.rsplit_once(' ').unwrap().0
            );
        } else {
            assert_eq!(ours, theirs);
        }
    }
    assert_eq!(theirs.next(), None);
}

#[test]
fn the_menu_changes_the_detail() {
    let wad = shareware_wad();
    let mut doom = Doom::new(&wad, GameMode::Shareware).unwrap();
    doom.start_game(Skill::Medium, 1, 1);
    doom.tick().unwrap();
    doom.wipegamestate = Some(doom.game.state);
    doom.display().unwrap();
    let high = doom.screen.to_vec();

    // Options, down to the detail, on and off and on again.
    for key in [
        KEY_ESCAPE,
        KEY_DOWNARROW,
        KEY_ENTER,
        KEY_DOWNARROW,
        KEY_DOWNARROW,
    ] {
        process_event(&mut doom.menu, &mut doom.game, Event::KeyDown(key), 0);
    }
    let messages = [(); 3].map(|()| {
        let enter = Event::KeyDown(KEY_ENTER);
        process_event(&mut doom.menu, &mut doom.game, enter, 0);
        doom.game.world.as_ref().unwrap().players[0].message
    });
    assert_eq!(
        messages,
        [Some("Low detail"), Some("High detail"), Some("Low detail")]
    );
    assert_eq!(doom.menu.detail_level, 1);

    doom.post_event(Event::KeyDown(KEY_ESCAPE));
    doom.tick().unwrap();
    doom.wipegamestate = Some(doom.game.state);
    doom.display().unwrap();
    let (x, y, width, height) = doom.renderer.view_window();
    let doubled = |screen: &[u8]| {
        (y..y + height / 2).all(|y| {
            screen[y * 320 + x..y * 320 + x + width]
                .chunks(2)
                .all(|pair| pair[0] == pair[1])
        })
    };
    assert!(doubled(&doom.screen[..]));
    assert!(!doubled(&high));
}
