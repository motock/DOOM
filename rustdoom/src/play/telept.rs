//! Teleporting, after `p_telept.c`.

use super::thinker::ThinkerId;
use super::World;
use crate::fixed::Fixed;
use crate::info::*;
use crate::tables::{fine_cosine, fine_sine};

impl World {
    /// `EV_Teleport`
    pub(super) fn ev_teleport(&mut self, line: usize, side: i32, thing: ThinkerId) -> bool {
        // don't teleport missiles
        if self.thinkers.mobj(thing).flags & MF_MISSILE != 0 {
            return false;
        }

        // Don't teleport if hit back of line,
        //  so you can get out of teleporter.
        if side == 1 {
            return false;
        }

        let tag = self.level.lines[line].tag;
        for i in 0..self.level.sectors.len() {
            if self.level.sectors[i].tag != tag {
                continue;
            }

            let spot = self.thinkers.mobjs().find_map(|(_, m)| {
                // not a teleportman, or wrong sector
                (m.kind == MT_TELEPORTMAN && self.level.subsectors[m.subsector].sector == i)
                    .then_some((m.x, m.y, m.angle))
            });
            let Some((mx, my, mangle)) = spot else {
                continue;
            };

            let (oldx, oldy, oldz) = {
                let t = self.thinkers.mobj(thing);
                (t.x, t.y, t.z)
            };

            if !self.teleport_move(thing, mx, my) {
                return false;
            }

            let t = self.thinkers.mobj_mut(thing);
            //fixme: not needed?
            t.z = t.floorz;
            let z = t.z;
            let player = t.player;
            if let Some(p) = player {
                self.players[p].viewz = z + self.players[p].viewheight;
            }

            // spawn teleport fog at source and destination
            let fog = self.spawn_mobj(oldx, oldy, oldz, MT_TFOG);
            self.mobj_sound(fog, SFX_TELEPT);
            let an = mangle.fine();
            let fog = self.spawn_mobj(
                mx + Fixed(20i32.wrapping_mul(fine_cosine(an).0)),
                my + Fixed(20i32.wrapping_mul(fine_sine(an).0)),
                z,
                MT_TFOG,
            );

            // emit sound, where?
            self.mobj_sound(fog, SFX_TELEPT);

            let t = self.thinkers.mobj_mut(thing);
            // don't move for a bit
            if player.is_some() {
                t.reactiontime = 18;
            }

            t.angle = mangle;
            t.momx = Fixed::ZERO;
            t.momy = Fixed::ZERO;
            t.momz = Fixed::ZERO;
            self.teleported.push(thing);
            return true;
        }
        false
    }
}
