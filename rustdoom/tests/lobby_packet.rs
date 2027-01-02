//! The packets with which players find each other, and how the game
//! keeps them apart from its own.

use std::net::{Ipv4Addr, SocketAddrV4};

use rustdoom::net::lobby::packet::{Foreign, GameInfo, Message, Refusal, LOBBYPACKET, QUERY};
use rustdoom::net::lobby::who::{Name, WadId};
use rustdoom::net::packet::{Packet, BACKUPTICS, EXIT, KILL, MAXPACKET, RETRANSMIT, SETUP};
use rustdoom::net::setup::NetStart;
use rustdoom::play::player::TicCmd;
use rustdoom::play::Skill;

const TOKEN: u64 = 0x0102_0304_0506_0708;

const RULES: NetStart = NetStart {
    skill: Skill::Hard,
    episode: 1,
    map: 7,
    deathmatch: 2,
    nomonsters: false,
    respawn: true,
};

fn address(last: u8, port: u16) -> SocketAddrV4 {
    SocketAddrV4::new(Ipv4Addr::new(192, 168, 0, last), port)
}

/// One of each kind.
fn messages() -> Vec<Message> {
    let name = Name::new("romero");
    let wad = WadId {
        name: Name::new("doom1.wad"),
        sum: 0xdead_beef,
    };
    vec![
        Message::Join { name, wad },
        Message::Ready { round: 3 },
        Message::Leave,
        Message::Lobby {
            round: 2,
            rules: RULES,
            wanted: 3,
            names: [name, name, Name::default(), Name::default()],
        },
        Message::Table {
            round: 3,
            rules: RULES,
            player: 2,
            others: vec![address(7, 50000), address(8, 50001)],
        },
        Message::Refused(Refusal::Full),
        Message::Refused(Refusal::Version),
        Message::Refused(Refusal::Wad(name)),
        Message::Refused(Refusal::Loopback),
        Message::Closed,
        Message::Query,
        Message::Game(GameInfo {
            port: 5029,
            name,
            rules: RULES,
            joined: 1,
            wanted: 4,
        }),
    ]
}

/// What is made of a packet with one byte changed.
fn with(message: &Message, at: usize, byte: u8) -> Result<(u64, Message), Foreign> {
    let mut bytes = message.to_bytes(TOKEN);
    assert_ne!(bytes[at], byte);
    bytes[at] = byte;
    Message::parse(&bytes)
}

#[test]
fn every_message_comes_out_as_it_went_in() {
    for message in messages() {
        let bytes = message.to_bytes(TOKEN);
        assert_eq!(Message::parse(&bytes), Ok((TOKEN, message)));
    }
}

#[test]
fn the_bytes_of_a_packet_stay_as_they_are() {
    // Another version has to be able to read the first eighteen.
    let mut bytes = b"RUSTDOOM\x01\x02\x01\x02\x03\x04\x05\x06\x07\x08\0\0\0\x03".to_vec();
    bytes.resize(96, 0);
    assert_eq!(Message::Ready { round: 3 }.to_bytes(TOKEN)[..], bytes);
}

#[test]
fn the_game_does_not_take_them_for_its_own() {
    for message in messages() {
        let bytes = message.to_bytes(TOKEN);
        assert_eq!(Packet::parse(&bytes), None);
        // `PacketGet` of the C game drops a packet whose eighth byte,
        // the number of tics, is over 12, and `HGetPacket` one with a
        // sum in the 28 low bits of the first four.
        assert!(bytes[7] as usize > BACKUPTICS);
        let first = u32::from_be_bytes(*bytes.first_chunk().unwrap());
        assert_ne!(first & 0x0fff_ffff, 0);
        // And it has room for them, so that nothing else goes wrong.
        assert!(bytes.len() <= MAXPACKET);
    }
}

#[test]
fn packets_of_the_game_are_not_taken_for_them() {
    for flags in [0, EXIT, RETRANSMIT, SETUP, KILL] {
        for tics in 0..=BACKUPTICS {
            let packet = Packet {
                flags,
                player: 110,
                cmds: vec![TicCmd::default(); tics],
                ..Packet::default()
            };
            assert_eq!(Message::parse(&packet.to_bytes()), Err(Foreign::Other));
        }
    }
}

#[test]
fn a_packet_of_another_length_is_refused() {
    for message in messages() {
        let mut bytes = message.to_bytes(TOKEN).to_vec();
        for length in 0..LOBBYPACKET {
            assert_eq!(Message::parse(&bytes[..length]), Err(Foreign::Other));
        }
        bytes.push(0);
        assert_eq!(Message::parse(&bytes), Err(Foreign::Other));
    }
}

#[test]
fn another_version_is_told_from_nonsense() {
    let other = Foreign::Version {
        kind: QUERY,
        token: TOKEN,
    };
    assert_eq!(with(&Message::Query, 8, 2), Err(other));
    assert_eq!(with(&Message::Query, 0, b'r'), Err(Foreign::Other));
}

#[test]
fn a_kind_there_is_not_is_refused() {
    assert_eq!(with(&Message::Query, 9, 0), Err(Foreign::Other));
    assert_eq!(with(&Message::Query, 9, 10), Err(Foreign::Other));
}

#[test]
fn something_behind_the_end_is_refused() {
    for message in messages() {
        assert_eq!(with(&message, LOBBYPACKET - 1, 1), Err(Foreign::Other));
    }
}

#[test]
fn a_name_that_can_not_be_drawn_is_refused() {
    let join = &messages()[0];
    // A small letter, the end of a line, and a letter after the end.
    for (at, byte) in [(18, b'r'), (18, b'\n'), (29, b'A')] {
        assert_eq!(with(join, at, byte), Err(Foreign::Other));
    }
}

#[test]
fn rules_there_are_not_are_refused() {
    let lobby = &messages()[3];
    // Skill, episode, map, deathmatch, options and players.
    for (at, byte) in [
        (22, 5),
        (23, 0),
        (23, 4),
        (24, 0),
        (24, 33),
        (25, 3),
        (26, 4),
        (27, 1),
        (27, 5),
    ] {
        assert_eq!(with(lobby, at, byte), Err(Foreign::Other), "{at} {byte}");
    }
}

#[test]
fn a_table_that_does_not_fit_together_is_refused() {
    let table = &messages()[4];
    // The player, how many others, and a port of 0.
    for (at, byte) in [(27, 0), (27, 4), (28, 0), (28, 3), (28, 255)] {
        assert_eq!(with(table, at, byte), Err(Foreign::Other), "{at} {byte}");
    }
}

#[test]
fn an_address_of_no_computer_is_refused() {
    for ip in [[0, 0, 0, 0], [255, 255, 255, 255], [224, 0, 0, 1]] {
        let others = vec![SocketAddrV4::new(Ipv4Addr::from(ip), 5029)];
        let table = Message::Table {
            round: 0,
            rules: RULES,
            player: 1,
            others,
        };
        assert_eq!(
            Message::parse(&table.to_bytes(TOKEN)),
            Err(Foreign::Other),
            "{ip:?}"
        );
    }
}

#[test]
fn a_game_with_more_players_than_it_wants_is_refused() {
    let game = messages().pop().unwrap();
    // Joined, wanted, and the port it is at.
    assert_eq!(with(&game, 37, 5), Err(Foreign::Other));
    assert_eq!(with(&game, 37, 0), Err(Foreign::Other));
    assert_eq!(with(&game, 38, 5), Err(Foreign::Other));
}
