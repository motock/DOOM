//! The packets with which players find each other. They go over the
//! same port as those of the game and can not be taken for them: those
//! start with a number of which 28 bits are 0, and these with a word.
//!
//! Every packet has the same length, so that no answer is longer than
//! what asked for it, and nobody can have a flood sent to somebody else.
//!
//! What comes from the network is not to be trusted. A packet is taken
//! only when it is, byte for byte, one that this game would write.

use std::net::{Ipv4Addr, SocketAddrV4};

use super::who::{Name, WadId};
use crate::net::setup::NetStart;
use crate::play::player::MAXPLAYERS;
use crate::play::Skill;

/// How every packet starts. The C game takes the last letter as a
/// number of tics, which is more than it has room for.
const MAGIC: [u8; 8] = *b"RUSTDOOM";
/// One more whenever a packet here, or what the game makes of the same
/// commands, changes. The magic, this, the kind, the token and the
/// length of a packet stay where they are, and so do the two kinds
/// below, so that two versions can tell each other what is wrong.
pub const LOBBYVERSION: u8 = 1;
/// The kind of [`Message::Join`].
pub const JOIN: u8 = 1;
/// The kind of [`Message::Query`].
pub const QUERY: u8 = 8;
/// The length of every packet.
pub const LOBBYPACKET: usize = 96;

/// Why a player is not let in.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Refusal {
    /// The game has all its players.
    Full,
    /// He has another version of the game.
    Version,
    /// He has another WAD file than this one.
    Wad(Name),
    /// One player has come by 127.0.0.1, which another computer can not
    /// send to, and one from another computer.
    Loopback,
}

/// What a game is, as it is told to those who look for one.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct GameInfo {
    /// Where to join it, at the address this came from.
    pub port: u16,
    /// Of the player who hosts it.
    pub name: Name,
    pub rules: NetStart,
    pub joined: u8,
    pub wanted: u8,
}

/// The packets.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Message {
    /// To the host, again and again: a player wants in, or is still
    /// there.
    Join {
        name: Name,
        wad: WadId,
    },
    /// To the host: he has the table of this round.
    Ready {
        round: u32,
    },
    /// To the host: he goes.
    Leave,
    /// From the host: he is in, and this is who is there. The first is
    /// the host. Who is not there yet has no name.
    Lobby {
        /// One more each time who is there changes, so that a packet that
        /// was overtaken by a later one is known.
        round: u32,
        rules: NetStart,
        wanted: u8,
        names: [Name; MAXPLAYERS],
    },
    /// From the host: all are there, and this is how to reach them.
    Table {
        round: u32,
        rules: NetStart,
        /// His number, from 1: the host has 0.
        player: u8,
        /// The players beside the host and him, in order.
        others: Vec<SocketAddrV4>,
    },
    Refused(Refusal),
    /// From the host: the game is not to be.
    Closed,
    /// To everyone: who has a game?
    Query,
    /// The answer.
    Game(GameInfo),
}

/// What is not a packet for this game.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Foreign {
    /// Of another version. Only one that asks for something may be
    /// answered, or two games could answer each other without end.
    Version {
        kind: u8,
        token: u64,
    },
    Other,
}

/// Writes a packet.
struct Writer {
    bytes: [u8; LOBBYPACKET],
    at: usize,
}

impl Writer {
    fn put(&mut self, bytes: &[u8]) {
        self.bytes[self.at..self.at + bytes.len()].copy_from_slice(bytes);
        self.at += bytes.len();
    }

    fn rules(&mut self, rules: &NetStart) {
        self.put(&[
            rules.skill as u8,
            rules.episode as u8,
            rules.map as u8,
            rules.deathmatch as u8,
            rules.nomonsters as u8 | (rules.respawn as u8) << 1,
        ]);
    }
}

/// Reads the fields of a packet, which has room for all there are.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (taken, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*taken)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take().map(|[byte]| byte)
    }

    fn name(&mut self) -> Option<Name> {
        self.take().and_then(Name::from_bytes)
    }

    fn rules(&mut self) -> Option<NetStart> {
        let [skill, episode, map, deathmatch, options] = self.take()?;
        let rules = NetStart {
            skill: Skill::from_number(skill as i32)?,
            episode: episode as i32,
            map: map as i32,
            deathmatch: deathmatch as i32,
            nomonsters: options & 1 != 0,
            respawn: options & 2 != 0,
        };
        (rules.check().is_ok() && deathmatch <= 2).then_some(rules)
    }

    fn wanted(&mut self) -> Option<u8> {
        self.byte()
            .filter(|&wanted| (2..=MAXPLAYERS as u8).contains(&wanted))
    }

    /// An address one computer can have.
    fn address(&mut self) -> Option<SocketAddrV4> {
        let ip = Ipv4Addr::from(self.take::<4>()?);
        let port = u16::from_be_bytes(self.take()?);
        let none = ip.is_unspecified() || ip.is_broadcast() || ip.is_multicast() || port == 0;
        (!none).then_some(SocketAddrV4::new(ip, port))
    }
}

impl Message {
    /// The packet, with the token of whoever asks or asked.
    pub fn to_bytes(&self, token: u64) -> [u8; LOBBYPACKET] {
        let mut out = Writer {
            bytes: [0; LOBBYPACKET],
            at: 0,
        };
        out.put(&MAGIC);
        out.put(&[LOBBYVERSION, self.kind()]);
        out.put(&token.to_be_bytes());
        match self {
            Message::Join { name, wad } => {
                out.put(&name.to_bytes());
                out.put(&wad.name.to_bytes());
                out.put(&wad.sum.to_be_bytes());
            }
            Message::Ready { round } => out.put(&round.to_be_bytes()),
            Message::Lobby {
                round,
                rules,
                wanted,
                names,
            } => {
                out.put(&round.to_be_bytes());
                out.rules(rules);
                out.put(&[*wanted]);
                for name in names {
                    out.put(&name.to_bytes());
                }
            }
            Message::Table {
                round,
                rules,
                player,
                others,
            } => {
                out.put(&round.to_be_bytes());
                out.rules(rules);
                out.put(&[*player, others.len() as u8]);
                for other in others {
                    out.put(&other.ip().octets());
                    out.put(&other.port().to_be_bytes());
                }
            }
            Message::Refused(refusal) => match refusal {
                Refusal::Full => out.put(&[0]),
                Refusal::Version => out.put(&[1]),
                Refusal::Wad(name) => {
                    out.put(&[2]);
                    out.put(&name.to_bytes());
                }
                Refusal::Loopback => out.put(&[3]),
            },
            Message::Game(game) => {
                out.put(&game.port.to_be_bytes());
                out.put(&game.name.to_bytes());
                out.rules(&game.rules);
                out.put(&[game.joined, game.wanted]);
            }
            Message::Leave | Message::Closed | Message::Query => {}
        }
        out.bytes
    }

    fn kind(&self) -> u8 {
        match self {
            Message::Join { .. } => JOIN,
            Message::Ready { .. } => 2,
            Message::Leave => 3,
            Message::Lobby { .. } => 4,
            Message::Table { .. } => 5,
            Message::Refused(_) => 6,
            Message::Closed => 7,
            Message::Query => QUERY,
            Message::Game(_) => 9,
        }
    }

    /// The token and the message, if this is a packet that
    /// [`Message::to_bytes`] can have written.
    pub fn parse(bytes: &[u8]) -> Result<(u64, Message), Foreign> {
        let mut read = Reader(bytes);
        if bytes.len() != LOBBYPACKET || read.take() != Some(MAGIC) {
            return Err(Foreign::Other);
        }
        let head = (read.byte(), read.byte(), read.take());
        let (Some(version), Some(kind), Some(token)) = head else {
            return Err(Foreign::Other);
        };
        let token = u64::from_be_bytes(token);
        if version != LOBBYVERSION {
            return Err(Foreign::Version { kind, token });
        }
        // What is left over, in numbers as well as behind the last, has
        // to be 0.
        Message::read(kind, read)
            .filter(|message| message.to_bytes(token) == bytes)
            .map(|message| (token, message))
            .ok_or(Foreign::Other)
    }

    fn read(kind: u8, mut read: Reader) -> Option<Message> {
        Some(match kind {
            JOIN => Message::Join {
                name: read.name()?,
                wad: WadId {
                    name: read.name()?,
                    sum: u32::from_be_bytes(read.take()?),
                },
            },
            2 => Message::Ready {
                round: u32::from_be_bytes(read.take()?),
            },
            3 => Message::Leave,
            4 => Message::Lobby {
                round: u32::from_be_bytes(read.take()?),
                rules: read.rules()?,
                wanted: read.wanted()?,
                names: [read.name()?, read.name()?, read.name()?, read.name()?],
            },
            5 => {
                let round = u32::from_be_bytes(read.take()?);
                let rules = read.rules()?;
                let [player, count] = read.take()?;
                // With the host there is one more than he has number.
                if count > MAXPLAYERS as u8 - 2 || !(1..=count + 1).contains(&player) {
                    return None;
                }
                Message::Table {
                    round,
                    rules,
                    player,
                    others: (0..count).map(|_| read.address()).collect::<Option<_>>()?,
                }
            }
            6 => Message::Refused(match read.byte()? {
                0 => Refusal::Full,
                1 => Refusal::Version,
                2 => Refusal::Wad(read.name()?),
                3 => Refusal::Loopback,
                _ => return None,
            }),
            7 => Message::Closed,
            QUERY => Message::Query,
            9 => {
                let game = GameInfo {
                    port: u16::from_be_bytes(read.take()?),
                    name: read.name()?,
                    rules: read.rules()?,
                    joined: read.byte()?,
                    wanted: read.wanted()?,
                };
                if game.port == 0 || !(1..=game.wanted).contains(&game.joined) {
                    return None;
                }
                Message::Game(game)
            }
            _ => return None,
        })
    }
}
