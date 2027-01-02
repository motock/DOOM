//! Looking for games on the local network.

mod common;

use std::collections::VecDeque;
use std::io;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::{Duration, Instant};

use common::lobby::{lan, RULES};
use rustdoom::net::lobby::find::{Answerer, Finder, FINDPORT, FORGET, LOOK, MAXFOUND};
use rustdoom::net::lobby::packet::{GameInfo, Message, LOBBYPACKET};
use rustdoom::net::lobby::who::Name;
use rustdoom::net::lobby::Link;
use rustdoom::net::udp::Port;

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

fn game(name: &str) -> GameInfo {
    GameInfo {
        port: 5029,
        name: Name::new(name),
        rules: RULES,
        joined: 1,
        wanted: 4,
    }
}

/// What a host answers to so many packets at once.
fn answers(packet: &[u8], times: usize) -> Vec<(SocketAddrV4, Vec<u8>)> {
    let mut link = Filled {
        comes: vec![(lan(2), packet.to_vec()); times].into(),
        ..Filled::default()
    };
    let mut answerer = Answerer::new();
    answerer.turn(&mut link, game("HOST"), 0).unwrap();
    link.sent
}

#[test]
fn a_question_is_answered_to_the_one_who_asks() {
    let sent = answers(&Message::Query.to_bytes(7), 1);
    let answer = Message::Game(game("HOST")).to_bytes(7).to_vec();
    assert_eq!(sent, [(lan(2), answer)]);
}

#[test]
fn an_answer_is_not_longer_than_the_question() {
    let question = Message::Query.to_bytes(7);
    assert_eq!(answers(&question, 1)[0].1.len(), question.len());
}

#[test]
fn only_a_question_is_answered() {
    let mut cut = Message::Query.to_bytes(7).to_vec();
    cut.pop();
    let mut other = Message::Closed.to_bytes(7).to_vec();
    other[8] += 1;
    for packet in [
        cut,
        other,
        vec![],
        vec![b'R'; 5000],
        Message::Leave.to_bytes(7).to_vec(),
        Message::Game(game("HOST")).to_bytes(7).to_vec(),
    ] {
        assert!(answers(&packet, 1).is_empty(), "{packet:?}");
    }
}

#[test]
fn a_question_of_another_version_is_answered() {
    let mut question = Message::Query.to_bytes(7);
    question[8] += 1;
    assert_eq!(answers(&question, 1).len(), 1);
}

#[test]
fn there_are_not_many_answers_in_a_second() {
    let question = Message::Query.to_bytes(7).to_vec();
    let mut link = Filled::default();
    let mut answerer = Answerer::new();
    for ms in 0..1999 {
        link.comes.push_back((lan(2), question.clone()));
        answerer.turn(&mut link, game("HOST"), ms).unwrap();
    }
    assert_eq!(link.sent.len(), 40);
}

/// One who looks, and what has come to him.
fn looking() -> (Finder, Filled, u64) {
    let everybody = SocketAddrV4::new(Ipv4Addr::BROADCAST, FINDPORT);
    let mut finder = Finder::new(vec![everybody]);
    let mut link = Filled::default();
    finder.turn(&mut link, 0).unwrap();
    let (to, question) = link.sent.pop().unwrap();
    assert_eq!(to, everybody);
    let (token, message) = Message::parse(&question).unwrap();
    assert_eq!(message, Message::Query);
    (finder, link, token)
}

fn answer(link: &mut Filled, last: u8, name: &str, token: u64) {
    let bytes = Message::Game(game(name)).to_bytes(token);
    link.comes.push_back((lan(last), bytes.to_vec()));
}

fn names(finder: &Finder) -> Vec<String> {
    let found = finder.found().iter();
    found.map(|f| f.game.unwrap().name.to_string()).collect()
}

#[test]
fn games_that_answer_are_listed_once() {
    let (mut finder, mut link, token) = looking();
    answer(&mut link, 2, "ANNA", token);
    answer(&mut link, 3, "BOB", token);
    answer(&mut link, 2, "ANNA", token);
    finder.turn(&mut link, 10).unwrap();
    assert_eq!(names(&finder), ["ANNA", "BOB"]);
    let address = SocketAddrV4::new(*lan(2).ip(), 5029);
    assert_eq!(finder.found()[0].address(), address);
}

#[test]
fn the_question_is_asked_again() {
    let (mut finder, mut link, _) = looking();
    finder.turn(&mut link, LOOK - 1).unwrap();
    assert!(link.sent.is_empty());
    finder.turn(&mut link, LOOK).unwrap();
    assert_eq!(link.sent.len(), 1);
}

#[test]
fn a_game_that_does_not_answer_any_more_is_forgotten() {
    let (mut finder, mut link, token) = looking();
    answer(&mut link, 2, "ANNA", token);
    finder.turn(&mut link, 0).unwrap();
    answer(&mut link, 3, "BOB", token);
    finder.turn(&mut link, 1000).unwrap();
    finder.turn(&mut link, FORGET).unwrap();
    assert_eq!(names(&finder), ["BOB"]);
}

#[test]
fn an_answer_nobody_asked_for_is_not_listed() {
    let (mut finder, mut link, token) = looking();
    answer(&mut link, 2, "ANNA", token ^ 1);
    link.comes.push_back((lan(3), vec![0; LOBBYPACKET]));
    finder.turn(&mut link, 0).unwrap();
    assert!(finder.found().is_empty());
}

#[test]
fn a_game_of_another_version_is_listed_without_what_it_is() {
    let (mut finder, mut link, token) = looking();
    let mut bytes = Message::Game(game("ANNA")).to_bytes(token).to_vec();
    bytes[8] += 1;
    link.comes.push_back((lan(2), bytes));
    finder.turn(&mut link, 0).unwrap();
    assert_eq!(finder.found()[0].game, None);
    let address = SocketAddrV4::new(*lan(2).ip(), 5029);
    assert_eq!(finder.found()[0].address(), address);
}

#[test]
fn the_list_does_not_grow_without_end() {
    let (mut finder, mut link, token) = looking();
    for last in 0..60 {
        answer(&mut link, last, "GAME", token);
    }
    finder.turn(&mut link, 0).unwrap();
    assert_eq!(finder.found().len(), MAXFOUND);
}

#[test]
fn several_games_on_this_computer_are_found_over_udp() {
    // Each on a port the system chooses, for a real one can be had only
    // once.
    let mut hosts: Vec<_> = ["ANNA", "BOB"]
        .map(|name| (Port::open(0).unwrap(), Answerer::new(), game(name)))
        .into();
    let targets = hosts.iter().map(|(port, _, _)| {
        let number = port.number().unwrap();
        SocketAddrV4::new(Ipv4Addr::LOCALHOST, number)
    });
    let mut finder = Finder::new(targets.collect());
    let mut port = Port::open(0).unwrap();
    let begin = Instant::now();
    while finder.found().len() < 2 {
        assert!(begin.elapsed() < Duration::from_secs(20), "not found");
        let ms = begin.elapsed().as_millis() as u32;
        finder.turn(&mut port, ms).unwrap();
        for (port, answerer, game) in &mut hosts {
            answerer.turn(port, *game, ms).unwrap();
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let mut names = names(&finder);
    names.sort();
    assert_eq!(names, ["ANNA", "BOB"]);
}

/// Over the real network, which a machine that only builds may not
/// have: `cargo test --test lobby_find -- --ignored`. It fails too where
/// a firewall keeps packets from this program.
#[test]
#[ignore = "needs a network that carries broadcasts, and no firewall"]
fn a_game_is_found_by_asking_everybody() {
    let mut host = Port::open(FINDPORT).unwrap();
    let mut answerer = Answerer::new();
    let mut port = Port::open(0).unwrap();
    port.allow_broadcast().unwrap();
    let everybody = SocketAddrV4::new(Ipv4Addr::BROADCAST, FINDPORT);
    let mut finder = Finder::new(vec![everybody]);
    let begin = Instant::now();
    while finder.found().is_empty() {
        assert!(begin.elapsed() < Duration::from_secs(10), "not found");
        let ms = begin.elapsed().as_millis() as u32;
        finder.turn(&mut port, ms).unwrap();
        answerer.turn(&mut host, game("HOST"), ms).unwrap();
        std::thread::sleep(Duration::from_millis(1));
    }
    println!("{:?}", finder.found()[0].address());
}
