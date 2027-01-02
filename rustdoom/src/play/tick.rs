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
                current = match self.thinkers.get(id) {
                    Some(Think::Mobj(_)) => self.thinkers.retire(id),
                    _ => self.thinkers.unlink(id),
                };
                continue;
            }

            match self.thinkers.get(id) {
                Some(Think::Mobj(_)) => self.mobj_thinker(id),
                Some(&Think::FireFlicker(flick)) => self.t_fire_flicker(id, flick),
                Some(&Think::LightFlash(flash)) => self.t_light_flash(id, flash),
                Some(&Think::Strobe(flash)) => self.t_strobe_flash(id, flash),
                Some(&Think::Glow(glow)) => self.t_glow(id, glow),
                Some(&Think::Door(door)) => self.t_vertical_door(id, door),
                Some(&Think::Plat(plat)) => self.t_plat_raise(id, plat),
                Some(&Think::Floor(floor)) => self.t_move_floor(id, floor),
                Some(&Think::Ceiling(ceiling)) => self.t_move_ceiling(id, ceiling),
                None => {}
            }

            // Read after it has run: a thinker it added runs this tic.
            current = self.thinkers.next(id);
        }
    }

    /// Frees the slots of removed things that nothing refers to any
    /// more. Between two tics, every reference there is can be found.
    fn release_removed_things(&mut self) {
        let players = self.players.iter().flat_map(|p| [p.mo, p.attacker]);
        let sectors = self.level.sectors.iter().map(|s| s.soundtarget);
        let roots = players
            .chain(sectors)
            .chain(self.bodyque)
            .chain([self.soundtarget]);
        self.thinkers.release_retired(roots.flatten());
    }

    /// `P_Ticker`: runs one tic of the level. The commands of the
    /// players are taken from `players[..].cmd`.
    pub fn ticker(&mut self) {
        self.teleported.clear();
        self.release_removed_things();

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
