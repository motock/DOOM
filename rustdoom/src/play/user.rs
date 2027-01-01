//! The player's part of each tic, after `p_user.c`: movement, view
//! bobbing, the use button, weapon changes and the power up timers.

use super::player::*;
use super::World;
use crate::angle::{Angle, ANG180, ANG90, FINEANGLES, FINEMASK};
use crate::fixed::{Fixed, FRACUNIT};
use crate::info::*;
use crate::render::point_to_angle2;
use crate::tables::{fine_cosine, fine_sine};

// Buttons of a tic command.
/// Press "Fire".
pub const BT_ATTACK: u8 = 1;
/// Use button, to open doors, activate switches.
pub const BT_USE: u8 = 2;
/// Flag: game events, not really buttons.
pub const BT_SPECIAL: u8 = 128;
/// Flag, weapon change pending. If true, the next 3 bits hold weapon
/// num.
pub const BT_CHANGE: u8 = 4;
/// The 3bit weapon mask and shift, convenience.
pub const BT_WEAPONMASK: u8 = 8 + 16 + 32;
pub const BT_WEAPONSHIFT: u8 = 3;

/// The light table that inverts everything, for invulnerability.
const INVERSECOLORMAP: i32 = 32;

/// 16 pixels of bob
const MAXBOB: Fixed = Fixed(0x100000);

const ANG5: Angle = Angle(ANG90.0 / 18);

impl World {
    /// `P_Thrust`: moves the given origin along a given angle.
    fn thrust(&mut self, player: usize, angle: Angle, mv: Fixed) {
        let angle = angle.fine();
        let mo = self.players[player].mo.expect("a player has a body");
        let m = self.thinkers.mobj_mut(mo);

        m.momx += mv.mul(fine_cosine(angle));
        m.momy += mv.mul(fine_sine(angle));
    }

    /// `P_CalcHeight`: calculate the walking / running height
    /// adjustment.
    fn calc_height(&mut self, player: usize) {
        let mo = self.players[player].mo.expect("a player has a body");
        let (momx, momy, z, ceilingz) = {
            let m = self.thinkers.mobj(mo);
            (m.momx, m.momy, m.z, m.ceilingz)
        };
        let leveltime = self.leveltime;
        let onground = self.onground;
        let p = &mut self.players[player];

        // Regular movement bobbing
        // (needs to be calculated for gun swing
        // even if not on ground)
        // OPTIMIZE: tablify angle
        // Note: a LUT allows for effects
        //  like a ramp with low health.
        p.bob = momx.mul(momx) + momy.mul(momy);
        p.bob = p.bob >> 2;

        if p.bob > MAXBOB {
            p.bob = MAXBOB;
        }

        let top = ceilingz - Fixed::from_int(4);

        if p.cheats & CF_NOMOMENTUM != 0 || !onground {
            p.viewz = z + VIEWHEIGHT;

            if p.viewz > top {
                p.viewz = top;
            }

            p.viewz = z + p.viewheight;
            return;
        }

        let angle = (FINEANGLES as i32 / 20).wrapping_mul(leveltime) as usize & FINEMASK;
        let bob = Fixed(p.bob.0 / 2).mul(fine_sine(angle));

        // move viewheight
        if p.playerstate == PlayerState::Live {
            p.viewheight += p.deltaviewheight;

            if p.viewheight > VIEWHEIGHT {
                p.viewheight = VIEWHEIGHT;
                p.deltaviewheight = Fixed::ZERO;
            }

            if p.viewheight.0 < VIEWHEIGHT.0 / 2 {
                p.viewheight = Fixed(VIEWHEIGHT.0 / 2);
                if p.deltaviewheight.0 <= 0 {
                    p.deltaviewheight = Fixed(1);
                }
            }

            if p.deltaviewheight.0 != 0 {
                p.deltaviewheight += Fixed(FRACUNIT.0 / 4);
                if p.deltaviewheight.0 == 0 {
                    p.deltaviewheight = Fixed(1);
                }
            }
        }
        p.viewz = z + p.viewheight + bob;

        if p.viewz > top {
            p.viewz = top;
        }
    }

    /// `P_MovePlayer`
    fn move_player(&mut self, player: usize) {
        let cmd = self.players[player].cmd;
        let mo = self.players[player].mo.expect("a player has a body");

        let m = self.thinkers.mobj_mut(mo);
        m.angle += Angle((cmd.angleturn as i32 as u32) << 16);
        let angle = m.angle;

        // Do not let the player control movement
        //  if not onground.
        self.onground = m.z <= m.floorz;

        if cmd.forwardmove != 0 && self.onground {
            self.thrust(player, angle, Fixed(cmd.forwardmove as i32 * 2048));
        }

        if cmd.sidemove != 0 && self.onground {
            self.thrust(player, angle - ANG90, Fixed(cmd.sidemove as i32 * 2048));
        }

        if (cmd.forwardmove != 0 || cmd.sidemove != 0) && self.thinkers.mobj(mo).state == S_PLAY {
            self.set_mobj_state(mo, S_PLAY_RUN1);
        }
    }

    /// `P_DeathThink`: fall on your face when dying. Decrease POV
    /// height to floor height.
    fn death_think(&mut self, player: usize) {
        self.move_psprites(player);

        let mo = self.players[player].mo.expect("a player has a body");
        let p = &mut self.players[player];

        // fall to the ground
        if p.viewheight > Fixed::from_int(6) {
            p.viewheight -= FRACUNIT;
        }

        if p.viewheight < Fixed::from_int(6) {
            p.viewheight = Fixed::from_int(6);
        }

        p.deltaviewheight = Fixed::ZERO;
        let m = self.thinkers.mobj(mo);
        self.onground = m.z <= m.floorz;
        self.calc_height(player);

        let attacker = self.players[player].attacker;
        match attacker {
            Some(attacker) if attacker != mo => {
                let m = self.thinkers.mobj(mo);
                let a = self.thinkers.mobj(attacker);
                let angle = point_to_angle2(m.x, m.y, a.x, a.y);
                let delta = angle - m.angle;

                if delta.0 < ANG5.0 || delta.0 > ANG5.0.wrapping_neg() {
                    // Looking at killer,
                    //  so fade damage flash down.
                    self.thinkers.mobj_mut(mo).angle = angle;

                    if self.players[player].damagecount != 0 {
                        self.players[player].damagecount -= 1;
                    }
                } else if delta.0 < ANG180.0 {
                    self.thinkers.mobj_mut(mo).angle += ANG5;
                } else {
                    self.thinkers.mobj_mut(mo).angle -= ANG5;
                }
            }
            _ => {
                if self.players[player].damagecount != 0 {
                    self.players[player].damagecount -= 1;
                }
            }
        }

        if self.players[player].cmd.buttons & BT_USE != 0 {
            self.players[player].playerstate = PlayerState::Reborn;
        }
    }

    /// `P_PlayerThink`
    pub(super) fn player_think(&mut self, player: usize) {
        let mo = self.players[player].mo.expect("a player has a body");

        // fixme: do this in the cheat code
        if self.players[player].cheats & CF_NOCLIP != 0 {
            self.thinkers.mobj_mut(mo).flags |= MF_NOCLIP;
        } else {
            self.thinkers.mobj_mut(mo).flags &= !MF_NOCLIP;
        }

        // chain saw run forward
        if self.thinkers.mobj(mo).flags & MF_JUSTATTACKED != 0 {
            let cmd = &mut self.players[player].cmd;
            cmd.angleturn = 0;
            cmd.forwardmove = (0xc800 / 512) as i8;
            cmd.sidemove = 0;
            self.thinkers.mobj_mut(mo).flags &= !MF_JUSTATTACKED;
        }

        if self.players[player].playerstate == PlayerState::Dead {
            self.death_think(player);
            return;
        }

        // Move around.
        // Reactiontime is used to prevent movement
        //  for a bit after a teleport.
        if self.thinkers.mobj(mo).reactiontime != 0 {
            self.thinkers.mobj_mut(mo).reactiontime -= 1;
        } else {
            self.move_player(player);
        }

        self.calc_height(player);

        let sector = self.level.subsectors[self.thinkers.mobj(mo).subsector].sector;
        if self.level.sectors[sector].special != 0 {
            self.player_in_special_sector(player);
        }

        // Check for weapon change.

        // A special event has no other buttons.
        if self.players[player].cmd.buttons & BT_SPECIAL != 0 {
            self.players[player].cmd.buttons = 0;
        }

        let buttons = self.players[player].cmd.buttons;
        if buttons & BT_CHANGE != 0 {
            // The actual changing of the weapon is done
            //  when the weapon psprite can do it
            //  (read: not in the middle of an attack).
            let p = &mut self.players[player];
            let mut newweapon = ((buttons & BT_WEAPONMASK) >> BT_WEAPONSHIFT) as usize;

            if newweapon == WP_FIST
                && p.weaponowned[WP_CHAINSAW]
                && !(p.readyweapon == WP_CHAINSAW && p.powers[PW_STRENGTH] != 0)
            {
                newweapon = WP_CHAINSAW;
            }

            if self.settings.mode == super::GameMode::Commercial
                && newweapon == WP_SHOTGUN
                && p.weaponowned[WP_SUPERSHOTGUN]
                && p.readyweapon != WP_SUPERSHOTGUN
            {
                newweapon = WP_SUPERSHOTGUN;
            }

            // The original reads past the list of weapons for the
            // numbers 9 to 15, which no key sends.
            if newweapon < NUMWEAPONS && p.weaponowned[newweapon] && newweapon != p.readyweapon {
                // Do not go to plasma or BFG in shareware,
                //  even if cheated.
                if (newweapon != WP_PLASMA && newweapon != WP_BFG)
                    || self.settings.mode != super::GameMode::Shareware
                {
                    p.pendingweapon = newweapon;
                }
            }
        }

        // check for use
        if buttons & BT_USE != 0 {
            if !self.players[player].usedown {
                self.use_lines(player);
                self.players[player].usedown = true;
            }
        } else {
            self.players[player].usedown = false;
        }

        // cycle psprites
        self.move_psprites(player);

        // Counters, time dependend power ups.
        let p = &mut self.players[player];

        // Strength counts up to diminish fade.
        if p.powers[PW_STRENGTH] != 0 {
            p.powers[PW_STRENGTH] += 1;
        }

        if p.powers[PW_INVULNERABILITY] != 0 {
            p.powers[PW_INVULNERABILITY] -= 1;
        }

        if p.powers[PW_INVISIBILITY] != 0 {
            p.powers[PW_INVISIBILITY] -= 1;
            if p.powers[PW_INVISIBILITY] == 0 {
                self.thinkers.mobj_mut(mo).flags &= !MF_SHADOW;
            }
        }

        let p = &mut self.players[player];
        if p.powers[PW_INFRARED] != 0 {
            p.powers[PW_INFRARED] -= 1;
        }

        if p.powers[PW_IRONFEET] != 0 {
            p.powers[PW_IRONFEET] -= 1;
        }

        if p.damagecount != 0 {
            p.damagecount -= 1;
        }

        if p.bonuscount != 0 {
            p.bonuscount -= 1;
        }

        // Handling colormaps.
        if p.powers[PW_INVULNERABILITY] != 0 {
            if p.powers[PW_INVULNERABILITY] > 4 * 32 || p.powers[PW_INVULNERABILITY] & 8 != 0 {
                p.fixedcolormap = INVERSECOLORMAP;
            } else {
                p.fixedcolormap = 0;
            }
        } else if p.powers[PW_INFRARED] != 0 {
            if p.powers[PW_INFRARED] > 4 * 32 || p.powers[PW_INFRARED] & 8 != 0 {
                // almost full bright
                p.fixedcolormap = 1;
            } else {
                p.fixedcolormap = 0;
            }
        } else {
            p.fixedcolormap = 0;
        }
    }
}
