//! The bytes of the packets of a network game.
//!
//! `tests/net/packets.txt` was written by `traces/packet.sh`, in which
//! `i_net.c` of the C game sends and gets a few.

use rustdoom::net::packet::{Packet, BACKUPTICS, EXIT, MAXPACKET, RETRANSMIT, SETUP};
use rustdoom::play::player::TicCmd;

/// The packets the C game sent, as `Send` in `traces/packet.c` is asked
/// for them.
fn sent() -> Vec<Packet> {
    let cmds = |count| {
        (0..count)
            .map(|i| TicCmd {
                forwardmove: (50 - 9 * i) as i8,
                sidemove: (-40 + 8 * i) as i8,
                angleturn: (-1280 + 300 * i) as i16,
                consistancy: (0x1234 - 0x1111 * i) as i16,
                chatchar: b'a' + i as u8,
                buttons: 0x81 + i as u8,
            })
            .collect()
    };
    let packet = |flags, retransmitfrom, starttic, player, count| Packet {
        flags,
        retransmitfrom,
        starttic,
        player,
        cmds: cmds(count),
    };
    vec![
        packet(SETUP, 3 | 0x20, 64 + 7, 110, 0),
        packet(0, 0, 200, 0, 1),
        packet(RETRANSMIT, 250, 255, 3, 12),
        packet(EXIT, 0, 0, 2, 0),
    ]
}

fn sent_by_the_c_game() -> Vec<Vec<u8>> {
    let hex = |line: &str| {
        (0..line.len() / 2)
            .map(|i| u8::from_str_radix(&line[2 * i..2 * i + 2], 16).unwrap())
            .collect()
    };
    include_str!("net/packets.txt")
        .lines()
        .filter_map(|line| line.strip_prefix("send "))
        .map(hex)
        .collect()
}

#[test]
fn packets_are_written_as_the_c_game_writes_them() {
    let ours: Vec<_> = sent().iter().map(Packet::to_bytes).collect();
    assert_eq!(ours, sent_by_the_c_game());
}

#[test]
fn packets_of_the_c_game_are_read() {
    let theirs: Vec<_> = sent_by_the_c_game()
        .iter()
        .map(|bytes| Packet::parse(bytes).unwrap())
        .collect();
    assert_eq!(theirs, sent());
}

#[test]
fn a_packet_cut_short_is_refused() {
    let full = sent()[2].to_bytes();
    assert_eq!(full.len(), MAXPACKET);
    for length in 0..full.len() {
        assert_eq!(Packet::parse(&full[..length]), None, "{length} bytes");
    }
}

#[test]
fn a_packet_with_something_after_it_is_refused() {
    let mut bytes = sent()[1].to_bytes();
    bytes.push(0);
    assert_eq!(Packet::parse(&bytes), None);
}

#[test]
fn a_packet_of_more_tics_than_are_kept_is_refused() {
    for count in [BACKUPTICS + 1, 255] {
        let mut bytes = vec![0; 8 + 8 * count];
        bytes[7] = count as u8;
        assert_eq!(Packet::parse(&bytes), None, "{count} tics");
    }
}

#[test]
fn a_packet_with_a_sum_is_refused() {
    // As the DOS game sends them.
    let mut bytes = sent()[1].to_bytes();
    bytes[3] = 1;
    assert_eq!(Packet::parse(&bytes), None);
}
