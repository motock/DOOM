//! Packets made at random and packets with bytes changed, for all who
//! listen before a game: nothing that comes may stop the program, get
//! more out than was sent in, or make lists grow.
//!
//! Each case is made from a number, its seed, and a failure names it:
//!
//!     FUZZ_SEED=1234 FUZZ_CASES=1 cargo test --test lobby_fuzz
//!
//! plays that one again.

use std::io;
use std::net::{Ipv4Addr, SocketAddrV4};

use rustdoom::net::lobby::find::{Answerer, Finder, MAXFOUND};
use rustdoom::net::lobby::host::{Host, HostSetup};
use rustdoom::net::lobby::join::{Joiner, Step};
use rustdoom::net::lobby::packet::{GameInfo, Message, Refusal, LOBBYPACKET};
use rustdoom::net::lobby::who::{Name, WadId};
use rustdoom::net::lobby::{Link, MAXTAKEN};
use rustdoom::net::packet::{Packet, SETUP};
use rustdoom::net::setup::NetStart;
use rustdoom::play::Skill;

const RULES: NetStart = NetStart {
    skill: Skill::Hard,
    episode: 1,
    map: 7,
    deathmatch: 1,
    nomonsters: false,
    respawn: false,
};
/// Turns in each case, and the most packets that come in one.
const TURNS: u32 = 40;
const MANY: usize = 100;

/// Numbers that look random and are the same each time (xorshift).
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % limit
    }
}

/// A link on which some others send whatever comes to them. They know
/// the last token that was sent, as one who listens in would.
struct Noise {
    numbers: Numbers,
    token: u64,
    /// How many packets come in this turn, have come, and have gone.
    left: usize,
    taken: usize,
    sent: usize,
}

impl Noise {
    fn new(seed: u64) -> Noise {
        Noise {
            numbers: Numbers((seed + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15)),
            token: 0,
            left: 0,
            taken: 0,
            sent: 0,
        }
    }

    /// What comes before the next turn.
    fn fill(&mut self) {
        self.left = self.numbers.below(MANY);
        (self.taken, self.sent) = (0, 0);
    }

    fn address(&mut self) -> SocketAddrV4 {
        let last = self.numbers.below(6) as u8;
        SocketAddrV4::new(Ipv4Addr::new(192, 168, 0, last + 1), 50000)
    }

    fn message(&mut self) -> Message {
        let name = Name::new("ANNA");
        let wad = WadId { name, sum: 1 };
        let round = self.numbers.below(4) as u32;
        match self.numbers.below(11) {
            0 | 1 => Message::Join { name, wad },
            2 => Message::Ready { round },
            3 => Message::Leave,
            4 => Message::Lobby {
                round,
                rules: RULES,
                wanted: 3,
                names: [name, name, Name::default(), Name::default()],
            },
            5 | 6 => Message::Table {
                round,
                rules: RULES,
                player: 1,
                others: vec![self.address()],
            },
            7 => Message::Refused(Refusal::Full),
            8 => Message::Closed,
            9 => Message::Query,
            _ => Message::Game(GameInfo {
                port: 50000,
                name,
                rules: RULES,
                joined: 1,
                wanted: 4,
            }),
        }
    }

    fn packet(&mut self) -> Vec<u8> {
        let way = self.numbers.below(8);
        if way == 0 {
            let length = self.numbers.below(300);
            return (0..length).map(|_| self.numbers.below(256) as u8).collect();
        }
        if way == 1 {
            let setup = Packet {
                flags: SETUP,
                ..Packet::default()
            };
            return setup.to_bytes();
        }
        let token = if self.numbers.below(4) == 0 {
            7
        } else {
            self.token
        };
        let mut packet = self.message().to_bytes(token).to_vec();
        for _ in 0..[0, 0, 1, 4][self.numbers.below(4)] {
            let at = self.numbers.below(packet.len());
            packet[at] = self.numbers.below(256) as u8;
        }
        if way == 2 {
            packet.truncate(self.numbers.below(LOBBYPACKET));
        }
        packet
    }
}

impl Link for Noise {
    fn send(&mut self, _to: SocketAddrV4, packet: &[u8]) {
        assert_eq!(packet.len(), LOBBYPACKET);
        let (token, _) = Message::parse(packet).expect("a whole packet");
        self.token = token;
        self.sent += 1;
    }

    fn receive(&mut self, buffer: &mut [u8]) -> io::Result<Option<(SocketAddrV4, usize)>> {
        if self.left == 0 {
            return Ok(None);
        }
        self.left -= 1;
        self.taken += 1;
        let packet = self.packet();
        let length = packet.len().min(buffer.len());
        buffer[..length].copy_from_slice(&packet[..length]);
        Ok(Some((self.address(), packet.len())))
    }
}

fn number(name: &str, otherwise: u64) -> u64 {
    std::env::var(name).map_or(otherwise, |text| text.parse().unwrap())
}

/// Plays each case, and says which it was when one fails.
fn cases(case: impl Fn(&mut Noise) + std::panic::RefUnwindSafe) {
    let first = number("FUZZ_SEED", 0);
    for seed in first..first + number("FUZZ_CASES", 500) {
        let played = std::panic::catch_unwind(|| case(&mut Noise::new(seed)));
        assert!(played.is_ok(), "FUZZ_SEED={seed}");
    }
}

fn name() -> Name {
    Name::new("HOST")
}

fn wad() -> WadId {
    WadId {
        name: name(),
        sum: 1,
    }
}

#[test]
fn a_host_stands_any_packet() {
    cases(|noise| {
        let setup = HostSetup {
            name: name(),
            rules: RULES,
            players: 4,
        };
        let mut host = Host::new(setup, wad());
        for turn in 0..TURNS {
            noise.fill();
            let agreed = host.turn(noise, turn * 300).unwrap();
            assert!(noise.taken <= MAXTAKEN);
            // One answer to each at most.
            assert!(noise.sent <= noise.taken);
            assert!(host.names().len() <= 4);
            if let Some(agreed) = agreed {
                assert_eq!((agreed.player, agreed.others.len()), (0, 3));
                return;
            }
        }
    });
}

#[test]
fn one_who_joins_stands_any_packet() {
    cases(|noise| {
        let address = SocketAddrV4::new(Ipv4Addr::new(192, 168, 0, 1), 50000);
        let mut joiner = Joiner::new(address, name(), wad());
        for turn in 0..TURNS {
            noise.fill();
            let step = joiner.turn(noise, turn * 300).unwrap();
            assert!(noise.taken <= MAXTAKEN);
            assert!(noise.sent <= noise.taken + 1);
            match step {
                Step::Waiting => {}
                Step::Start(agreed) => {
                    assert!(agreed.table().check().is_ok());
                    assert!(agreed.rules.check().is_ok());
                    assert_eq!(agreed.others[0], address);
                    return;
                }
                Step::Over(ending) => {
                    assert!(!ending.to_string().is_empty());
                    return;
                }
            }
        }
    });
}

#[test]
fn one_who_looks_for_games_stands_any_packet() {
    cases(|noise| {
        let everybody = SocketAddrV4::new(Ipv4Addr::BROADCAST, 5028);
        let mut finder = Finder::new(vec![everybody]);
        for turn in 0..TURNS {
            noise.fill();
            finder.turn(noise, turn * 300).unwrap();
            assert!(noise.taken <= MAXTAKEN);
            // Nothing that comes is answered.
            assert!(noise.sent <= 1);
            assert!(finder.found().len() <= MAXFOUND);
        }
    });
}

#[test]
fn one_who_answers_questions_stands_any_packet() {
    cases(|noise| {
        let mut answerer = Answerer::new();
        let game = GameInfo {
            port: 50000,
            name: name(),
            rules: RULES,
            joined: 1,
            wanted: 4,
        };
        let mut sent = 0;
        for turn in 0..TURNS {
            noise.fill();
            answerer.turn(noise, game, turn * 25).unwrap();
            assert!(noise.taken <= MAXTAKEN);
            assert!(noise.sent <= noise.taken);
            sent += noise.sent;
        }
        // In one second, which may be parts of two.
        assert!(sent <= 40);
    });
}
