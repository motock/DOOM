//! Recorded games, after the demo code of `g_game.c`.
//!
//! A demo is the settings of a game and then what each player asked
//! for in each tic. Played back, the game comes out the same every
//! time, which is what the tests of the simulation stand on.

use super::player::{
    TicCmd, AM_CELL, AM_CLIP, AM_MISL, AM_SHELL, MAXPLAYERS, NUMCARDS, NUMWEAPONS,
};
use super::{GameMode, GameSettings, Skill, World};

/// Ends the commands of a demo.
const DEMOMARKER: u8 = 0x80;

/// A recorded game.
#[derive(Clone, Debug)]
pub struct Demo {
    pub settings: GameSettings,
    /// For each tic, the command of each player in the game, in
    /// order of player number.
    pub tics: Vec<Vec<TicCmd>>,
}

impl Demo {
    /// Reads a demo lump, as `G_DoPlayDemo` and `G_ReadDemoTiccmd` do.
    /// Only the format of versions 1.9 and 1.10 is known.
    pub fn parse(lump: &[u8], mode: GameMode) -> Result<Demo, String> {
        if lump.len() < 13 {
            return Err("demo is too short".to_string());
        }
        if lump[0] != 109 && lump[0] != 110 {
            return Err(format!(
                "demo is from a different game version ({})",
                lump[0]
            ));
        }

        let mut playeringame = [false; MAXPLAYERS];
        for (i, ingame) in playeringame.iter_mut().enumerate() {
            *ingame = lump[9 + i] != 0;
        }
        let consoleplayer = lump[8] as usize;
        if !playeringame.get(consoleplayer).copied().unwrap_or(false) {
            return Err(format!(
                "demo is seen by player {consoleplayer}, who is not in it"
            ));
        }
        let players = playeringame.iter().filter(|&&ingame| ingame).count();

        let settings = GameSettings {
            mode,
            skill: Skill::from_number(lump[1] as i32).ok_or("demo has an unknown skill")?,
            episode: lump[2] as i32,
            map: lump[3] as i32,
            deathmatch: lump[4] as i32,
            netgame: playeringame[1],
            respawnparm: lump[5] != 0,
            fastparm: lump[6] != 0,
            nomonsters: lump[7] != 0,
            consoleplayer,
            playeringame,
        };

        let mut tics = Vec::new();
        let mut rest = &lump[13..];
        while rest.len() >= 4 * players && rest[0] != DEMOMARKER {
            let mut cmds = Vec::with_capacity(players);
            for cmd in rest[..4 * players].chunks_exact(4) {
                cmds.push(TicCmd {
                    forwardmove: cmd[0] as i8,
                    sidemove: cmd[1] as i8,
                    angleturn: ((cmd[2] as u16) << 8) as i16,
                    buttons: cmd[3],
                    ..TicCmd::default()
                });
            }
            tics.push(cmds);
            rest = &rest[4 * players..];
        }

        Ok(Demo { settings, tics })
    }
}

impl World {
    /// Gives the players their commands for a tic of a demo and runs
    /// it, as `G_Ticker` does.
    pub fn run_demo_tic(&mut self, cmds: &[TicCmd]) {
        let mut cmds = cmds.iter();
        for i in 0..MAXPLAYERS {
            if self.settings.playeringame[i] {
                self.players[i].cmd = *cmds.next().expect("a command for each player");
            }
        }

        self.ticker();
    }

    /// The line the C game writes with `-trace` after a tic: the
    /// counters, a hash of every thing and sector, and the state of
    /// each player, with frags and cards in a network game.
    pub fn trace_line(&self, gametic: i32) -> String {
        use std::fmt::Write;

        let (count, hash) = self.trace_hash();
        let mut line = format!(
            "{} {} {} {} {:08x}",
            gametic, self.leveltime, self.rng.prndindex, count, hash
        );

        for i in 0..MAXPLAYERS {
            if !self.settings.playeringame[i] {
                continue;
            }
            let p = &self.players[i];
            let mo = self.thinkers.mobj(p.mo.expect("a player has a body"));
            let owned = (0..NUMWEAPONS)
                .filter(|&weapon| p.weaponowned[weapon])
                .fold(0, |bits, weapon| bits | 1 << weapon);
            write!(
                line,
                " {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {owned}",
                mo.x.0,
                mo.y.0,
                mo.z.0,
                mo.angle.0,
                mo.momx.0,
                mo.momy.0,
                mo.momz.0,
                p.health,
                p.armorpoints,
                p.killcount,
                p.itemcount,
                p.secretcount,
                p.readyweapon,
                p.ammo[AM_CLIP],
                p.ammo[AM_SHELL],
                p.ammo[AM_CELL],
                p.ammo[AM_MISL],
            )
            .expect("writing to a string");

            if self.settings.netgame {
                let cards = (0..NUMCARDS)
                    .filter(|&card| p.cards[card])
                    .fold(0, |bits, card| bits | 1 << card);
                let [a, b, c, d] = p.frags;
                let state = p.playerstate as i32;
                write!(line, " {a} {b} {c} {d} {state} {cards}").expect("writing to a string");
            }
        }

        line
    }
}
