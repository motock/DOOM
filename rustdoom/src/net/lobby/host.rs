//! The player who hosts a game: he lets the others in, gives them their
//! numbers, and tells each how to reach the rest.
//!
//! He sends nothing of his own accord, and answers each packet with one.
//! The others ask again and again, so that it does not matter when one
//! gets lost.

use std::io;
use std::net::SocketAddrV4;

use super::packet::{Foreign, GameInfo, Message, Refusal, JOIN, LOBBYPACKET};
use super::who::{Name, WadId};
use super::{Agreed, Link, MAXTAKEN, SILENCE};
use crate::net::setup::NetStart;
use crate::play::player::MAXPLAYERS;

/// What the host wants to play.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct HostSetup {
    pub name: Name,
    pub rules: NetStart,
    /// How many players, with the host: 2 to 4.
    pub players: usize,
}

/// A player who has joined.
struct Seat {
    address: SocketAddrV4,
    /// What he put into his first packet, and has to put into the
    /// others.
    token: u64,
    name: Name,
    /// When he last said something.
    heard: u32,
    /// Whether he has the table of this round.
    ready: bool,
}

pub struct Host {
    setup: HostSetup,
    wad: WadId,
    /// In the order of their numbers, from 1.
    seats: Vec<Seat>,
    /// One more whenever who is there changes.
    round: u32,
}

impl Host {
    /// # Panics
    ///
    /// If the number of players is not 2 to 4.
    pub fn new(setup: HostSetup, wad: WadId) -> Host {
        assert!((2..=MAXPLAYERS).contains(&setup.players));
        Host {
            setup,
            wad,
            seats: Vec::new(),
            round: 0,
        }
    }

    /// Who is there, the host first.
    pub fn names(&self) -> Vec<Name> {
        let others = self.seats.iter().map(|seat| seat.name);
        [self.setup.name].into_iter().chain(others).collect()
    }

    /// What those who look for a game are told. `port` is the one the
    /// lobby is at.
    pub fn info(&self, port: u16) -> GameInfo {
        GameInfo {
            port,
            name: self.setup.name,
            rules: self.setup.rules,
            joined: self.seats.len() as u8 + 1,
            wanted: self.setup.players as u8,
        }
    }

    fn full(&self) -> bool {
        self.seats.len() + 1 == self.setup.players
    }

    /// Takes what has come and answers it, at `now`, in milliseconds.
    /// Once all players are there and know of each other, this gives
    /// what they have agreed on, and the lobby is over: the first player
    /// of the game sends its setup packets next.
    pub fn turn(&mut self, link: &mut impl Link, now: u32) -> io::Result<Option<Agreed>> {
        for _ in 0..MAXTAKEN {
            let mut buffer = [0; LOBBYPACKET];
            let Some((from, length)) = link.receive(&mut buffer)? else {
                break;
            };
            let Some(bytes) = buffer.get(..length) else {
                continue;
            };
            match Message::parse(bytes) {
                Ok((token, message)) => {
                    if let Some(answer) = self.answer(from, token, message, now) {
                        link.send(from, &answer.to_bytes(token));
                    }
                }
                Err(Foreign::Version { kind: JOIN, token }) => {
                    let refused = Message::Refused(Refusal::Version);
                    link.send(from, &refused.to_bytes(token));
                }
                Err(_) => {}
            }
        }

        let before = self.seats.len();
        self.seats
            .retain(|seat| now.wrapping_sub(seat.heard) < SILENCE);
        if self.seats.len() != before {
            self.changed();
        }

        let agreed = self.full() && self.seats.iter().all(|seat| seat.ready);
        Ok(agreed.then(|| Agreed {
            player: 0,
            others: self.seats.iter().map(|seat| seat.address).collect(),
            rules: self.setup.rules,
        }))
    }

    /// Tells the others that there will be no game. To be called a few
    /// times, since a packet can get lost.
    pub fn close(&self, link: &mut impl Link) {
        for seat in &self.seats {
            link.send(seat.address, &Message::Closed.to_bytes(seat.token));
        }
    }

    /// The table of the round before is no longer right.
    fn changed(&mut self) {
        self.round = self.round.wrapping_add(1);
        for seat in &mut self.seats {
            seat.ready = false;
        }
    }

    fn answer(
        &mut self,
        from: SocketAddrV4,
        token: u64,
        message: Message,
        now: u32,
    ) -> Option<Message> {
        let seat = self.seats.iter().position(|seat| seat.address == from);
        if let Some(seat) = seat {
            // Else somebody has taken the place of another, or the
            // player has started again. He can join when the one before
            // has been silent for long enough.
            if self.seats[seat].token != token {
                return None;
            }
            self.seats[seat].heard = now;
        }
        match (message, seat) {
            (Message::Join { .. }, Some(seat)) => Some(self.state(seat)),
            (Message::Join { name, wad }, None) => {
                if let Some(refusal) = self.refusal(from, &wad) {
                    return Some(Message::Refused(refusal));
                }
                let name = if name.is_empty() {
                    Name::new("PLAYER")
                } else {
                    name
                };
                self.seats.push(Seat {
                    address: from,
                    token,
                    name,
                    heard: now,
                    ready: false,
                });
                self.changed();
                Some(self.state(self.seats.len() - 1))
            }
            (Message::Ready { round }, Some(seat)) => {
                if round == self.round && self.full() {
                    self.seats[seat].ready = true;
                }
                Some(self.state(seat))
            }
            (Message::Leave, Some(seat)) => {
                self.seats.remove(seat);
                self.changed();
                None
            }
            _ => None,
        }
    }

    fn refusal(&self, from: SocketAddrV4, wad: &WadId) -> Option<Refusal> {
        let local = from.ip().is_loopback();
        if wad.sum != self.wad.sum {
            Some(Refusal::Wad(self.wad.name))
        } else if self.full() {
            Some(Refusal::Full)
        } else if self
            .seats
            .iter()
            .any(|seat| seat.address.ip().is_loopback() != local)
        {
            Some(Refusal::Loopback)
        } else {
            None
        }
    }

    /// What the player of a seat is to know now: who is there, or, when
    /// all are, how to reach them.
    fn state(&self, seat: usize) -> Message {
        if self.full() {
            let others = self.seats.iter().enumerate();
            return Message::Table {
                round: self.round,
                rules: self.setup.rules,
                player: seat as u8 + 1,
                others: others
                    .filter(|&(other, _)| other != seat)
                    .map(|(_, other)| other.address)
                    .collect(),
            };
        }
        let mut names = [Name::default(); MAXPLAYERS];
        for (to, from) in names.iter_mut().zip(self.names()) {
            *to = from;
        }
        Message::Lobby {
            round: self.round,
            rules: self.setup.rules,
            wanted: self.setup.players as u8,
            names,
        }
    }
}
