//! The whole game as one of several that play together: what
//! `D_CheckNetGame` and `D_DoomLoop` do for a network game.

use super::game::{NetError, NetGame, Table, Tics, Transport};
use super::setup::NetStart;
use crate::doom::Doom;
use crate::play::player::{TicCmd, MAXPLAYERS};
use crate::rdata::Pictures;
use crate::wad::WadError;

impl Tics for Doom<'_> {
    fn gametic(&self) -> i32 {
        self.game.gametic
    }

    fn process_events(&mut self) -> Result<(), NetError> {
        Ok(Doom::process_events(self)?)
    }

    fn build_ticcmd(&mut self, maketic: i32) -> TicCmd {
        let cmd = self.game.build_net_ticcmd(maketic);
        self.command_made(self.game.consistancy.ticdup);
        cmd
    }

    fn menu_ticker(&mut self) -> Result<(), NetError> {
        self.menu.ticker();
        Ok(self.requests()?)
    }

    fn run_tic(&mut self, cmds: &[TicCmd; MAXPLAYERS]) -> Result<(), NetError> {
        Doom::run_tic(self, cmds)?;
        match self.game.consistancy.failure {
            Some(failure) => Err(NetError::Consistency(failure)),
            None => Ok(()),
        }
    }

    fn player_left(&mut self, player: usize) {
        self.game.player_left(player);
    }
}

impl Doom<'_> {
    /// Starts a network game in place of the title, as every computer
    /// in it has to at its first tic. The music it starts is in
    /// `game.sounds`.
    pub fn start_net_game(&mut self, table: &Table, start: &NetStart) -> Result<(), WadError> {
        let game = &mut self.game;
        game.advancedemo = false;
        game.netgame = true;
        game.consoleplayer = table.consoleplayer;
        game.displayplayer = table.consoleplayer;
        game.playeringame = std::array::from_fn(|player| player < table.numnodes);
        game.deathmatch = start.deathmatch;
        game.nomonsters = start.nomonsters;
        game.respawnparm = start.respawn;
        game.consistancy.ticdup = table.ticdup;
        let pictures = Pictures {
            wad: self.wad,
            data: &self.data,
        };
        game.init_new(self.wad, &pictures, start.skill, start.episode, start.map)
    }

    /// Starts a network game in the middle of something else, a demo or
    /// a game played alone. It is the game that
    /// [`Doom::start_net_game`] starts with the program: the other
    /// computers may have started it so.
    pub fn enter_net_game(&mut self, table: &Table, start: &NetStart) -> Result<(), WadError> {
        self.start_over();
        self.start_net_game(table, start)
    }

    /// Goes back to the title from a network game, or from one that
    /// could not be started.
    pub fn leave_net_game(&mut self) {
        self.start_over();
        self.start_title();
    }

    /// Runs the tics of a network game that are due, in place of
    /// [`Doom::tick`]; see [`NetGame::try_run_tics`]. When it says
    /// false too, `game.sounds` has what started in the meantime.
    pub fn net_tics<T: Transport>(
        &mut self,
        net: &mut NetGame<T>,
        time: i32,
    ) -> Result<bool, NetError> {
        self.game.sounds.clear();
        net.try_run_tics(time, self)
    }
}
