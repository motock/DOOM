//! The network as the menus open and close it, with the keys of the
//! players and the ports of this computer.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::menus::{places, two, until, Player};
use common::shareware_wad;
use rustdoom::game::{Event, GameState};
use rustdoom::menu::{MenuId, KEY_ESCAPE, KEY_F1};
use rustdoom::net::udp::Port;

const KEY_F7: usize = KEY_F1 + 6;

fn playing(player: &mut Player) -> bool {
    player.session.running().is_some()
}

#[test]
fn no_port_is_open_before_a_player_wants_one() {
    let wad = shareware_wad();
    let mut player = Player::new(&wad, places(None));
    player.press(&[KEY_ESCAPE]);
    assert!(!player.session.open());
}

#[test]
fn games_are_looked_for_while_the_menu_is_up() {
    let wad = shareware_wad();
    let mut player = Player::new(&wad, places(None));
    player.look();
    player.turn();
    assert!(player.session.open());
    player.press(&[KEY_ESCAPE]);
    player.turn();
    assert!(!player.session.open());
}

#[test]
fn a_host_closes_his_ports_when_he_gives_up() {
    let wad = shareware_wad();
    let mut host = Player::new(&wad, places(None));
    let port = host.host(2);
    let find = host.session.find_port().unwrap();
    assert!(Port::open(port).is_err());
    host.press(&[KEY_ESCAPE]);
    host.turn();
    assert!(!host.session.open());
    // Another test may have one of them for a moment.
    until(&mut [&mut host], "the closing", |_| {
        Port::open(port).is_ok() && Port::open(find).is_ok()
    });
}

#[test]
fn the_title_goes_on_while_a_host_waits() {
    let wad = shareware_wad();
    let mut host = Player::new(&wad, places(None));
    host.host(2);
    let before = host.doom.game.gametic;
    until(&mut [&mut host], "a demo", |players| {
        players[0].doom.game.state == GameState::Level
    });
    assert!(host.doom.game.gametic > before);
    assert_eq!(host.menu(), MenuId::Waiting);
}

#[test]
fn one_who_leaves_is_back_at_the_title_and_the_other_is_told() {
    let wad = shareware_wad();
    let [mut host, mut other] = two(&wad);
    other.press(&[KEY_F7]);
    until(&mut [&mut host, &mut other], "the question", |players| {
        players[1].doom.menu.message_shown()
    });
    other.doom.post_event(Event::KeyDown(b'y' as usize));
    until(&mut [&mut host, &mut other], "the end", |players| {
        !players[1].doom.game.netgame && players[0].told()
    });
    for player in [&mut host, &mut other] {
        assert!(!playing(player));
        assert!(!player.session.open());
        assert!(!player.doom.game.netgame);
        assert!(!player.doom.menu.multiplayer.playing);
        player.turn();
        assert_ne!(player.doom.game.state, GameState::Level);
    }
}

#[test]
fn a_program_that_ends_tells_the_others() {
    let wad = shareware_wad();
    let [mut host, other] = two(&wad);
    drop(other);
    until(&mut [&mut host], "the message", |p| p[0].told());
}
