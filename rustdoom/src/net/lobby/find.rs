//! Games on the local network: those who look for one ask everybody,
//! and whoever hosts one answers.
//!
//! This has a port of its own, so that the question does not get to
//! games under way, those of the C game among them. Nobody listens there
//! but a host who waits for players.

use std::io;
use std::net::SocketAddrV4;

use super::packet::{Foreign, GameInfo, Message, LOBBYPACKET, QUERY};
use super::who::new_token;
use super::{Link, MAXTAKEN};
use crate::net::udp::DOOMPORT;

/// Where hosts are asked: the port before the one of the game.
pub const FINDPORT: u16 = 5028;
/// The most answers a host gives in a second. One who looks asks every
/// two seconds.
const MAXANSWERS: u32 = 20;
/// The time between two questions, in milliseconds.
pub const LOOK: u32 = 2000;
/// How long a game is kept that is not heard of any more: three
/// questions, of which two may have got lost.
pub const FORGET: u32 = 3 * LOOK + 500;
/// The most games that are kept: the menu has room for as many.
pub const MAXFOUND: usize = 6;

/// The host's side.
#[derive(Default)]
pub struct Answerer {
    /// When the second began that is counted, and the answers in it.
    second: Option<u32>,
    given: u32,
}

impl Answerer {
    pub fn new() -> Answerer {
        Answerer::default()
    }

    /// Answers those who have asked, at `now`, in milliseconds. An answer
    /// is as long as a question, and there are not many: nobody can use
    /// this to send much to somebody else.
    pub fn turn(&mut self, link: &mut impl Link, game: GameInfo, now: u32) -> io::Result<()> {
        if self
            .second
            .is_none_or(|second| now.wrapping_sub(second) >= 1000)
        {
            self.second = Some(now);
            self.given = 0;
        }
        for _ in 0..MAXTAKEN {
            let mut buffer = [0; LOBBYPACKET];
            let Some((from, length)) = link.receive(&mut buffer)? else {
                break;
            };
            let token = match buffer.get(..length).map(Message::parse) {
                Some(Ok((token, Message::Query))) => token,
                // So that he sees that there is a game.
                Some(Err(Foreign::Version { kind: QUERY, token })) => token,
                _ => continue,
            };
            if self.given < MAXANSWERS {
                self.given += 1;
                link.send(from, &Message::Game(game).to_bytes(token));
            }
        }
        Ok(())
    }
}

/// A game that was found.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Found {
    /// Who has answered.
    from: SocketAddrV4,
    heard: u32,
    /// What it is, if it is of this version.
    pub game: Option<GameInfo>,
}

impl Found {
    /// Where to join it. One of another version may be anywhere, but is
    /// most likely where the game has its port.
    pub fn address(&self) -> SocketAddrV4 {
        let port = self.game.map_or(DOOMPORT, |game| game.port);
        SocketAddrV4::new(*self.from.ip(), port)
    }
}

/// The side of one who looks for a game.
pub struct Finder {
    /// Whom to ask: an address of all computers of a network, or of one.
    targets: Vec<SocketAddrV4>,
    token: u64,
    asked: Option<u32>,
    found: Vec<Found>,
}

impl Finder {
    pub fn new(targets: Vec<SocketAddrV4>) -> Finder {
        Finder {
            targets,
            token: new_token(),
            asked: None,
            found: Vec::new(),
        }
    }

    /// The games there are, in the order in which they were found.
    pub fn found(&self) -> &[Found] {
        &self.found
    }

    /// Asks when it is time, takes the answers, and forgets who does not
    /// answer any more, at `now`, in milliseconds.
    pub fn turn(&mut self, link: &mut impl Link, now: u32) -> io::Result<()> {
        if self
            .asked
            .is_none_or(|asked| now.wrapping_sub(asked) >= LOOK)
        {
            self.asked = Some(now);
            for &target in &self.targets {
                link.send(target, &Message::Query.to_bytes(self.token));
            }
        }
        for _ in 0..MAXTAKEN {
            let mut buffer = [0; LOBBYPACKET];
            let Some((from, length)) = link.receive(&mut buffer)? else {
                break;
            };
            let game = match buffer.get(..length).map(Message::parse) {
                Some(Ok((token, Message::Game(game)))) if token == self.token => Some(game),
                Some(Err(Foreign::Version { token, .. })) if token == self.token => None,
                _ => continue,
            };
            let found = Found {
                from,
                heard: now,
                game,
            };
            match self.found.iter().position(|old| old.from == from) {
                Some(old) => self.found[old] = found,
                None if self.found.len() < MAXFOUND => self.found.push(found),
                None => {}
            }
        }
        self.found
            .retain(|found| now.wrapping_sub(found.heard) < FORGET);
        Ok(())
    }
}
