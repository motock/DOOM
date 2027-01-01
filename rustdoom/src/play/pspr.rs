//! The weapon in the player's hands, after `p_pspr.c`.
//!
//! So far only what spawning a player takes: bringing the weapon up.

use super::player::{PS_WEAPON, WEAPONINFO, WP_NOCHANGE};
use super::World;
use crate::fixed::Fixed;
use crate::info::{Action, STATES};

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
            other => todo!("weapon action {other:?}"),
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
}
