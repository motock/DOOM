//! The weapon in the player's hands, after `p_pspr.c`.
//!
//! So far the weapon comes up, bobs, goes down and is changed. Firing
//! starts the attack states, but they do nothing yet.

use super::player::*;
use super::user::BT_ATTACK;
use super::{GameMode, World};
use crate::angle::{FINEANGLES, FINEMASK};
use crate::fixed::Fixed;
use crate::fixed::FRACUNIT;
use crate::info::*;
use crate::tables::{fine_cosine, fine_sine};

const LOWERSPEED: Fixed = Fixed::from_int(6);
const RAISESPEED: Fixed = Fixed::from_int(6);
const WEAPONBOTTOM: Fixed = Fixed::from_int(128);
const WEAPONTOP: Fixed = Fixed::from_int(32);

impl World {
    /// `P_SetPsprite`
    pub(super) fn set_psprite(&mut self, player: usize, position: usize, mut stnum: usize) {
        loop {
            if stnum == 0 {
                // object removed itself
                self.players[player].psprites[position].state = None;
                break;
            }

            let state = &STATES[stnum];
            let psp = &mut self.players[player].psprites[position];
            psp.state = Some(stnum);
            // could be 0
            psp.tics = state.tics;

            if state.misc1 != 0 {
                // coordinate set
                psp.sx = Fixed::from_int(state.misc1);
                psp.sy = Fixed::from_int(state.misc2);
            }

            // Call action routine.
            // Modified handling.
            if state.action != Action::None {
                self.psprite_action(state.action, player, position);
            }

            let psp = &self.players[player].psprites[position];
            let Some(current) = psp.state else { break };
            stnum = STATES[current].nextstate;

            // an initial state of 0 could cycle through
            if psp.tics != 0 {
                break;
            }
        }
    }

    /// Runs what a state of the weapon does.
    fn psprite_action(&mut self, action: Action, player: usize, position: usize) {
        match action {
            Action::Raise => self.a_raise(player, position),
            Action::Lower => self.a_lower(player, position),
            Action::WeaponReady => self.a_weapon_ready(player, position),
            Action::Light0 => self.players[player].extralight = 0,
            Action::Light1 => self.players[player].extralight = 1,
            Action::Light2 => self.players[player].extralight = 2,
            _ => self.unported("a weapon's action"),
        }
    }

    /// `P_BringUpWeapon`: starts bringing the pending weapon up from
    /// the bottom of the screen. Uses player.
    pub(super) fn bring_up_weapon(&mut self, player: usize) {
        let p = &mut self.players[player];
        if p.pendingweapon == WP_NOCHANGE {
            p.pendingweapon = p.readyweapon;
        }

        // The chainsaw starts its sound here in the original.

        let newstate = WEAPONINFO[p.pendingweapon].upstate;

        p.pendingweapon = WP_NOCHANGE;
        p.psprites[PS_WEAPON].sy = WEAPONBOTTOM;

        self.set_psprite(player, PS_WEAPON, newstate);
    }

    /// `A_Raise`
    fn a_raise(&mut self, player: usize, position: usize) {
        let psp = &mut self.players[player].psprites[position];
        psp.sy -= RAISESPEED;

        if psp.sy > WEAPONTOP {
            return;
        }

        psp.sy = WEAPONTOP;

        // The weapon has been raised all the way,
        //  so change to the ready state.
        let newstate = WEAPONINFO[self.players[player].readyweapon].readystate;

        self.set_psprite(player, PS_WEAPON, newstate);
    }

    /// `P_SetupPsprites`: called at start of level for each player.
    pub(super) fn setup_psprites(&mut self, player: usize) {
        let p = &mut self.players[player];

        // remove all psprites
        for psp in p.psprites.iter_mut() {
            psp.state = None;
        }

        // spawn the gun
        p.pendingweapon = p.readyweapon;
        self.bring_up_weapon(player);
    }

    /// `P_CheckAmmo`: returns true if there is enough ammo to shoot.
    /// If not, selects the next weapon to use.
    fn check_ammo(&mut self, player: usize) -> bool {
        let mode = self.settings.mode;
        let p = &mut self.players[player];
        let ammo = WEAPONINFO[p.readyweapon].ammo;

        // Minimal amount for one shot varies.
        let count = if p.readyweapon == WP_BFG {
            40
        } else if p.readyweapon == WP_SUPERSHOTGUN {
            // Double barrel.
            2
        } else {
            // Regular.
            1
        };

        // Some do not need ammunition anyway.
        // Return if current ammunition sufficient.
        if ammo == AM_NOAMMO || p.ammo[ammo] >= count {
            return true;
        }

        // Out of ammo, pick a weapon to change to.
        // Preferences are set here.
        p.pendingweapon =
            if p.weaponowned[WP_PLASMA] && p.ammo[AM_CELL] != 0 && mode != GameMode::Shareware {
                WP_PLASMA
            } else if p.weaponowned[WP_SUPERSHOTGUN]
                && p.ammo[AM_SHELL] > 2
                && mode == GameMode::Commercial
            {
                WP_SUPERSHOTGUN
            } else if p.weaponowned[WP_CHAINGUN] && p.ammo[AM_CLIP] != 0 {
                WP_CHAINGUN
            } else if p.weaponowned[WP_SHOTGUN] && p.ammo[AM_SHELL] != 0 {
                WP_SHOTGUN
            } else if p.ammo[AM_CLIP] != 0 {
                WP_PISTOL
            } else if p.weaponowned[WP_CHAINSAW] {
                WP_CHAINSAW
            } else if p.weaponowned[WP_MISSILE] && p.ammo[AM_MISL] != 0 {
                WP_MISSILE
            } else if p.weaponowned[WP_BFG] && p.ammo[AM_CELL] > 40 && mode != GameMode::Shareware {
                WP_BFG
            } else {
                // If everything fails.
                WP_FIST
            };

        // Now set appropriate weapon overlay.
        let downstate = WEAPONINFO[p.readyweapon].downstate;
        self.set_psprite(player, PS_WEAPON, downstate);

        false
    }

    /// `P_FireWeapon`
    fn fire_weapon(&mut self, player: usize) {
        if !self.check_ammo(player) {
            return;
        }

        let mo = self.players[player].mo.expect("a player has a body");
        self.set_mobj_state(mo, S_PLAY_ATK1);
        let newstate = WEAPONINFO[self.players[player].readyweapon].atkstate;
        self.set_psprite(player, PS_WEAPON, newstate);
        self.noise_alert(mo, mo);
    }

    /// `A_WeaponReady`: the player can fire the weapon or change to
    /// another weapon at this time. Follows after getting weapon up,
    /// or after previous attack/fire sequence.
    fn a_weapon_ready(&mut self, player: usize, position: usize) {
        let mo = self.players[player].mo.expect("a player has a body");

        // get out of attack state
        let state = self.thinkers.mobj(mo).state;
        if state == S_PLAY_ATK1 || state == S_PLAY_ATK2 {
            self.set_mobj_state(mo, S_PLAY);
        }

        // The chainsaw idles here in the original.

        // check for change
        //  if player is dead, put the weapon away
        let p = &self.players[player];
        if p.pendingweapon != WP_NOCHANGE || p.health == 0 {
            // change weapon
            //  (pending weapon should allready be validated)
            let newstate = WEAPONINFO[p.readyweapon].downstate;
            self.set_psprite(player, PS_WEAPON, newstate);
            return;
        }

        // check for fire
        //  the missile launcher and bfg do not auto fire
        if p.cmd.buttons & BT_ATTACK != 0 {
            if !p.attackdown || (p.readyweapon != WP_MISSILE && p.readyweapon != WP_BFG) {
                self.players[player].attackdown = true;
                self.fire_weapon(player);
                return;
            }
        } else {
            self.players[player].attackdown = false;
        }

        // bob the weapon based on movement speed
        let bob = self.players[player].bob;
        let mut angle = 128i32.wrapping_mul(self.leveltime) as usize & FINEMASK;
        let psp = &mut self.players[player].psprites[position];
        psp.sx = FRACUNIT + bob.mul(fine_cosine(angle));
        angle &= FINEANGLES / 2 - 1;
        psp.sy = WEAPONTOP + bob.mul(fine_sine(angle));
    }

    /// `A_Lower`: lowers current weapon, and changes weapon at bottom.
    fn a_lower(&mut self, player: usize, position: usize) {
        let psp = &mut self.players[player].psprites[position];
        psp.sy += LOWERSPEED;

        // Is already down.
        if psp.sy < WEAPONBOTTOM {
            return;
        }

        // Player is dead.
        if self.players[player].playerstate == PlayerState::Dead {
            self.players[player].psprites[position].sy = WEAPONBOTTOM;

            // don't bring weapon back up
            return;
        }

        // The old weapon has been lowered off the screen,
        // so change the weapon and start raising it
        if self.players[player].health == 0 {
            // Player is dead, so keep the weapon off screen.
            self.set_psprite(player, PS_WEAPON, S_NULL);
            return;
        }

        self.players[player].readyweapon = self.players[player].pendingweapon;

        self.bring_up_weapon(player);
    }

    /// `P_MovePsprites`: called every tic by player thinking routine.
    pub(super) fn move_psprites(&mut self, player: usize) {
        for i in 0..NUMPSPRITES {
            let psp = &mut self.players[player].psprites[i];

            // a null state means not active
            if let Some(state) = psp.state {
                // drop tic count and possibly change state

                // a -1 tic count never changes
                if psp.tics != -1 {
                    psp.tics -= 1;
                    if psp.tics == 0 {
                        self.set_psprite(player, i, STATES[state].nextstate);
                    }
                }
            }
        }

        let weapon = self.players[player].psprites[PS_WEAPON];
        let flash = &mut self.players[player].psprites[PS_FLASH];
        flash.sx = weapon.sx;
        flash.sy = weapon.sy;
    }
}
