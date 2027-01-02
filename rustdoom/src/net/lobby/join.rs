//! A player who joins a game that somebody hosts.
//!
//! He asks four times a second, and the host answers. Once he has the
//! table he says so, in the same way, until the first packet of the game
//! itself comes: the host sends that again and again too.

use std::fmt;
use std::io;
use std::net::SocketAddrV4;

use super::packet::{Foreign, Message, Refusal};
use super::who::{new_token, Name, WadId};
use super::{Agreed, Link, MAXTAKEN, SILENCE};
use crate::net::packet::{Packet, MAXPACKET, SETUP};
use crate::net::setup::NetStart;
use crate::play::player::MAXPLAYERS;

/// The time between two packets to the host, in milliseconds.
pub const ASK: u32 = 250;

/// Why there is no game.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Ending {
    /// The host has never answered.
    NoAnswer,
    /// The host has stopped answering.
    Silent,
    /// The host does not want this player.
    Refused(Refusal),
    /// The host has given up.
    Closed,
}

impl fmt::Display for Ending {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ending::NoAnswer => write!(f, "nobody hosts a game there."),
            Ending::Silent => write!(f, "the host does not answer any more."),
            Ending::Refused(Refusal::Full) => write!(f, "the game has all its players."),
            Ending::Refused(Refusal::Version) => {
                write!(f, "the host has another version\nof this game.")
            }
            Ending::Refused(Refusal::Wad(name)) => {
                write!(f, "the host plays another wad file,\n{name}.")
            }
            Ending::Refused(Refusal::Loopback) => {
                write!(
                    f,
                    "join by the network address of the host,\nnot by 127.0.0.1."
                )
            }
            Ending::Closed => write!(f, "the host has called the game off."),
        }
    }
}

/// How the joining stands.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Step {
    /// There is something to wait for.
    Waiting,
    /// All are there, and the packets of the game have begun.
    Start(Agreed),
    Over(Ending),
}

/// Who is in the lobby, to be shown.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Seen {
    pub rules: NetStart,
    pub wanted: u8,
    /// The host is the first. Who is not there yet has no name.
    pub names: [Name; MAXPLAYERS],
}

pub struct Joiner {
    host: SocketAddrV4,
    token: u64,
    name: Name,
    wad: WadId,
    /// When the host was last asked.
    asked: Option<u32>,
    /// When he last answered, or was first asked.
    heard: Option<u32>,
    /// The last round that the host has told of.
    round: Option<u32>,
    seen: Option<Seen>,
    /// The table, if that round has one.
    table: Option<Agreed>,
}

impl Joiner {
    pub fn new(host: SocketAddrV4, name: Name, wad: WadId) -> Joiner {
        Joiner {
            host,
            token: new_token(),
            name,
            wad,
            asked: None,
            heard: None,
            round: None,
            seen: None,
            table: None,
        }
    }

    /// Who is there, as the host has last said.
    pub fn seen(&self) -> Option<&Seen> {
        self.seen.as_ref()
    }

    /// Whether all are there, and only the host's start is missing.
    pub fn starting(&self) -> bool {
        self.table.is_some()
    }

    /// Takes what has come, and asks again when it is time, at `now`, in
    /// milliseconds. What does not come from the host is passed over.
    pub fn turn(&mut self, link: &mut impl Link, now: u32) -> io::Result<Step> {
        for _ in 0..MAXTAKEN {
            let mut buffer = [0; MAXPACKET];
            let Some((from, length)) = link.receive(&mut buffer)? else {
                break;
            };
            let Some(bytes) = buffer.get(..length) else {
                continue;
            };
            if from != self.host {
                continue;
            }
            if let Some(step) = self.hear(bytes, now) {
                return Ok(step);
            }
        }

        if now.wrapping_sub(*self.heard.get_or_insert(now)) >= SILENCE {
            let ending = match self.round {
                Some(_) => Ending::Silent,
                None => Ending::NoAnswer,
            };
            return Ok(Step::Over(ending));
        }
        if self
            .asked
            .is_none_or(|asked| now.wrapping_sub(asked) >= ASK)
        {
            self.asked = Some(now);
            let message = match self.round.filter(|_| self.table.is_some()) {
                Some(round) => Message::Ready { round },
                None => Message::Join {
                    name: self.name,
                    wad: self.wad,
                },
            };
            link.send(self.host, &message.to_bytes(self.token));
        }
        Ok(Step::Waiting)
    }

    /// Tells the host that he goes. To be called a few times, since a
    /// packet can get lost.
    pub fn leave(&self, link: &mut impl Link) {
        link.send(self.host, &Message::Leave.to_bytes(self.token));
    }

    fn hear(&mut self, bytes: &[u8], now: u32) -> Option<Step> {
        let message = match Message::parse(bytes) {
            Ok((token, message)) if token == self.token => message,
            Err(Foreign::Version { token, .. }) if token == self.token => {
                Message::Refused(Refusal::Version)
            }
            _ => {
                // The host begins only when all have said that they have
                // the last table, so that is the one that counts. What
                // is played he says again in the next packet.
                let setup = Packet::parse(bytes).is_some_and(|packet| packet.flags & SETUP != 0);
                let agreed = self.table.as_ref().filter(|_| setup)?;
                return Some(Step::Start(agreed.clone()));
            }
        };
        match message {
            Message::Lobby {
                round,
                rules,
                wanted,
                names,
            } => {
                if !self.goes_on(round) {
                    return None;
                }
                self.seen = Some(Seen {
                    rules,
                    wanted,
                    names,
                });
                self.table = None;
            }
            Message::Table {
                round,
                rules,
                player,
                others,
            } => {
                let known = self.round == Some(round);
                if !self.goes_on(round) {
                    return None;
                }
                if !known {
                    // The host is to know at once.
                    self.asked = None;
                }
                self.table = Some(Agreed {
                    player: player as usize,
                    others: [self.host].into_iter().chain(others).collect(),
                    rules,
                });
            }
            Message::Refused(refusal) => return Some(Step::Over(Ending::Refused(refusal))),
            Message::Closed => return Some(Step::Over(Ending::Closed)),
            _ => return None,
        }
        self.heard = Some(now);
        None
    }

    /// Whether a round is the last one or a later one. Packets can
    /// overtake each other.
    fn goes_on(&mut self, round: u32) -> bool {
        let later = self
            .round
            .is_none_or(|last| round.wrapping_sub(last) as i32 >= 0);
        if later {
            self.round = Some(round);
        }
        later
    }
}
