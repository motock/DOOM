//! The menus for playing with others: keys go in, and what is wanted of
//! the network comes out. The original has nothing to compare them with.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::doom::Doom;
use rustdoom::game::{Event, KEY_DOWNARROW, KEY_LEFTARROW, KEY_RIGHTARROW, KEY_UPARROW};
use rustdoom::menu::multiplayer::Order;
use rustdoom::menu::{MenuId, KEY_BACKSPACE, KEY_ENTER, KEY_ESCAPE};
use rustdoom::net::game::Table;
use rustdoom::net::lobby::host::HostSetup;
use rustdoom::net::lobby::who::Name;
use rustdoom::net::setup::NetStart;
use rustdoom::play::{GameMode, Skill};
use rustdoom::wad::Wad;

const COOP: NetStart = NetStart {
    skill: Skill::Medium,
    episode: 1,
    map: 1,
    deathmatch: 0,
    nomonsters: false,
    respawn: false,
};

/// The title, with the main menu up.
fn menu(wad: &Wad) -> Doom<'_> {
    let mut doom = Doom::new(wad, GameMode::Shareware).unwrap();
    doom.menu.offer_multiplayer(wad);
    doom.tick().unwrap();
    press(&mut doom, &[KEY_ESCAPE]);
    doom
}

fn press(doom: &mut Doom, keys: &[usize]) {
    for &key in keys {
        doom.post_event(Event::KeyDown(key));
        doom.tick().unwrap();
        // The letters get their widths when they are first drawn.
        doom.display().unwrap();
    }
}

fn type_text(doom: &mut Doom, text: &str) {
    for c in text.bytes() {
        press(doom, &[c as usize]);
    }
}

/// The host's menu, with the skull on its first line.
fn host_menu(wad: &Wad) -> Doom<'_> {
    let mut doom = menu(wad);
    press(&mut doom, &[b'm' as usize, KEY_ENTER, KEY_ENTER]);
    assert_eq!(doom.menu.position(), (MenuId::Host, 0));
    doom
}

/// What is wanted when the game is started from the host's menu.
fn start(doom: &mut Doom) -> Option<Order> {
    while doom.menu.position().1 != 5 {
        press(doom, &[KEY_DOWNARROW]);
    }
    press(doom, &[KEY_ENTER]);
    doom.menu.multiplayer.order.take()
}

fn order(name: &str, rules: NetStart, players: usize, port: u16) -> Option<Order> {
    let setup = HostSetup {
        name: Name::new(name),
        rules,
        players,
    };
    Some(Order::Host { setup, port })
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
fn the_main_menu_is_the_originals_unless_it_is_offered() {
    let wad = shareware_wad();
    let mut doom = Doom::new(&wad, GameMode::Shareware).unwrap();
    doom.tick().unwrap();
    press(&mut doom, &[KEY_ESCAPE, b'm' as usize]);
    assert_eq!(doom.menu.position(), (MenuId::Main, 0));
    press(&mut doom, &[KEY_DOWNARROW, KEY_ENTER]);
    assert_eq!(doom.menu.position().0, MenuId::Options);
}

#[test]
fn the_line_is_the_second_of_the_main_menu() {
    let wad = shareware_wad();
    let mut doom = menu(&wad);
    press(&mut doom, &[KEY_DOWNARROW, KEY_ENTER]);
    assert_eq!(doom.menu.position().0, MenuId::Multiplayer);
    press(&mut doom, &[KEY_BACKSPACE]);
    assert_eq!(doom.menu.position(), (MenuId::Main, 1));
}

#[test]
fn the_host_begins_with_a_team_of_two_on_the_first_map() {
    let wad = shareware_wad();
    let mut doom = host_menu(&wad);
    assert_eq!(start(&mut doom), order("PLAYER", COOP, 2, 5029));
}

#[test]
fn the_arrows_change_the_lines() {
    let wad = shareware_wad();
    let mut doom = host_menu(&wad);
    press(&mut doom, &[KEY_RIGHTARROW, KEY_DOWNARROW]);
    press(&mut doom, &[KEY_RIGHTARROW, KEY_RIGHTARROW, KEY_DOWNARROW]);
    press(&mut doom, &[KEY_LEFTARROW, KEY_DOWNARROW]);
    press(&mut doom, &[KEY_RIGHTARROW, KEY_RIGHTARROW]);
    let rules = NetStart {
        skill: Skill::Easy,
        map: 3,
        deathmatch: 1,
        ..COOP
    };
    assert_eq!(start(&mut doom), order("PLAYER", rules, 4, 5029));
}

#[test]
fn behind_the_last_choice_comes_the_first() {
    let wad = shareware_wad();
    let mut doom = host_menu(&wad);
    // Left of a team, two players, and the first map.
    press(&mut doom, &[KEY_LEFTARROW, KEY_DOWNARROW, KEY_LEFTARROW]);
    press(&mut doom, &[KEY_DOWNARROW, KEY_DOWNARROW, KEY_LEFTARROW]);
    let rules = NetStart {
        map: 9,
        deathmatch: 2,
        ..COOP
    };
    assert_eq!(start(&mut doom), order("PLAYER", rules, 4, 5029));
}

#[test]
fn a_name_is_typed() {
    let wad = shareware_wad();
    let mut doom = menu(&wad);
    press(
        &mut doom,
        &[b'm' as usize, KEY_ENTER, KEY_UPARROW, KEY_ENTER],
    );
    press(&mut doom, &[KEY_BACKSPACE; 6]);
    type_text(&mut doom, "anna of the longnames");
    assert_eq!(doom.menu.multiplayer.name, "ANNA OF THE ");
    press(&mut doom, &[KEY_ENTER]);
    assert_eq!(doom.menu.position(), (MenuId::Multiplayer, 0));
}

#[test]
fn a_name_that_is_not_wanted_is_dropped() {
    let wad = shareware_wad();
    for end in [&[KEY_ESCAPE][..], &[KEY_BACKSPACE; 9], &[KEY_ENTER]] {
        let mut doom = menu(&wad);
        press(
            &mut doom,
            &[b'm' as usize, KEY_ENTER, KEY_UPARROW, KEY_ENTER],
        );
        press(&mut doom, &[KEY_BACKSPACE; 6]);
        press(&mut doom, end);
        press(&mut doom, &[KEY_ENTER, KEY_ESCAPE]);
        assert_eq!(doom.menu.multiplayer.name, "PLAYER");
    }
}

/// Starts a game at a port that is typed in place of the game's.
fn at_port(doom: &mut Doom, port: &str) -> Option<Order> {
    press(doom, &[KEY_UPARROW, KEY_UPARROW, KEY_ENTER]);
    press(doom, &[KEY_BACKSPACE; 5]);
    type_text(doom, port);
    press(doom, &[KEY_ENTER]);
    start(doom)
}

#[test]
fn a_port_is_typed() {
    let wad = shareware_wad();
    let mut doom = host_menu(&wad);
    let order = order("PLAYER", COOP, 2, 5030);
    assert_eq!(at_port(&mut doom, "a50-30"), order);
}

#[test]
fn a_port_there_is_not_is_refused_with_a_message() {
    let wad = shareware_wad();
    for port in ["0", "65536", "99999"] {
        let mut doom = host_menu(&wad);
        assert_eq!(at_port(&mut doom, port), None);
        assert!(doom.menu.message_shown());
        // And the menu is there again after it.
        press(&mut doom, &[b' ' as usize]);
        assert!(doom.menu.active);
        assert_eq!(doom.menu.position(), (MenuId::Host, 5));
    }
}

#[test]
fn there_is_no_second_game_with_others() {
    let wad = shareware_wad();
    let mut doom = Doom::new(&wad, GameMode::Shareware).unwrap();
    doom.menu.offer_multiplayer(&wad);
    let table = Table {
        consoleplayer: 0,
        numnodes: 2,
        ticdup: 1,
        extratics: false,
    };
    doom.start_net_game(&table, &COOP).unwrap();
    press(&mut doom, &[KEY_ESCAPE, b'm' as usize, KEY_ENTER]);
    assert!(doom.menu.message_shown());
}

#[test]
fn the_menus_are_drawn_as_they_were_looked_at() {
    let wad = shareware_wad();
    let mut doom = menu(&wad);
    let mut sums = vec![screen_sum(&doom, "main")];
    press(&mut doom, &[b'm' as usize, KEY_ENTER]);
    sums.push(screen_sum(&doom, "multiplayer"));
    press(&mut doom, &[KEY_ENTER]);
    sums.push(screen_sum(&doom, "host"));
    // The line of the port, being typed.
    press(&mut doom, &[KEY_UPARROW, KEY_UPARROW, KEY_ENTER]);
    sums.push(screen_sum(&doom, "port"));
    assert_eq!(sums, [3377097005, 2623540286, 3920545284, 3192356700]);
}
