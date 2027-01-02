//! The start of a network game: the first player says what is played.
//!
//! The games "key" and "listener" in `tests/net/exchange.txt` are the C
//! game's start, as the first of three players and as the second of two
//! (see `tests/net_exchange.rs`).

use std::io;

use rustdoom::net::game::{NetGame, Table, Transport};
use rustdoom::net::packet::{Packet, SETUP};
use rustdoom::net::setup::{Arbitration, NetStart};
use rustdoom::play::Skill;

const E1M7: NetStart = NetStart {
    skill: Skill::Hard,
    episode: 1,
    map: 7,
    deathmatch: 1,
    nomonsters: true,
    respawn: false,
};

/// Gives the packets of the C game's lines, and keeps what it is given
/// to send as such lines.
struct Wire {
    comes: std::vec::IntoIter<String>,
    lines: Vec<String>,
}

impl Transport for Wire {
    fn send(&mut self, node: usize, packet: &[u8]) {
        let hex: String = packet.iter().map(|byte| format!("{byte:02x}")).collect();
        self.lines.push(format!("send {node} {hex}"));
    }

    fn receive(&mut self, buffer: &mut [u8]) -> io::Result<Option<(usize, usize)>> {
        let line = self.comes.next().unwrap_or("none".to_string());
        self.lines.push(line.clone());
        let Some(get) = line.strip_prefix("get ") else {
            return Ok(None);
        };
        let (node, hex) = get.split_once(' ').unwrap();
        for (i, byte) in buffer[..hex.len() / 2].iter_mut().enumerate() {
            *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap();
        }
        Ok(Some((node.parse().unwrap(), hex.len() / 2)))
    }
}

/// The lines of packets in a game of `tests/net/exchange.txt`.
fn lines(name: &str) -> Vec<String> {
    include_str!("net/exchange.txt")
        .split("game ")
        .find(|game| game.starts_with(name))
        .unwrap()
        .lines()
        .filter(|line| {
            ["send ", "get ", "none"]
                .iter()
                .any(|word| line.starts_with(word))
        })
        .map(str::to_string)
        .collect()
}

fn net(consoleplayer: usize, numnodes: usize, comes: Vec<String>) -> NetGame<Wire> {
    let table = Table {
        consoleplayer,
        numnodes,
        ticdup: 1,
        extratics: false,
    };
    let comes = comes.into_iter();
    NetGame::new(
        table,
        Wire {
            comes,
            lines: vec![],
        },
    )
}

/// A start that is not one of `E1M7`, for the others to begin with.
fn nothing_yet() -> NetStart {
    NetStart {
        skill: Skill::Baby,
        episode: 1,
        map: 1,
        deathmatch: 0,
        nomonsters: false,
        respawn: false,
    }
}

#[test]
fn the_first_player_tells_the_others_as_the_c_game_does() {
    let theirs = lines("key");
    let comes = theirs.iter().filter(|line| !line.starts_with("send"));
    let mut net = net(0, 3, comes.cloned().collect());
    let mut arbitration = Arbitration::new();
    let mut start = E1M7;
    while !arbitration.round(&mut net, &mut start).unwrap() {
        assert!(net.transport.lines.len() < theirs.len());
    }
    assert_eq!(net.transport.lines, theirs);
    assert_eq!(start, E1M7);
}

#[test]
fn the_others_take_what_they_are_told_as_the_c_game_does() {
    let theirs = lines("listener");
    let mut net = net(1, 2, theirs.clone());
    let mut arbitration = Arbitration::new();
    let mut start = nothing_yet();
    while !arbitration.round(&mut net, &mut start).unwrap() {
        assert!(net.transport.lines.len() < theirs.len());
    }
    assert_eq!(net.transport.lines, theirs);
    // startskill 4  deathmatch: 2  startmap: 5  startepisode: 2
    let told = NetStart {
        skill: Skill::Nightmare,
        episode: 2,
        map: 5,
        deathmatch: 2,
        nomonsters: false,
        respawn: true,
    };
    assert_eq!(start, told);
}

/// What the second player says to a setup packet.
fn answer(change: impl Fn(&mut Packet)) -> String {
    let mut packet = Packet {
        flags: SETUP,
        retransmitfrom: 3,
        starttic: 65,
        player: 110,
        ..Packet::default()
    };
    change(&mut packet);
    let hex: String = packet
        .to_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let mut net = net(1, 2, vec![format!("get 1 {hex}")]);
    let mut start = nothing_yet();
    match Arbitration::new().round(&mut net, &mut start) {
        Ok(started) => format!("{started}"),
        Err(err) => err.to_string(),
    }
}

#[test]
fn a_setup_packet_starts_the_game() {
    assert_eq!(answer(|_| {}), "true");
}

#[test]
fn another_packet_does_not_start_the_game() {
    assert_eq!(answer(|packet| packet.flags = 0), "false");
}

#[test]
fn another_version_is_refused() {
    assert_eq!(
        answer(|packet| packet.player = 109),
        "Different DOOM versions cannot play a net game!"
    );
}

#[test]
fn a_skill_there_is_not_is_refused() {
    assert_eq!(
        answer(|packet| packet.retransmitfrom = 5),
        "there is no skill 5"
    );
}

#[test]
fn an_episode_with_no_room_in_the_packet_is_refused() {
    let fourth = NetStart { episode: 4, ..E1M7 };
    assert_eq!(
        fourth.check().unwrap_err(),
        "episode 4 can not be played in a network game"
    );
}

#[test]
fn a_map_there_is_not_is_refused() {
    let none = NetStart { map: 33, ..E1M7 };
    assert_eq!(none.check().unwrap_err(), "there is no map 33");
}
