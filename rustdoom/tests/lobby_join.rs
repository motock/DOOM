//! Players who join a host, over a network that is not always good to
//! them.

mod common;

use std::net::{Ipv4Addr, SocketAddrV4};

use common::lobby::{lan, wad, Party, Radio, RULES};
use common::wires::Trouble;
use rustdoom::net::lobby::join::{Ending, Joiner, Step};
use rustdoom::net::lobby::packet::{Message, Refusal};
use rustdoom::net::lobby::who::{Name, WadId};
use rustdoom::net::lobby::{Agreed, Link, SILENCE};
use rustdoom::net::packet::{Packet, SETUP};

const GOOD: Trouble = Trouble {
    lost: 0,
    doubled: 0,
    delay: 0,
};

/// What becomes of so many players, who come one after the other.
fn party(players: u8, trouble: Trouble, seed: u32) -> Party {
    let mut party = Party::new(players as usize, trouble, seed);
    for last in 2..=players {
        party.join(last);
        party.wait(100);
    }
    party.settle(60_000);
    party
}

/// The addresses without that of the player at `own`, as `-net` wants
/// them.
fn without(addresses: &[SocketAddrV4], own: usize) -> Vec<SocketAddrV4> {
    let mut others = addresses.to_vec();
    others.remove(own);
    others
}

/// Looks that everybody has what the command line would say, for the
/// order in which the host has let them in.
fn check(party: &Party, seed: u32) {
    let host = party.agreed.as_ref().expect("the host starts");
    let mut addresses = vec![lan(1)];
    addresses.extend(&host.others);
    for (_, radio, step) in &party.joiners {
        let player = addresses.iter().position(|&a| a == radio.address).unwrap();
        let agreed = Agreed {
            player,
            others: without(&addresses, player),
            rules: RULES,
        };
        assert_eq!(*step, Step::Start(agreed), "seed {seed}");
    }
}

#[test]
fn two_to_four_players_come_together() {
    for players in 2..=4 {
        check(&party(players, GOOD, 1), 1);
    }
}

#[test]
fn they_come_together_when_packets_get_lost_and_mixed_up() {
    let trouble = Trouble {
        lost: 4,
        doubled: 4,
        delay: 600,
    };
    for seed in 0..200 {
        check(&party(4, trouble, seed), seed);
    }
}

#[test]
fn who_waits_sees_who_is_there() {
    let mut party = Party::new(4, GOOD, 1);
    party.join(2);
    party.join(3);
    party.wait(600);
    let seen = party.joiners[0].0.seen().unwrap();
    let names = seen.names.map(|name| name.to_string());
    assert_eq!(names, ["HOST", "JOINER 2", "JOINER 3", ""]);
    assert_eq!((seen.wanted, seen.rules), (4, RULES));
}

#[test]
fn another_takes_the_place_of_one_who_leaves() {
    let mut party = Party::new(3, GOOD, 1);
    party.join(2);
    party.join(3);
    party.wait(20);
    // Before the last of them has said that he is ready.
    let (joiner, mut radio, _) = party.joiners.remove(0);
    joiner.leave(&mut radio);
    party.join(4);
    party.settle(10_000);
    check(&party, 1);
    assert_eq!(party.agreed.unwrap().others, [lan(3), lan(4)]);
}

#[test]
fn another_takes_the_place_of_one_who_vanishes() {
    let mut party = Party::new(3, GOOD, 1);
    party.join(2);
    party.wait(100);
    party.joiners.clear();
    party.join(3);
    party.wait(SILENCE + 100);
    party.join(4);
    party.settle(10_000);
    check(&party, 1);
}

#[test]
fn one_too_many_is_told_so() {
    let mut party = Party::new(2, GOOD, 1);
    party.join(2);
    party.join(3);
    party.settle(10_000);
    let refused = Step::Over(Ending::Refused(Refusal::Full));
    assert_eq!(party.joiners[1].2, refused);
}

#[test]
fn all_are_told_when_the_host_gives_up() {
    let mut party = Party::new(4, GOOD, 1);
    party.join(2);
    party.join(3);
    party.wait(300);
    party.host.close(&mut party.radio);
    party.turn();
    for (_, _, step) in &party.joiners {
        assert_eq!(*step, Step::Over(Ending::Closed));
    }
}

#[test]
fn a_host_who_vanishes_is_missed() {
    let mut party = Party::new(3, GOOD, 1);
    party.join(2);
    party.wait(300);
    // Nobody hears him any more.
    party.radio.address = lan(99);
    party.settle(SILENCE + 500);
    assert_eq!(party.joiners[0].2, Step::Over(Ending::Silent));
}

/// A player who joins [`lan`] 1, and the way to him.
fn joining() -> (Joiner, Radio, Radio) {
    let Party { air, radio, .. } = Party::new(2, GOOD, 1);
    let own = Radio {
        air,
        address: lan(2),
    };
    (Joiner::new(lan(1), Name::new("ANNA"), wad()), own, radio)
}

/// The token of his first packet.
fn token(joiner: &mut Joiner, own: &mut Radio, host: &mut Radio) -> u64 {
    joiner.turn(own, 0).unwrap();
    let mut buffer = [0; 104];
    let (_, length) = host.receive(&mut buffer).unwrap().unwrap();
    Message::parse(&buffer[..length]).unwrap().0
}

/// The packet with which the game begins.
fn setup() -> Vec<u8> {
    let packet = Packet {
        flags: SETUP,
        ..Packet::default()
    };
    packet.to_bytes()
}

#[test]
fn nobody_there_is_told_after_a_while() {
    let (mut joiner, mut own, _) = joining();
    joiner.turn(&mut own, 7).unwrap();
    let before = joiner.turn(&mut own, 7 + SILENCE - 1).unwrap();
    assert_eq!(before, Step::Waiting);
    let after = joiner.turn(&mut own, 7 + SILENCE).unwrap();
    assert_eq!(after, Step::Over(Ending::NoAnswer));
}

#[test]
fn a_stranger_is_not_listened_to() {
    let (mut joiner, mut own, mut host) = joining();
    let token = token(&mut joiner, &mut own, &mut host);
    // One who knows the token but is somebody else, and one who sends
    // from the address of the host and does not know it.
    host.address = lan(3);
    host.send(lan(2), &Message::Closed.to_bytes(token));
    host.address = lan(1);
    host.send(lan(2), &Message::Closed.to_bytes(token ^ 1));
    assert_eq!(joiner.turn(&mut own, 1).unwrap(), Step::Waiting);

    host.send(lan(2), &Message::Closed.to_bytes(token));
    let closed = Step::Over(Ending::Closed);
    assert_eq!(joiner.turn(&mut own, 2).unwrap(), closed);
}

#[test]
fn a_game_does_not_begin_before_the_table_is_there() {
    let (mut joiner, mut own, mut host) = joining();
    joiner.turn(&mut own, 0).unwrap();
    host.send(lan(2), &setup());
    assert_eq!(joiner.turn(&mut own, 1).unwrap(), Step::Waiting);
}

#[test]
fn a_table_that_was_overtaken_is_not_taken() {
    let (mut joiner, mut own, mut host) = joining();
    let token = token(&mut joiner, &mut own, &mut host);
    let table = |round, port| {
        let other = SocketAddrV4::new(Ipv4Addr::new(192, 168, 0, 3), port);
        let table = Message::Table {
            round,
            rules: RULES,
            player: 1,
            others: vec![other],
        };
        table.to_bytes(token)
    };
    host.send(lan(2), &table(u32::MAX, 1));
    host.send(lan(2), &table(0, 2));
    host.send(lan(2), &table(u32::MAX, 3));
    host.send(lan(2), &setup());
    let Step::Start(agreed) = joiner.turn(&mut own, 1).unwrap() else {
        panic!("no start");
    };
    assert_eq!(agreed.others[1].port(), 2);
}

#[test]
fn another_version_of_the_host_is_told() {
    let (mut joiner, mut own, mut host) = joining();
    let token = token(&mut joiner, &mut own, &mut host);
    let mut bytes = Message::Refused(Refusal::Version).to_bytes(token);
    bytes[8] += 1;
    host.send(lan(2), &bytes);
    let refused = Step::Over(Ending::Refused(Refusal::Version));
    assert_eq!(joiner.turn(&mut own, 1).unwrap(), refused);
}

#[test]
fn another_wad_of_the_host_is_told_by_name() {
    let mut party = Party::new(2, GOOD, 1);
    party.join(2);
    let other = WadId { sum: 2, ..wad() };
    party.joiners[0].0 = Joiner::new(lan(1), Name::new("ANNA"), other);
    party.settle(1000);
    let Step::Over(ending) = &party.joiners[0].2 else {
        panic!("let in");
    };
    assert_eq!(
        ending.to_string(),
        "the host plays another wad file,\nDOOM1.WAD."
    );
}
