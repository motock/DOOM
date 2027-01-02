//! A lobby and the start of the game after it over UDP, from this
//! computer to itself.

mod common;

use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::time::{Duration, Instant};

use common::lobby::{wad, RULES};
use rustdoom::net::game::NetGame;
use rustdoom::net::lobby::host::{Host, HostSetup};
use rustdoom::net::lobby::join::{Joiner, Step};
use rustdoom::net::lobby::packet::{Message, LOBBYPACKET};
use rustdoom::net::lobby::who::Name;
use rustdoom::net::lobby::{Agreed, Link};
use rustdoom::net::setup::{Arbitration, NetStart};
use rustdoom::net::udp::{Port, Udp};

/// No test takes a tenth of it.
const TIME: Duration = Duration::from_secs(20);

fn here(port: &Port) -> SocketAddrV4 {
    SocketAddrV4::new(Ipv4Addr::LOCALHOST, port.number().unwrap())
}

/// The start of one computer's game.
struct Starting {
    net: NetGame<Udp>,
    arbitration: Arbitration,
    start: NetStart,
    started: bool,
}

impl Starting {
    fn new(port: Port, agreed: &Agreed) -> Starting {
        Starting {
            net: NetGame::new(agreed.table(), Udp::over(port, agreed.others.clone())),
            arbitration: Arbitration::new(),
            start: agreed.rules,
            started: false,
        }
    }

    fn turn(&mut self) {
        if !self.started {
            let round = self.arbitration.round(&mut self.net, &mut self.start);
            self.started = round.unwrap();
            if self.started {
                // The packet of a first tic: this player has started.
                self.net.send_exit();
            }
        }
    }
}

#[test]
fn a_lobby_becomes_a_game_on_the_same_ports() {
    let begin = Instant::now();
    let ms = || begin.elapsed().as_millis() as u32;
    let setup = HostSetup {
        name: Name::new("HOST"),
        rules: RULES,
        players: 3,
    };
    let mut host = Host::new(setup, wad());
    let mut host_port = Port::open(0).unwrap();
    let host_address = here(&host_port);
    let mut joiners: Vec<_> = (0..2)
        .map(|_| {
            let joiner = Joiner::new(host_address, Name::new("JOINER"), wad());
            (joiner, Port::open(0).unwrap(), Step::Waiting)
        })
        .collect();
    let addresses: Vec<_> = joiners.iter().map(|(_, port, _)| here(port)).collect();

    let agreed = loop {
        assert!(begin.elapsed() < TIME, "no game");
        for (joiner, port, step) in &mut joiners {
            *step = joiner.turn(port, ms()).unwrap();
        }
        if let Some(agreed) = host.turn(&mut host_port, ms()).unwrap() {
            break agreed;
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    // Their ports tell them apart.
    let mut others = agreed.others.clone();
    others.sort();
    let mut sorted = addresses.clone();
    sorted.sort();
    assert_eq!(others, sorted);

    let mut games = vec![Starting::new(host_port, &agreed)];
    while games.len() < 3 || games.iter().any(|game| !game.started) {
        assert!(begin.elapsed() < TIME, "no start");
        games.iter_mut().for_each(Starting::turn);
        let mut waiting = Vec::new();
        for (mut joiner, mut port, _) in joiners {
            match joiner.turn(&mut port, ms()).unwrap() {
                Step::Start(agreed) => games.push(Starting::new(port, &agreed)),
                step => waiting.push((joiner, port, step)),
            }
        }
        joiners = waiting;
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(games.iter().all(|game| game.start == RULES));
}

#[test]
fn a_packet_of_the_lobby_that_comes_late_does_not_disturb_the_game() {
    let sender = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = Port::open(0).unwrap();
    let to = here(&port);
    let agreed = Agreed {
        player: 1,
        others: vec![SocketAddrV4::new(
            Ipv4Addr::LOCALHOST,
            sender.local_addr().unwrap().port(),
        )],
        rules: RULES,
    };
    let mut game = Starting::new(port, &agreed);
    sender.send_to(&Message::Closed.to_bytes(1), to).unwrap();
    for _ in 0..20 {
        game.turn();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!game.started);

    let setup = rustdoom::net::packet::Packet {
        flags: rustdoom::net::packet::SETUP,
        retransmitfrom: 3,
        starttic: 65,
        player: 110,
        ..Default::default()
    };
    sender.send_to(&setup.to_bytes(), to).unwrap();
    let begin = Instant::now();
    while !game.started {
        assert!(begin.elapsed() < TIME);
        game.turn();
    }
}

#[test]
fn the_length_of_a_packet_that_is_too_long_shows_it() {
    let sender = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let mut port = Port::open(0).unwrap();
    sender.send_to(&[9; 5000], here(&port)).unwrap();
    let begin = Instant::now();
    let length = loop {
        if let Some((_, length)) = port.receive(&mut [0; LOBBYPACKET]).unwrap() {
            break length;
        }
        assert!(begin.elapsed() < TIME);
    };
    assert_eq!(length, 5000);
}

#[test]
fn nobody_to_send_to_is_no_error() {
    let gone = here(&Port::open(0).unwrap());
    let mut port = Port::open(0).unwrap();
    for _ in 0..20 {
        port.send(gone, &[1]);
        std::thread::sleep(Duration::from_millis(1));
        assert_eq!(port.receive(&mut [0; LOBBYPACKET]).unwrap(), None);
    }
}
