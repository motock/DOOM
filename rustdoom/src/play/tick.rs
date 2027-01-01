//! One tic of the level, after `p_tick.c`.

use super::player::MAXPLAYERS;
use super::thinker::Think;
use super::World;

impl World {
    /// `P_RunThinkers`
    fn run_thinkers(&mut self) {
        let mut current = self.thinkers.first();

        while let Some(id) = current {
            if self.thinkers.is_removed(id) {
                // time to remove it
                current = self.thinkers.unlink(id);
                continue;
            }

            match self.thinkers.get(id) {
                Some(Think::Mobj(_)) => self.mobj_thinker(id),
                None => {}
            }

            // Read after it has run: a thinker it added runs this tic.
            current = self.thinkers.next(id);
        }
    }

    /// `P_Ticker`: runs one tic of the level. The commands of the
    /// players are taken from `players[..].cmd`.
    pub fn ticker(&mut self) {
        for i in 0..MAXPLAYERS {
            if self.settings.playeringame[i] {
                self.player_think(i);
            }
        }

        self.run_thinkers();
        self.update_specials();
        self.respawn_specials();

        // for par times
        self.leveltime += 1;
    }
}
