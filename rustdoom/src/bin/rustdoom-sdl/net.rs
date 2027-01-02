//! The network game of the program: its start, and its end.

use std::thread::sleep;
use std::time::Duration;

use super::options::NetOptions;
use rustdoom::net::game::{NetGame, Table};
use rustdoom::net::setup::{Arbitration, NetStart};
use rustdoom::net::udp::{address, Udp};

/// A network game under way. The others are told when it ends, for
/// whatever reason.
pub struct Net {
    pub game: NetGame<Udp>,
    pub table: Table,
    /// What is played, as the first player has said.
    pub start: NetStart,
    /// The number of the command the keys were last read for.
    pub polled: Option<i32>,
}

impl Net {
    /// `D_CheckNetGame`: opens the port, and waits until all the
    /// computers are there. `start` is what the first player wants.
    pub fn open(options: &NetOptions, mut start: NetStart) -> Result<Net, String> {
        let table = Table {
            consoleplayer: usize::try_from(options.player - 1)
                .map_err(|_| "the players of -net count from 1")?,
            numnodes: options.others.len() + 1,
            ticdup: options.dup,
            extratics: options.extratic,
        };
        table.check()?;
        start.check()?;
        let others = options
            .others
            .iter()
            .map(|name| address(name))
            .collect::<Result<_, _>>()?;
        let udp = Udp::open(options.port, others)
            .map_err(|err| format!("could not take UDP port {}: {err}", options.port))?;

        if table.consoleplayer == 0 {
            println!("sending network start info...");
        } else {
            println!("listening for network start info...");
        }
        let mut game = NetGame::new(table, udp);
        let mut arbitration = Arbitration::new();
        while !arbitration
            .round(&mut game, &mut start)
            .map_err(|err| err.to_string())?
        {
            // two tics
            sleep(Duration::from_millis(57));
        }
        println!("player {} of {}", table.consoleplayer + 1, table.numnodes);
        Ok(Net {
            game,
            table,
            start,
            polled: None,
        })
    }
}

impl Drop for Net {
    /// `D_QuitNetGame`
    fn drop(&mut self) {
        // send a bunch of packets for security
        for _ in 0..4 {
            self.game.send_exit();
            sleep(Duration::from_millis(14));
        }
    }
}
