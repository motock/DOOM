//! Packets over UDP, from this computer to itself.

use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::time::{Duration, Instant};

use rustdoom::net::game::Transport;
use rustdoom::net::packet::MAXPACKET;
use rustdoom::net::udp::{address, Udp, DOOMPORT};

fn local(port: u16) -> SocketAddrV4 {
    SocketAddrV4::new(Ipv4Addr::LOCALHOST, port)
}

/// Waits for a packet, which takes no time on one computer.
fn receive(udp: &mut Udp) -> Option<(usize, Vec<u8>)> {
    let start = Instant::now();
    let mut buffer = [0; MAXPACKET];
    while start.elapsed() < Duration::from_secs(2) {
        if let Some((node, length)) = udp.receive(&mut buffer).unwrap() {
            return Some((node, buffer[..length.min(MAXPACKET)].to_vec()));
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    None
}

/// Two that know each other. The port of one has to be known before it
/// is opened, and somebody else may have it by then.
fn pair() -> (Udp, Udp) {
    loop {
        let port = Udp::open(0, vec![]).unwrap().port().unwrap();
        let one = Udp::open(0, vec![local(port)]).unwrap();
        if let Ok(other) = Udp::open(port, vec![local(one.port().unwrap())]) {
            return (one, other);
        }
    }
}

#[test]
fn a_packet_arrives_with_the_number_of_its_sender() {
    let (mut one, mut other) = pair();
    one.send(1, &[1, 2, 3]);
    assert_eq!(receive(&mut other), Some((1, vec![1, 2, 3])));
}

#[test]
fn nothing_to_receive_is_no_error() {
    let (mut one, _other) = pair();
    assert_eq!(one.receive(&mut [0; MAXPACKET]).unwrap(), None);
}

#[test]
fn a_packet_from_another_port_of_the_same_computer_is_taken() {
    // The C game listens on one port and sends from another.
    let (mut one, _other) = pair();
    let sender = UdpSocket::bind(local(0)).unwrap();
    sender.send_to(&[7], local(one.port().unwrap())).unwrap();
    assert_eq!(receive(&mut one), Some((1, vec![7])));
}

#[test]
fn computers_at_one_address_are_told_apart_by_their_ports() {
    let first = Udp::open(0, vec![]).unwrap();
    let second = UdpSocket::bind(local(0)).unwrap();
    let others = vec![
        local(first.port().unwrap()),
        local(second.local_addr().unwrap().port()),
    ];
    let mut one = Udp::open(0, others).unwrap();
    second.send_to(&[7], local(one.port().unwrap())).unwrap();
    assert_eq!(receive(&mut one), Some((2, vec![7])));
}

#[test]
fn a_stranger_is_not_listened_to() {
    // The other computer is one that is not there (TEST-NET-1).
    let other = SocketAddrV4::new(Ipv4Addr::new(192, 0, 2, 1), DOOMPORT);
    let mut one = Udp::open(0, vec![other]).unwrap();
    let stranger = UdpSocket::bind(local(0)).unwrap();
    stranger.send_to(&[7], local(one.port().unwrap())).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(one.receive(&mut [0; MAXPACKET]).unwrap(), None);
}

#[test]
fn the_length_of_a_packet_that_is_too_long_shows_it() {
    let (mut one, mut other) = pair();
    one.send(1, &[9; 200]);
    let start = Instant::now();
    let mut buffer = [0; MAXPACKET];
    let length = loop {
        if let Some((_, length)) = other.receive(&mut buffer).unwrap() {
            break length;
        }
        assert!(start.elapsed() < Duration::from_secs(2));
    };
    assert!(length > MAXPACKET);
}

#[test]
fn a_packet_far_too_long_does_not_hide_the_one_after_it() {
    // Windows makes an error of a packet that is longer than the room
    // for it, and the game would end over one from anybody.
    let (mut one, mut other) = pair();
    one.send(1, &[9; 1000]);
    one.send(1, &[7]);
    let start = Instant::now();
    let mut buffer = [0; MAXPACKET];
    let mut lengths = Vec::new();
    while lengths.len() < 2 {
        if let Some((_, length)) = other.receive(&mut buffer).unwrap() {
            lengths.push(length);
        }
        assert!(start.elapsed() < Duration::from_secs(2));
    }
    assert_eq!(lengths, [1000, 1]);
}

#[test]
fn a_computer_that_is_gone_is_no_error() {
    let (mut one, other) = pair();
    drop(other);
    for _ in 0..20 {
        one.send(1, &[1]);
        std::thread::sleep(Duration::from_millis(1));
        assert_eq!(one.receive(&mut [0; MAXPACKET]).unwrap(), None);
    }
}

#[test]
fn a_port_that_is_taken_is_an_error() {
    let one = Udp::open(0, vec![]).unwrap();
    assert!(Udp::open(one.port().unwrap(), vec![]).is_err());
}

#[test]
fn an_address_has_the_port_of_the_game_unless_it_names_one() {
    assert_eq!(address("127.0.0.1"), Ok(local(5029)));
    assert_eq!(address("127.0.0.1:5030"), Ok(local(5030)));
}

#[test]
fn a_port_there_is_not_is_refused() {
    for name in [
        "127.0.0.1:",
        "127.0.0.1:0",
        "127.0.0.1:65536",
        "127.0.0.1:x",
    ] {
        assert_eq!(address(name), Err(format!("{name}: no such port")));
    }
}

#[test]
fn a_name_without_a_computer_is_refused() {
    let err = address("").unwrap_err();
    assert!(err.starts_with("couldn't find"), "{err}");
}

#[test]
fn a_port_without_a_computer_is_refused() {
    let err = address(":5030").unwrap_err();
    assert_eq!(err, "couldn't find a computer: \":5030\" names none");
}
