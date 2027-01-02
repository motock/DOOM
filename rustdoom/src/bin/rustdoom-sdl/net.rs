//! The start of a network game from the command line.

use std::thread::sleep;
use std::time::Duration;

use super::options::NetOptions;
use rustdoom::net::game::{NetGame, Table};
use rustdoom::net::running::Running;
use rustdoom::net::setup::{Arbitration, NetStart};
use rustdoom::net::udp::{address, Udp};

/// `D_CheckNetGame`: opens the port, and waits until all the
/// computers are there. `start` is what the first player wants.
pub fn open(options: &NetOptions, mut start: NetStart) -> Result<Running, String> {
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
    Ok(Running::new(game, table, start))
}
