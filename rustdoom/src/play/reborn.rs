//! Putting a player back into a level, after the part of `g_game.c`
//! that works on the level: `G_CheckSpot`, `G_DeathMatchSpawnPlayer`
//! and the network half of `G_DoReborn`.

use super::player::MAXPLAYERS;
use super::World;
use crate::angle::{ANG45, ANGLETOFINESHIFT};
use crate::fixed::Fixed;
use crate::info::{MT_TFOG, SFX_TELEPT};
use crate::level::MapThing;
use crate::render::point_in_subsector;
use crate::tables::{fine_cosine, fine_sine};
use crate::wad::WadError;

/// How many bodies of players stay lying around.
pub const BODYQUESIZE: usize = 32;

impl World {
    /// A map has a start for every player in the game, and four spots
    /// for a deathmatch. The original stops with an error when spots
    /// are missing, and follows a null pointer, the body of the player,
    /// when a start is.
    pub(super) fn check_starts(&self) -> Result<(), WadError> {
        for (i, start) in self.playerstarts.iter().enumerate() {
            if self.settings.playeringame[i] && start.is_none() {
                return Err(WadError::BadLump(format!(
                    "the map has no start for player {}",
                    i + 1
                )));
            }
        }

        let selections = self.deathmatchstarts.len();
        if self.settings.deathmatch != 0 && selections < 4 {
            return Err(WadError::BadLump(format!(
                "Only {selections} deathmatch spots, 4 required"
            )));
        }
        Ok(())
    }

    /// `G_CheckSpot`: returns false if the player cannot be respawned
    /// at the given mapthing_t spot because something is occupying it
    pub fn check_spot(&mut self, playernum: usize, mthing: &MapThing) -> bool {
        let x = Fixed::from_int(mthing.x as i32);
        let y = Fixed::from_int(mthing.y as i32);

        let Some(body) = self.players[playernum].mo else {
            // first spawn of level, before corpses
            for i in 0..playernum {
                // (The original reads the body of a player who has
                // none yet; here such a player is not in the way.)
                if let Some(mo) = self.players[i].mo {
                    let mo = self.thinkers.mobj(mo);
                    if mo.x == x && mo.y == y {
                        return false;
                    }
                }
            }
            return true;
        };

        if !self.check_position(body, x, y) {
            return false;
        }

        // flush an old corpse if needed
        if self.bodyqueslot >= BODYQUESIZE {
            if let Some(old) = self.bodyque[self.bodyqueslot % BODYQUESIZE] {
                self.remove_mobj(old);
            }
        }
        self.bodyque[self.bodyqueslot % BODYQUESIZE] = Some(body);
        self.bodyqueslot += 1;

        // spawn a teleport fog
        let ss = point_in_subsector(&self.level, x, y);
        let an =
            (ANG45.0.wrapping_mul((mthing.angle as i32 / 45) as u32) >> ANGLETOFINESHIFT) as usize;
        let floor = self.level.sectors[self.level.subsectors[ss].sector].floorheight;

        let mo = self.spawn_mobj(
            x + Fixed(fine_cosine(an).0.wrapping_mul(20)),
            y + Fixed(fine_sine(an).0.wrapping_mul(20)),
            floor,
            MT_TFOG,
        );

        if self.players[self.settings.consoleplayer].viewz != Fixed(1) {
            // don't start sound on first frame
            self.mobj_sound(mo, SFX_TELEPT);
        }
        true
    }

    /// `G_DeathMatchSpawnPlayer`: spawns a player at one of the random
    /// death match spots. Called at level load and each death.
    pub fn deathmatch_spawn_player(&mut self, playernum: usize) {
        let selections = self.deathmatchstarts.len();

        for _ in 0..20 {
            let i = self.rng.p_random() as usize % selections;
            let spot = self.deathmatchstarts[i];
            if self.check_spot(playernum, &spot) {
                self.deathmatchstarts[i].kind = playernum as i16 + 1;
                let spot = self.deathmatchstarts[i];
                self.spawn_player(&spot);
                return;
            }
        }

        // no good spot, so the player will probably get stuck
        let spot = self.player_start(playernum);
        self.spawn_player(&spot);
    }

    /// Where a player starts in this map.
    fn player_start(&self, playernum: usize) -> MapThing {
        self.playerstarts[playernum].expect("the map has no start for a player")
    }

    /// `G_DoReborn` in a network game: the player is put back into the
    /// level, and the body stays where it fell. (Alone, the level is
    /// loaded again instead.)
    pub fn reborn_in_place(&mut self, playernum: usize) {
        // respawn at the start

        // first dissasociate the corpse
        if let Some(body) = self.players[playernum].mo {
            self.thinkers.mobj_mut(body).player = None;
        }

        // spawn at random spot if in death match
        if self.settings.deathmatch != 0 {
            self.deathmatch_spawn_player(playernum);
            return;
        }

        let own = self.player_start(playernum);
        if self.check_spot(playernum, &own) {
            self.spawn_player(&own);
            return;
        }

        // try to spawn at one of the other players spots
        for i in 0..MAXPLAYERS {
            let Some(mut spot) = self.playerstarts[i] else {
                continue;
            };
            if self.check_spot(playernum, &spot) {
                // fake as other player
                spot.kind = playernum as i16 + 1;
                self.spawn_player(&spot);
                // restore
                return;
            }
            // he's going to be inside something. Too bad.
        }
        self.spawn_player(&own);
    }
}
