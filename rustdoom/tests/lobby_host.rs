//! The player who hosts a game, and what he answers to whom.

use std::collections::VecDeque;
use std::io;
use std::net::{Ipv4Addr, SocketAddrV4};

use rustdoom::net::lobby::host::{Host, HostSetup};
use rustdoom::net::lobby::packet::{Message, Refusal};
use rustdoom::net::lobby::who::{Name, WadId};
use rustdoom::net::lobby::{Agreed, Link, MAXTAKEN, SILENCE};
use rustdoom::net::setup::NetStart;
use rustdoom::play::player::MAXPLAYERS;
use rustdoom::play::Skill;

const RULES: NetStart = NetStart {
    skill: Skill::Hard,
    episode: 1,
    map: 7,
    deathmatch: 1,
    nomonsters: false,
    respawn: false,
};

fn wad() -> WadId {
    WadId {
        name: Name::new("DOOM1.WAD"),
        sum: 1,
    }
}

/// Gives the packets it is filled with, and keeps what is sent.
#[derive(Default)]
struct Filled {
    comes: VecDeque<(SocketAddrV4, Vec<u8>)>,
    sent: Vec<(SocketAddrV4, Vec<u8>)>,
}

impl Link for Filled {
    fn send(&mut self, to: SocketAddrV4, packet: &[u8]) {
        self.sent.push((to, packet.to_vec()));
    }

    fn receive(&mut self, buffer: &mut [u8]) -> io::Result<Option<(SocketAddrV4, usize)>> {
        let Some((from, packet)) = self.comes.pop_front() else {
            return Ok(None);
        };
        let kept = packet.len().min(buffer.len());
        buffer[..kept].copy_from_slice(&packet[..kept]);
        Ok(Some((from, packet.len())))
    }
}

/// Another player: his address and his token.
#[derive(Copy, Clone)]
struct Other(SocketAddrV4, u64);

fn lan(last: u8) -> Other {
    let ip = Ipv4Addr::new(192, 168, 0, last);
    Other(SocketAddrV4::new(ip, 50000), 100 + last as u64)
}

fn join(name: &str) -> Message {
    Message::Join {
        name: Name::new(name),
        wad: wad(),
    }
}

/// A host, and the packets to and from him.
struct Hosting {
    host: Host,
    link: Filled,
}

fn hosting(players: usize) -> Hosting {
    let setup = HostSetup {
        name: Name::new("HOST"),
        rules: RULES,
        players,
    };
    Hosting {
        host: Host::new(setup, wad()),
        link: Filled::default(),
    }
}

impl Hosting {
    /// What he answers to some bytes.
    fn bytes(&mut self, from: Other, bytes: Vec<u8>, now: u32) -> Option<Message> {
        self.link.comes.push_back((from.0, bytes));
        self.host.turn(&mut self.link, now).unwrap();
        self.link.sent.pop().map(|(to, bytes)| {
            assert_eq!(to, from.0);
            let (token, message) = Message::parse(&bytes).unwrap();
            assert_eq!(token, from.1);
            message
        })
    }

    fn hears(&mut self, from: Other, message: Message, now: u32) -> Option<Message> {
        self.bytes(from, message.to_bytes(from.1).to_vec(), now)
    }

    fn agreed(&mut self, now: u32) -> Option<Agreed> {
        self.host.turn(&mut self.link, now).unwrap()
    }

    fn names(&self) -> Vec<String> {
        self.host.names().iter().map(Name::to_string).collect()
    }
}

/// The round and the number in a table.
fn round(answer: Option<Message>) -> (u32, u8) {
    match answer {
        Some(Message::Table { round, player, .. }) => (round, player),
        other => panic!("no table but {other:?}"),
    }
}

#[test]
fn who_joins_is_told_who_is_there() {
    let mut hosting = hosting(4);
    let mut names = [Name::default(); MAXPLAYERS];
    names[0] = Name::new("HOST");
    names[1] = Name::new("ANNA");
    let told = Message::Lobby {
        round: 1,
        rules: RULES,
        wanted: 4,
        names,
    };
    assert_eq!(hosting.hears(lan(2), join("ANNA"), 0), Some(told));
    assert_eq!(hosting.names(), ["HOST", "ANNA"]);
}

#[test]
fn one_who_asks_again_is_not_a_second_player() {
    let mut hosting = hosting(4);
    let first = hosting.hears(lan(2), join("ANNA"), 0);
    assert_eq!(hosting.hears(lan(2), join("ANNA"), 250), first);
    assert_eq!(hosting.names().len(), 2);
}

#[test]
fn the_last_to_join_gets_the_table() {
    let mut hosting = hosting(3);
    hosting.hears(lan(2), join("ANNA"), 0);
    let Some(Message::Table {
        player,
        others,
        rules,
        ..
    }) = hosting.hears(lan(3), join("BOB"), 0)
    else {
        panic!("no table");
    };
    assert_eq!((player, others, rules), (2, vec![lan(2).0], RULES));
}

#[test]
fn the_game_starts_when_all_have_the_table() {
    let mut hosting = hosting(3);
    hosting.hears(lan(2), join("ANNA"), 0);
    let (round, _) = round(hosting.hears(lan(3), join("BOB"), 0));
    hosting.hears(lan(3), Message::Ready { round }, 0);
    assert_eq!(hosting.agreed(0), None);
    hosting.hears(lan(2), Message::Ready { round }, 0);
    let agreed = Agreed {
        player: 0,
        others: vec![lan(2).0, lan(3).0],
        rules: RULES,
    };
    assert_eq!(hosting.agreed(0), Some(agreed));
}

#[test]
fn two_at_one_address_are_told_apart_by_their_ports() {
    let mut hosting = hosting(3);
    let Other(address, _) = lan(2);
    let second = Other(SocketAddrV4::new(*address.ip(), 50001), 7);
    hosting.hears(lan(2), join("ANNA"), 0);
    let Some(Message::Table { others, .. }) = hosting.hears(second, join("BOB"), 0) else {
        panic!("no table");
    };
    assert_eq!(others, [address]);
}

#[test]
fn one_too_many_is_refused() {
    let mut hosting = hosting(2);
    hosting.hears(lan(2), join("ANNA"), 0);
    let refused = Some(Message::Refused(Refusal::Full));
    assert_eq!(hosting.hears(lan(3), join("BOB"), 0), refused);
}

#[test]
fn another_wad_is_refused() {
    let mut hosting = hosting(2);
    let message = Message::Join {
        name: Name::new("ANNA"),
        wad: WadId { sum: 2, ..wad() },
    };
    let refused = Message::Refused(Refusal::Wad(wad().name));
    assert_eq!(hosting.hears(lan(2), message, 0), Some(refused));
    assert_eq!(hosting.names(), ["HOST"]);
}

#[test]
fn the_same_wad_with_another_name_is_not_refused() {
    let mut hosting = hosting(2);
    let message = Message::Join {
        name: Name::new("ANNA"),
        wad: WadId {
            name: Name::new("SHARE.WAD"),
            ..wad()
        },
    };
    hosting.hears(lan(2), message, 0);
    assert_eq!(hosting.names(), ["HOST", "ANNA"]);
}

#[test]
fn another_version_is_refused() {
    let mut hosting = hosting(2);
    let mut bytes = join("ANNA").to_bytes(lan(2).1).to_vec();
    bytes[8] += 1;
    let refused = Some(Message::Refused(Refusal::Version));
    assert_eq!(hosting.bytes(lan(2), bytes, 0), refused);
}

#[test]
fn only_a_question_of_another_version_is_answered() {
    // Two hosts would answer each other's refusals for ever.
    let mut hosting = hosting(2);
    let mut bytes = Message::Refused(Refusal::Version).to_bytes(1).to_vec();
    bytes[8] += 1;
    assert_eq!(hosting.bytes(lan(2), bytes, 0), None);
}

#[test]
fn this_computer_and_another_do_not_mix() {
    let mut hosting = hosting(3);
    hosting.hears(lan(2), join("ANNA"), 0);
    let here = Other(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 50000), 7);
    let refused = Some(Message::Refused(Refusal::Loopback));
    assert_eq!(hosting.hears(here, join("BOB"), 0), refused);
}

#[test]
fn one_who_leaves_makes_room() {
    let mut hosting = hosting(2);
    let (before, _) = round(hosting.hears(lan(2), join("ANNA"), 0));
    assert_eq!(hosting.hears(lan(2), Message::Leave, 0), None);
    assert_eq!(hosting.names(), ["HOST"]);
    let (after, player) = round(hosting.hears(lan(3), join("BOB"), 0));
    assert_ne!(after, before);
    assert_eq!(player, 1);
}

#[test]
fn one_who_is_silent_is_gone() {
    let mut hosting = hosting(3);
    hosting.hears(lan(2), join("ANNA"), 0);
    hosting.agreed(SILENCE - 1);
    assert_eq!(hosting.names().len(), 2);
    hosting.agreed(SILENCE);
    assert_eq!(hosting.names(), ["HOST"]);
}

#[test]
fn a_table_of_a_round_before_does_not_count() {
    let mut hosting = hosting(3);
    hosting.hears(lan(2), join("ANNA"), 0);
    let (old, _) = round(hosting.hears(lan(3), join("BOB"), 0));
    hosting.hears(lan(3), Message::Leave, 0);
    let (new, _) = round(hosting.hears(lan(4), join("CARL"), 0));
    hosting.hears(lan(4), Message::Ready { round: new }, 0);
    hosting.hears(lan(2), Message::Ready { round: old }, 0);
    assert_eq!(hosting.agreed(0), None);
}

#[test]
fn somebody_who_did_not_join_changes_nothing() {
    let mut hosting = hosting(2);
    let (round, _) = round(hosting.hears(lan(2), join("ANNA"), 0));
    // One at another address, and one who has not seen the token.
    for other in [lan(3), Other(lan(2).0, 1)] {
        assert_eq!(hosting.hears(other, Message::Ready { round }, 0), None);
        assert_eq!(hosting.hears(other, Message::Leave, 0), None);
    }
    assert_eq!(hosting.names(), ["HOST", "ANNA"]);
    assert_eq!(hosting.agreed(0), None);
}

#[test]
fn packets_without_end_do_not_hold_the_host_up() {
    let mut hosting = hosting(2);
    let bytes = join("ANNA").to_bytes(1).to_vec();
    let many = (0..100_000).map(|_| (lan(2).0, bytes.clone()));
    hosting.link.comes = many.collect();
    hosting.agreed(0);
    assert_eq!(hosting.link.sent.len(), MAXTAKEN);
}

#[test]
fn a_packet_too_long_for_any_is_not_answered() {
    let mut hosting = hosting(2);
    assert_eq!(hosting.bytes(lan(2), vec![b'R'; 5000], 0), None);
}

#[test]
fn all_are_told_when_the_host_gives_up() {
    let mut hosting = hosting(4);
    hosting.hears(lan(2), join("ANNA"), 0);
    hosting.hears(lan(3), join("BOB"), 0);
    hosting.host.close(&mut hosting.link);
    let told: Vec<_> = hosting.link.sent.iter().map(|(to, _)| *to).collect();
    assert_eq!(told, [lan(2).0, lan(3).0]);
    let (_, bytes) = &hosting.link.sent[0];
    assert_eq!(Message::parse(bytes), Ok((lan(2).1, Message::Closed)));
}

#[test]
fn those_who_look_are_told_how_many_are_there() {
    let mut hosting = hosting(4);
    hosting.hears(lan(2), join(""), 0);
    let info = hosting.host.info(5030);
    assert_eq!((info.port, info.joined, info.wanted), (5030, 2, 4));
    assert_eq!(hosting.names(), ["HOST", "PLAYER"]);
}
