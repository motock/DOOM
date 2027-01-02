//! What a tic of the game does for a network game (`G_Ticker`): it
//! compares where each computer has the players, and tells who is
//! faster than the keys allow.

use super::packet::BACKUPTICS;
use crate::play::player::{TicCmd, MAXPLAYERS};
use crate::play::World;

const TURBOTHRESHOLD: i8 = 0x32;

/// Two computers do not have the same game any more: one has the player
/// somewhere else than the player's own computer had him.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct ConsistencyFailure {
    pub player: usize,
    pub found: i16,
    pub expected: i16,
}

/// Where the players were in the last tics (`consistancy`). It goes out
/// with a player's commands, and the others compare it with their own.
#[derive(Clone, Debug)]
pub struct Consistancy {
    /// How many tics in a row one command is for.
    pub ticdup: i32,
    kept: [[i16; BACKUPTICS]; MAXPLAYERS],
    /// Set when the comparison fails: whoever runs the game ends it.
    pub failure: Option<ConsistencyFailure>,
}

impl Default for Consistancy {
    fn default() -> Consistancy {
        Consistancy {
            ticdup: 1,
            kept: [[0; BACKUPTICS]; MAXPLAYERS],
            failure: None,
        }
    }
}

impl Consistancy {
    /// What goes out with a player's command of the number `maketic`.
    pub fn of(&self, player: usize, maketic: i32) -> i16 {
        self.kept[player][maketic as usize % BACKUPTICS]
    }

    /// Compares what came with a command with what was kept for it, and
    /// keeps where the player is now for the one twelve after it.
    pub(crate) fn check(&mut self, gametic: i32, player: usize, cmd: &TicCmd, world: &World) {
        if gametic % self.ticdup != 0 {
            return;
        }
        let kept = &mut self.kept[player][(gametic / self.ticdup) as usize % BACKUPTICS];
        if gametic > BACKUPTICS as i32 && *kept != cmd.consistancy {
            self.failure.get_or_insert(ConsistencyFailure {
                player,
                found: cmd.consistancy,
                expected: *kept,
            });
        }
        *kept = match world.players[player].mo {
            Some(mo) => world.thinkers.mobj(mo).x.0 as i16,
            None => world.rng.rndindex as i16,
        };
    }
}

/// The message about a player who runs faster than the keys allow, once
/// in four times 32 tics for each.
pub(crate) fn turbo(gametic: i32, player: usize, cmd: &TicCmd) -> Option<&'static str> {
    let told = gametic & 31 == 0 && (gametic >> 5) & 3 == player as i32;
    (told && cmd.forwardmove > TURBOTHRESHOLD).then(|| {
        [
            "Green:  is turbo!",
            "Indigo:  is turbo!",
            "Brown:  is turbo!",
            "Red:  is turbo!",
        ][player]
    })
}
