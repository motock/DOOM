//! A network game under way, and its end.

use std::thread::sleep;
use std::time::Duration;

use super::game::{NetGame, Table};
use super::setup::NetStart;
use super::udp::Udp;

/// A network game under way. The others are told when it ends, for
/// whatever reason.
pub struct Running {
    pub game: NetGame<Udp>,
    pub table: Table,
    /// What is played, as the first player has said.
    pub start: NetStart,
    /// The time of the program when it began, in tics. The game counts
    /// from there, and so from 0 when it starts with the program.
    pub began: i32,
    /// The number of the command the keys were last read for.
    pub polled: Option<i32>,
}

impl Running {
    pub fn new(game: NetGame<Udp>, table: Table, start: NetStart) -> Running {
        Running {
            game,
            table,
            start,
            began: 0,
            polled: None,
        }
    }
}

impl Drop for Running {
    /// `D_QuitNetGame`
    fn drop(&mut self) {
        // send a bunch of packets for security
        for _ in 0..4 {
            self.game.send_exit();
            sleep(Duration::from_millis(14));
        }
    }
}
