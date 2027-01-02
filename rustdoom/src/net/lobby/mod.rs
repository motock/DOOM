//! Finding each other before a network game: one player hosts, and the
//! others join him and know nothing but his address. When all are
//! there, each of them has what `-net` would have told it, and the
//! packets of the game itself take over. The C game knows nothing of
//! this, so such a game is for this one only.
//!
//! - [`find`]: the games on the local network
//! - [`host`]: the side of the player who hosts
//! - [`join`]: the side of the others
//! - [`packet`]: the bytes of the packets
//! - [`who`]: names of players and WAD files

use std::io;
use std::net::SocketAddrV4;

use super::game::Table;
use super::setup::NetStart;

pub mod find;
pub mod host;
pub mod join;
pub mod packet;
pub mod who;

/// How long somebody may say nothing before he counts as gone, in
/// milliseconds.
pub const SILENCE: u32 = 5000;
/// How many packets are looked at in one turn.
pub const MAXTAKEN: usize = 64;

/// What carries packets to and from anyone: before the game there are
/// only addresses, and no numbers of players.
pub trait Link {
    /// Sends a packet, or loses it.
    fn send(&mut self, to: SocketAddrV4, packet: &[u8]);

    /// Takes the next packet that has come, if there is one: who sent it
    /// and its length, which is more than there is room for in `buffer`
    /// if it does not fit. Does not wait.
    fn receive(&mut self, buffer: &mut [u8]) -> io::Result<Option<(SocketAddrV4, usize)>>;
}

/// What the players have agreed on: all that `-net` and the options
/// that go with it say.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Agreed {
    /// The number of this player, from 0, which is the host.
    pub player: usize,
    /// The addresses of the others, in the order of their numbers.
    pub others: Vec<SocketAddrV4>,
    pub rules: NetStart,
}

impl Agreed {
    /// `-net` with the number and the addresses, and neither `-dup` nor
    /// `-extratic`.
    pub fn table(&self) -> Table {
        Table {
            consoleplayer: self.player,
            numnodes: self.others.len() + 1,
            ticdup: 1,
            extratics: false,
        }
    }
}
