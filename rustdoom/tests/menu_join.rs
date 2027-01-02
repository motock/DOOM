//! The menus to join a game with, to wait for the others, and to leave.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::lobby::{lan, RULES};
use common::shareware_wad;
use rustdoom::doom::Doom;
use rustdoom::game::{Event, KEY_DOWNARROW, KEY_UPARROW};
use rustdoom::menu::multiplayer::{Listed, Order, Waiting};
use rustdoom::menu::{MenuId, KEY_BACKSPACE, KEY_ENTER, KEY_ESCAPE, KEY_F1};
use rustdoom::net::game::{Table, Tics};
use rustdoom::net::lobby::packet::GameInfo;
use rustdoom::net::lobby::who::Name;
use rustdoom::play::GameMode;
use rustdoom::wad::Wad;

const KEY_F7: usize = KEY_F1 + 6;

fn press(doom: &mut Doom, keys: &[usize]) {
    for &key in keys {
        doom.post_event(Event::KeyDown(key));
        doom.tick().unwrap();
        doom.display().unwrap();
    }
}

fn type_text(doom: &mut Doom, text: &str) {
    for c in text.bytes() {
        press(doom, &[c as usize]);
    }
}

/// The menu to join with, with the skull on the address.
fn join_menu(wad: &Wad) -> Doom<'_> {
    let mut doom = Doom::new(wad, GameMode::Shareware).unwrap();
    doom.menu.offer_multiplayer(wad);
    doom.tick().unwrap();
    press(&mut doom, &[KEY_ESCAPE, b'm' as usize, KEY_ENTER]);
    press(&mut doom, &[b'j' as usize, KEY_ENTER]);
    assert_eq!(doom.menu.position(), (MenuId::Join, 0));
    doom
}

fn order(doom: &mut Doom) -> Option<Order> {
    doom.menu.multiplayer.order.take()
}

fn join(address: &str) -> Option<Order> {
    Some(Order::Join(address.to_string()))
}

fn listed(last: u8, name: &str) -> Listed {
    let game = GameInfo {
        port: 50000,
        name: Name::new(name),
        rules: RULES,
        joined: 1,
        wanted: 4,
    };
    Listed {
        address: lan(last),
        game: Some(game),
    }
}

fn waiting() -> Waiting {
    Waiting {
        title: "WAITING FOR PLAYERS".to_string(),
        names: ["ANNA", "BOB", ""].map(str::to_string).into(),
        note: "OTHERS CAN JOIN.".to_string(),
    }
}

/// A number for the picture on the screen. With `RUSTDOOM_PICTURES` set
/// to a directory, the picture is written there, to be looked at.
fn screen_sum(doom: &Doom, name: &str) -> u32 {
    if let Some(dir) = std::env::var_os("RUSTDOOM_PICTURES") {
        let mut ppm = b"P6 320 200 255\n".to_vec();
        ppm.extend(doom.screen.iter().flat_map(|&i| doom.colors[i as usize]));
        let file = std::path::Path::new(&dir).join(format!("{name}.ppm"));
        std::fs::write(file, ppm).unwrap();
    }
    doom.screen.iter().fold(2166136261, |sum, &byte| {
        (sum ^ byte as u32).wrapping_mul(16777619)
    })
}

#[test]
fn a_typed_address_is_joined() {
    let wad = shareware_wad();
    let mut doom = join_menu(&wad);
    press(&mut doom, &[KEY_ENTER]);
    type_text(&mut doom, "my-host.local;5030");
    assert_eq!(order(&mut doom), None);
    press(&mut doom, &[KEY_ENTER]);
    assert_eq!(order(&mut doom), join("MY-HOST.LOCAL:5030"));
    // It is there for the next time.
    assert_eq!(doom.menu.multiplayer.address, "MY-HOST.LOCAL:5030");
}

#[test]
fn letters_that_no_address_has_are_not_taken() {
    let wad = shareware_wad();
    let mut doom = join_menu(&wad);
    press(&mut doom, &[KEY_ENTER]);
    type_text(&mut doom, "10.0.0.1$('\\");
    press(&mut doom, &[KEY_ENTER]);
    assert_eq!(order(&mut doom), join("10.0.0.1"));
}

#[test]
fn no_address_is_not_joined() {
    let wad = shareware_wad();
    for keys in [[KEY_ENTER, KEY_ENTER], [KEY_ENTER, KEY_ESCAPE]] {
        let mut doom = join_menu(&wad);
        press(&mut doom, &keys);
        assert_eq!(order(&mut doom), None);
        assert_eq!(doom.menu.position(), (MenuId::Join, 0));
    }
}

#[test]
fn an_address_ends_somewhere() {
    let wad = shareware_wad();
    let mut doom = join_menu(&wad);
    press(&mut doom, &[KEY_ENTER]);
    type_text(&mut doom, &"a".repeat(100));
    assert_eq!(doom.menu.multiplayer.address.len(), 60);
}

#[test]
fn a_game_that_was_found_is_joined() {
    let wad = shareware_wad();
    let mut doom = join_menu(&wad);
    doom.menu
        .set_games(vec![listed(2, "ANNA"), listed(3, "BOB")]);
    press(&mut doom, &[KEY_DOWNARROW, KEY_DOWNARROW, KEY_ENTER]);
    assert_eq!(order(&mut doom), join("192.168.0.3:50000"));
}

#[test]
fn the_skull_stays_with_its_game() {
    let wad = shareware_wad();
    let mut doom = join_menu(&wad);
    let (anna, bob) = (listed(2, "ANNA"), listed(3, "BOB"));
    doom.menu.set_games(vec![anna, bob]);
    press(&mut doom, &[KEY_UPARROW]);
    doom.menu.set_games(vec![bob]);
    assert_eq!(doom.menu.position(), (MenuId::Join, 1));
    doom.menu.set_games(vec![anna]);
    assert_eq!(doom.menu.position(), (MenuId::Join, 0));
}

#[test]
fn the_menu_comes_back_without_the_games_of_before() {
    let wad = shareware_wad();
    let mut doom = join_menu(&wad);
    doom.menu.set_games(vec![listed(2, "ANNA")]);
    press(&mut doom, &[KEY_UPARROW, KEY_ENTER, KEY_BACKSPACE]);
    press(&mut doom, &[KEY_ENTER]);
    assert_eq!(doom.menu.position(), (MenuId::Join, 0));
}

#[test]
fn a_game_of_another_version_is_not_joined() {
    let wad = shareware_wad();
    let mut doom = join_menu(&wad);
    let other = Listed {
        game: None,
        ..listed(2, "")
    };
    doom.menu.set_games(vec![other]);
    press(&mut doom, &[KEY_DOWNARROW, KEY_ENTER]);
    assert_eq!(order(&mut doom), None);
    assert!(doom.menu.message_shown());
}

#[test]
fn games_are_looked_for_only_while_the_menu_is_up() {
    let wad = shareware_wad();
    let mut doom = join_menu(&wad);
    assert!(doom.menu.looks_for_games());
    press(&mut doom, &[KEY_ESCAPE]);
    assert!(!doom.menu.looks_for_games());

    let mut doom = join_menu(&wad);
    press(&mut doom, &[KEY_BACKSPACE]);
    assert!(!doom.menu.looks_for_games());
}

#[test]
fn waiting_ends_with_escape() {
    let wad = shareware_wad();
    for key in [KEY_ESCAPE, KEY_BACKSPACE, KEY_ENTER] {
        let mut doom = join_menu(&wad);
        doom.menu.show_waiting(waiting());
        // There is only one line to be on.
        press(&mut doom, &[KEY_DOWNARROW, KEY_UPARROW]);
        assert_eq!(doom.menu.position(), (MenuId::Waiting, 5));
        press(&mut doom, &[key]);
        assert_eq!(order(&mut doom), Some(Order::Cancel));
        assert_eq!(doom.menu.position().0, MenuId::Multiplayer);
        assert!(doom.menu.active);
    }
}

#[test]
fn after_a_notice_the_menu_is_there() {
    let wad = shareware_wad();
    let mut doom = join_menu(&wad);
    doom.menu.show_waiting(waiting());
    doom.menu.notice("the host has called the game off.");
    assert!(doom.menu.message_shown());
    press(&mut doom, &[b' ' as usize]);
    assert!(!doom.menu.message_shown());
    assert!(doom.menu.active);
    assert_eq!(doom.menu.position().0, MenuId::Multiplayer);
}

#[test]
fn a_long_notice_is_broken_into_lines() {
    let wad = shareware_wad();
    let mut doom = join_menu(&wad);
    // An error of the system, in whatever language, and a name that is
    // longer than a line. It only has to be drawn without harm.
    let name = "a".repeat(200);
    doom.menu.notice(&format!(
        "couldn't find {name}: H\u{f4}te inconnu, r\u{e9}essayez"
    ));
    doom.display().unwrap();
    assert!(doom.menu.message_shown());
}

/// What comes of `End Game` in a game with others.
fn ending(wad: &Wad, playing: bool, answer: u8) -> Option<Order> {
    let mut doom = Doom::new(wad, GameMode::Shareware).unwrap();
    let table = Table {
        consoleplayer: 0,
        numnodes: 2,
        ticdup: 1,
        extratics: false,
    };
    doom.start_net_game(&table, &RULES).unwrap();
    doom.menu.multiplayer.playing = playing;
    for key in [KEY_F7, answer as usize] {
        doom.post_event(Event::KeyDown(key));
        Tics::process_events(&mut doom).unwrap();
    }
    assert!(!doom.menu.message_shown());
    order(&mut doom)
}

#[test]
fn a_game_started_from_the_menu_can_be_left() {
    let wad = shareware_wad();
    assert_eq!(ending(&wad, true, b'y'), Some(Order::Leave));
    assert_eq!(ending(&wad, true, b'n'), None);
}

#[test]
fn a_game_of_the_command_line_ends_with_the_program() {
    assert_eq!(ending(&shareware_wad(), false, b'y'), None);
}

#[test]
fn the_menus_are_drawn_as_they_were_looked_at() {
    let wad = shareware_wad();
    let mut doom = join_menu(&wad);
    let mut sums = vec![screen_sum(&doom, "looking")];
    let other = Listed {
        game: None,
        ..listed(4, "")
    };
    let mut coop = listed(3, "BOB");
    coop.game.as_mut().unwrap().rules.deathmatch = 0;
    doom.menu
        .set_games(vec![listed(2, "WWWWWWWWWWWW"), coop, other]);
    press(&mut doom, &[KEY_ENTER]);
    type_text(&mut doom, "a-computer-with-a-long-name.local");
    sums.push(screen_sum(&doom, "games"));
    press(&mut doom, &[KEY_ESCAPE, KEY_BACKSPACE]);
    sums.push(screen_sum(&doom, "multiplayer"));
    doom.menu.show_waiting(waiting());
    doom.display().unwrap();
    sums.push(screen_sum(&doom, "waiting"));
    assert_eq!(sums, [4003910946, 3438834697, 1949506138, 1283914875]);
}
