//! Host and join from the menu to the game: three who play it, and what
//! the players are told when it does not come to one.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use std::net::{Ipv4Addr, SocketAddrV4};

use common::menus::{places, two, until, Player};
use common::shareware_wad;
use common::spoil::with_e1m1;
use rustdoom::game::{Event, GameState, KEY_LEFTARROW, KEY_RCTRL, KEY_UPARROW};
use rustdoom::menu::{MenuId, KEY_ENTER, KEY_ESCAPE, KEY_F1};
use rustdoom::net::lobby::join::Joiner;
use rustdoom::net::lobby::who::{Name, WadId};
use rustdoom::net::session::Places;
use rustdoom::net::udp::Port;

const KEY_F7: usize = KEY_F1 + 6;
/// The tics that are compared: ten seconds.
const TICS: usize = 350;

#[test]
fn three_who_met_in_the_menu_play_the_same_game() {
    let wad = shareware_wad();
    let mut host = Player::new(&wad, places(None));
    let port = host.host(3);
    let mut anna = Player::new(&wad, places(None));
    anna.join(&format!("127.0.0.1;{port}"));
    // The third finds the game in the list, and is on the line of the
    // address as long as there is none.
    let mut bob = Player::new(&wad, places(host.session.find_port()));
    bob.look();
    while bob.doom.menu.position() == (MenuId::Join, 0) {
        host.turn();
        bob.press(&[KEY_UPARROW]);
        assert!(bob.ms < 60_000, "the game is not listed");
    }
    bob.press(&[KEY_ENTER]);

    until(&mut [&mut host, &mut anna, &mut bob], "the game", |p| {
        p.iter().all(|player| player.trace.len() > 40)
    });
    // Each does something else.
    for (player, key) in [
        (&mut host, KEY_UPARROW),
        (&mut anna, KEY_LEFTARROW),
        (&mut bob, KEY_RCTRL),
    ] {
        player.doom.post_event(Event::KeyDown(key));
    }
    until(&mut [&mut host, &mut anna, &mut bob], "the tics", |p| {
        p.iter().all(|player| player.trace.len() >= TICS)
    });

    assert_eq!(host.trace[..TICS], anna.trace[..TICS]);
    assert_eq!(host.trace[..TICS], bob.trace[..TICS]);
    assert_eq!(players(&host), (0, 3, 1));
    assert_eq!(players(&anna), (1, 3, 1));
    assert_eq!(players(&bob), (2, 3, 1));
}

/// Which player this is, of how many, and whether it is a deathmatch.
fn players(player: &Player) -> (usize, usize, i32) {
    let game = &player.doom.game;
    assert_eq!(game.state, GameState::Level);
    assert!(!player.doom.menu.active);
    let settings = &game.world.as_ref().unwrap().settings;
    let count = settings.playeringame.iter().filter(|&&is| is).count();
    (settings.consoleplayer, count, settings.deathmatch)
}

#[test]
fn a_port_that_is_taken_is_told() {
    let wad = shareware_wad();
    let taken = Port::open(0).unwrap();
    let mut host = Player::new(&wad, places(None));
    host.host(2);
    host.press(&[KEY_ESCAPE]);
    host.press(&[b'h' as usize, KEY_ENTER]);
    host.host_at(taken.number().unwrap());
    assert!(host.told());
    assert!(!host.session.open());
}

#[test]
fn a_second_host_on_one_computer_is_not_listed_but_can_be_joined() {
    let wad = shareware_wad();
    let taken = Port::open(0).unwrap();
    let places = Places {
        find: taken.number().unwrap(),
        ask: vec![],
    };
    let mut host = Player::new(&wad, places);
    let port = host.host(2);
    assert_eq!(host.session.find_port(), None);
    let mut other = Player::new(&wad, common::menus::places(None));
    other.join(&format!("127.0.0.1;{port}"));
    until(&mut [&mut host, &mut other], "the game", |players| {
        players.iter().all(|player| player.trace.len() > 5)
    });
}

#[test]
fn an_address_without_a_computer_is_told() {
    let wad = shareware_wad();
    let mut player = Player::new(&wad, places(None));
    player.join("127.0.0.1;99999");
    until(&mut [&mut player], "the message", |p| p[0].told());
    assert!(!player.session.open());
}

#[test]
fn a_host_who_is_not_there_is_told() {
    let wad = shareware_wad();
    let silent = Port::open(0).unwrap();
    let mut player = Player::new(&wad, places(None));
    player.join(&format!("127.0.0.1;{}", silent.number().unwrap()));
    until(&mut [&mut player], "the message", |p| p[0].told());
    assert!(!player.session.open());
}

#[test]
fn a_player_with_another_wad_is_told() {
    let wad = shareware_wad();
    let mut host = Player::new(&wad, places(None));
    let port = host.host(2);
    let id = WadId {
        name: Name::new("OTHER.WAD"),
        sum: 1,
    };
    let mut other = Player::with(&wad, places(None), id);
    other.join(&format!("127.0.0.1;{port}"));
    until(&mut [&mut host, &mut other], "the message", |p| p[1].told());
    assert_eq!(host.menu(), MenuId::Waiting);
}

#[test]
fn a_player_without_the_maps_of_the_host_is_told() {
    let (wad, added) = (shareware_wad(), with_e1m1(|_| {}));
    let mut host = Player::new(&added, places(None));
    let port = host.host(2);
    let mut other = Player::new(&wad, places(None));
    other.join(&format!("127.0.0.1;{port}"));
    until(&mut [&mut host, &mut other], "the message", |p| p[1].told());
    assert_eq!(host.menu(), MenuId::Waiting);
}

#[test]
fn two_with_the_same_maps_of_other_files_play_them() {
    let wad = with_e1m1(|map| map.put("THINGS", 4, &[180]));
    let [host, other] = two(&wad);
    let map = |player: &Player| player.doom.game.world.as_ref().unwrap().level.clone();
    assert_eq!(map(&host).things[0].angle, 180);
    assert_eq!(map(&other).things[0].angle, 180);
}

#[test]
fn those_who_wait_are_told_when_the_host_gives_up() {
    let wad = shareware_wad();
    let mut host = Player::new(&wad, places(None));
    let port = host.host(3);
    let mut other = Player::new(&wad, places(None));
    other.join(&format!("127.0.0.1;{port}"));
    until(&mut [&mut host, &mut other], "the joining", |players| {
        players[1].menu() == MenuId::Waiting && players[1].ms > 1000
    });
    host.press(&[KEY_ESCAPE]);
    host.turn();
    until(&mut [&mut other], "the message", |p| p[0].told());
}

#[test]
fn one_who_vanishes_at_the_start_is_missed() {
    let wad = shareware_wad();
    let mut host = Player::new(&wad, places(None));
    let address = SocketAddrV4::new(Ipv4Addr::LOCALHOST, host.host(2));
    // He says that he has the table, and nothing after that.
    let mut port = Port::open(0).unwrap();
    let id = WadId::new(&wad, "doom1.wad");
    let mut joiner = Joiner::new(address, Name::new("GHOST"), id);
    while host.session.host_port().is_some() {
        host.turn();
        joiner.turn(&mut port, host.ms).unwrap();
        assert!(host.ms < 60_000);
    }
    assert!(!host.told());
    until(&mut [&mut host], "the message", |p| p[0].told());
    assert!(!host.session.open());
}

#[test]
fn a_game_whose_others_have_gone_silent_can_be_left() {
    let wad = shareware_wad();
    let [mut host, _silent] = two(&wad);
    for _ in 0..1000 {
        host.turn();
    }
    let tics = host.trace.len();
    host.press(&[KEY_F7, b'y' as usize]);
    until(&mut [&mut host], "the end", |p| !p[0].doom.game.netgame);
    assert!(!host.session.open());
    assert!(host.trace.len() < tics + 3);
}

#[test]
fn after_a_game_there_can_be_another() {
    let wad = shareware_wad();
    let [mut host, other] = two(&wad);
    drop(other);
    until(&mut [&mut host], "the message", |p| p[0].told());
    host.press(&[b' ' as usize, KEY_ESCAPE]);
    host.trace.clear();
    let port = host.host(2);
    let mut other = Player::new(&wad, places(None));
    other.join(&format!("127.0.0.1;{port}"));
    until(&mut [&mut host, &mut other], "the game", |players| {
        players.iter().all(|player| player.trace.len() > 20)
    });
    assert_eq!(host.trace[..20], other.trace[..20]);
}
