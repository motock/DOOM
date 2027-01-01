//! The weapon in the player's hands, after `p_pspr.c`.
//!
//! The weapon comes up, bobs, fires, goes down and is changed.

use super::map::{MELEERANGE, MISSILERANGE};
use super::player::*;
use super::thinker::ThinkerId;
use super::user::BT_ATTACK;
use super::{GameMode, World};
use crate::angle::{Angle, ANG180, ANG90, FINEANGLES, FINEMASK};
use crate::fixed::Fixed;
use crate::fixed::FRACUNIT;
use crate::info::*;
use crate::render::point_to_angle2;
use crate::tables::{fine_cosine, fine_sine};

/// The cells one shot of the BFG takes.
const BFGCELLS: i32 = 40;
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
            Action::ReFire => self.a_refire_weapon(player),
            Action::CloseShotgun2 => {
                let mo = self.body(player);
                self.mobj_sound(mo, SFX_DBCLS);
                self.a_refire_weapon(player)
            }
            Action::CheckReload => _ = self.check_ammo(player),
            Action::GunFlash => self.a_gun_flash(player),
            Action::Punch => self.a_punch(player),
            Action::Saw => self.a_saw(player),
            Action::FireMissile => self.a_fire_missile(player, 1, MT_ROCKET),
            Action::FireBFG => self.a_fire_missile(player, BFGCELLS, MT_BFG),
            Action::FirePlasma => self.a_fire_plasma(player),
            Action::FirePistol => self.a_fire_bullets(player, 1, 0),
            Action::FireShotgun => self.a_fire_bullets(player, 7, 0),
            Action::FireShotgun2 => self.a_fire_shotgun2(player),
            Action::FireCGun => self.a_fire_cgun(player, position),
            // These only make a sound.
            Action::BFGsound | Action::OpenShotgun2 | Action::LoadShotgun2 => {
                let mo = self.body(player);
                let sfx = match action {
                    Action::BFGsound => SFX_BFG,
                    Action::OpenShotgun2 => SFX_DBOPN,
                    _ => SFX_DBLOAD,
                };
                self.mobj_sound(mo, sfx);
            }
            other => panic!("not a weapon's action: {other:?}"),
        }
    }

    /// `P_BringUpWeapon`: starts bringing the pending weapon up from
    /// the bottom of the screen. Uses player.
    pub(super) fn bring_up_weapon(&mut self, player: usize) {
        let p = &mut self.players[player];
        if p.pendingweapon == WP_NOCHANGE {
            p.pendingweapon = p.readyweapon;
        }

        if p.pendingweapon == WP_CHAINSAW {
            if let Some(mo) = p.mo {
                self.mobj_sound(mo, SFX_SAWUP);
            }
        }
        let p = &mut self.players[player];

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

        if self.players[player].readyweapon == WP_CHAINSAW
            && self.players[player].psprites[position].state == Some(S_SAW)
        {
            self.mobj_sound(mo, SFX_SAWIDL);
        }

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

    /// `A_ReFire`: the player can re-fire the weapon without lowering
    /// it entirely.
    fn a_refire_weapon(&mut self, player: usize) {
        let p = &mut self.players[player];

        // check for fire
        //  (if a weaponchange is pending, let it go through instead)
        if p.cmd.buttons & BT_ATTACK != 0 && p.pendingweapon == WP_NOCHANGE && p.health != 0 {
            p.refire += 1;
            self.fire_weapon(player);
        } else {
            p.refire = 0;
            self.check_ammo(player);
        }
    }

    /// The body of the player.
    fn body(&self, player: usize) -> ThinkerId {
        self.players[player].mo.expect("a player has a body")
    }

    /// Starts the muzzle flash of the weapon in hand, some states on.
    fn flash(&mut self, player: usize, offset: usize) {
        let state = WEAPONINFO[self.players[player].readyweapon].flashstate + offset;
        self.set_psprite(player, PS_FLASH, state);
    }

    /// Takes ammunition for the weapon in hand.
    fn use_ammo(&mut self, player: usize, count: i32) {
        let ammo = WEAPONINFO[self.players[player].readyweapon].ammo;
        self.players[player].ammo[ammo] -= count;
    }

    /// `A_GunFlash`
    fn a_gun_flash(&mut self, player: usize) {
        let mo = self.body(player);
        self.set_mobj_state(mo, S_PLAY_ATK2);
        self.flash(player, 0);
    }

    //
    // WEAPON ATTACKS
    //

    /// `A_Punch`
    fn a_punch(&mut self, player: usize) {
        let mo = self.body(player);
        let mut damage = (self.rng.p_random() % 10 + 1) << 1;

        if self.players[player].powers[PW_STRENGTH] != 0 {
            damage *= 10;
        }

        let mut angle = self.thinkers.mobj(mo).angle;
        angle += Angle(((self.rng.p_random() - self.rng.p_random()) << 18) as u32);
        let slope = self.aim_line_attack(mo, angle, MELEERANGE);
        self.line_attack(mo, angle, MELEERANGE, slope, damage);

        // turn to face target
        if let Some(target) = self.mv.linetarget {
            self.mobj_sound(mo, SFX_PUNCH);
            let (tx, ty) = (self.thinkers.mobj(target).x, self.thinkers.mobj(target).y);
            let m = self.thinkers.mobj_mut(mo);
            m.angle = point_to_angle2(m.x, m.y, tx, ty);
        }
    }

    /// `A_Saw`
    fn a_saw(&mut self, player: usize) {
        let mo = self.body(player);
        let damage = 2 * (self.rng.p_random() % 10 + 1);
        let mut angle = self.thinkers.mobj(mo).angle;
        angle += Angle(((self.rng.p_random() - self.rng.p_random()) << 18) as u32);

        // use meleerange + 1 se the puff doesn't skip the flash
        let range = MELEERANGE + Fixed(1);
        let slope = self.aim_line_attack(mo, angle, range);
        self.line_attack(mo, angle, range, slope, damage);

        let Some(target) = self.mv.linetarget else {
            self.mobj_sound(mo, SFX_SAWFUL);
            return;
        };
        self.mobj_sound(mo, SFX_SAWHIT);

        // turn to face target
        let (tx, ty) = (self.thinkers.mobj(target).x, self.thinkers.mobj(target).y);
        let m = self.thinkers.mobj_mut(mo);
        m.angle = saw_turn(m.angle, point_to_angle2(m.x, m.y, tx, ty));
        m.flags |= MF_JUSTATTACKED;
    }

    /// `A_FireMissile` and `A_FireBFG`
    fn a_fire_missile(&mut self, player: usize, ammo: i32, kind: usize) {
        self.use_ammo(player, ammo);
        let mo = self.body(player);
        self.spawn_player_missile(mo, kind);
    }

    /// `A_FirePlasma`
    fn a_fire_plasma(&mut self, player: usize) {
        self.use_ammo(player, 1);

        let offset = (self.rng.p_random() & 1) as usize;
        self.flash(player, offset);

        let mo = self.body(player);
        self.spawn_player_missile(mo, MT_PLASMA);
    }

    /// `P_BulletSlope`: sets a slope so a near miss is at aproximately
    /// the height of the intended target
    fn bullet_slope(&mut self, mo: ThinkerId) {
        // see which target is to be aimed at
        let range = Fixed::from_int(16 * 64);
        let mut an = self.thinkers.mobj(mo).angle;
        self.bulletslope = self.aim_line_attack(mo, an, range);

        if self.mv.linetarget.is_none() {
            an += Angle(1 << 26);
            self.bulletslope = self.aim_line_attack(mo, an, range);
            if self.mv.linetarget.is_none() {
                an -= Angle(2 << 26);
                self.bulletslope = self.aim_line_attack(mo, an, range);
            }
        }
    }

    /// `P_GunShot`
    fn gun_shot(&mut self, mo: ThinkerId, accurate: bool) {
        let damage = 5 * (self.rng.p_random() % 3 + 1);
        let mut angle = self.thinkers.mobj(mo).angle;

        if !accurate {
            angle += Angle(((self.rng.p_random() - self.rng.p_random()) << 18) as u32);
        }

        self.line_attack(mo, angle, MISSILERANGE, self.bulletslope, damage);
    }

    /// `A_FirePistol` and `A_FireShotgun`: one shot that is true if
    /// it is the first, or several that scatter.
    fn a_fire_bullets(&mut self, player: usize, shots: i32, flash: usize) {
        let mo = self.body(player);
        self.mobj_sound(mo, if shots == 1 { SFX_PISTOL } else { SFX_SHOTGN });
        self.set_mobj_state(mo, S_PLAY_ATK2);
        self.use_ammo(player, 1);
        self.flash(player, flash);

        self.bullet_slope(mo);

        if shots == 1 {
            let accurate = self.players[player].refire == 0;
            self.gun_shot(mo, accurate);
        } else {
            for _ in 0..shots {
                self.gun_shot(mo, false);
            }
        }
    }

    /// `A_FireShotgun2`
    fn a_fire_shotgun2(&mut self, player: usize) {
        let mo = self.body(player);
        self.mobj_sound(mo, SFX_DSHTGN);
        self.set_mobj_state(mo, S_PLAY_ATK2);
        self.use_ammo(player, 2);
        self.flash(player, 0);

        self.bullet_slope(mo);

        for _ in 0..20 {
            let damage = 5 * (self.rng.p_random() % 3 + 1);
            let mut angle = self.thinkers.mobj(mo).angle;
            angle += Angle(((self.rng.p_random() - self.rng.p_random()) << 19) as u32);
            let slope = self.bulletslope + Fixed((self.rng.p_random() - self.rng.p_random()) << 5);
            self.line_attack(mo, angle, MISSILERANGE, slope, damage);
        }
    }

    /// `A_FireCGun`
    fn a_fire_cgun(&mut self, player: usize, position: usize) {
        let ammo = WEAPONINFO[self.players[player].readyweapon].ammo;
        if self.players[player].ammo[ammo] == 0 {
            // The sound comes all the same; that of a shot is started
            // by a_fire_bullets.
            let body = self.body(player);
            self.mobj_sound(body, SFX_PISTOL);
            return;
        }

        let state = self.players[player].psprites[position]
            .state
            .expect("a firing weapon has a state");
        // The flash follows the barrel: one of two.
        self.a_fire_bullets(player, 1, state.wrapping_sub(S_CHAIN1));
    }

    /// `A_BFGSpray`: spawn a BFG explosion on every monster in view
    pub(super) fn a_bfg_spray(&mut self, mo: ThinkerId) {
        let (angle, source) = {
            let m = self.thinkers.mobj(mo);
            (m.angle, m.target.expect("A_BFGSpray: nobody fired it"))
        };

        // offset angles from its attack angle
        for i in 0..40u32 {
            let an = angle - Angle(ANG90.0 / 2) + Angle((ANG90.0 / 40).wrapping_mul(i));

            // mo->target is the originator (player)
            //  of the missile
            self.aim_line_attack(source, an, Fixed::from_int(16 * 64));

            let Some(target) = self.mv.linetarget else {
                continue;
            };

            let (x, y, z) = {
                let t = self.thinkers.mobj(target);
                (t.x, t.y, t.z + (t.height >> 2))
            };
            self.spawn_mobj(x, y, z, MT_EXTRABFG);

            let mut damage = 0;
            for _ in 0..15 {
                damage += (self.rng.p_random() & 7) + 1;
            }

            self.damage_mobj(target, Some(source), Some(source), damage);
        }
    }
}

/// Where the saw turns the player who looks along `facing` and has
/// hit something in the direction `angle`: the end of `A_Saw`.
fn saw_turn(facing: Angle, angle: Angle) -> Angle {
    let turn = Angle(ANG90.0 / 20);
    let snap = Angle(ANG90.0 / 21);
    // `-ANG90/20` in the original: divided as a signed number, and
    // only then compared as an unsigned one.
    let minus_turn = (-(ANG90.0 as i32) / 20) as u32;

    let diff = (angle - facing).0;
    if diff > ANG180.0 {
        if diff < minus_turn {
            angle + snap
        } else {
            facing - turn
        }
    } else if diff > turn.0 {
        angle - snap
    } else {
        facing + turn
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FACING: Angle = Angle(0x1234_5678);
    const TURN: Angle = Angle(0x4000_0000 / 20);
    const SNAP: Angle = Angle(0x4000_0000 / 21);

    fn turned(diff: u32) -> Angle {
        saw_turn(FACING, FACING + Angle(diff))
    }

    #[test]
    fn the_saw_snaps_to_a_target_far_to_the_right() {
        assert_eq!(turned(0x9000_0000), FACING + Angle(0x9000_0000) + SNAP);
    }

    #[test]
    fn the_saw_turns_away_from_a_target_a_little_to_the_right() {
        assert_eq!(turned(0xffff_ffff), FACING - TURN);
    }

    #[test]
    fn the_saw_snaps_to_a_target_far_to_the_left() {
        let diff = TURN + Angle(1);
        assert_eq!(turned(diff.0), FACING + diff - SNAP);
    }

    #[test]
    fn the_saw_turns_past_a_target_a_little_to_the_left() {
        assert_eq!(turned(0), FACING + TURN);
        assert_eq!(turned(TURN.0), FACING + TURN);
    }

    #[test]
    fn exactly_half_a_turn_counts_as_left() {
        assert_eq!(turned(0x8000_0000), FACING + Angle(0x8000_0000) - SNAP);
        assert_eq!(turned(0x8000_0001), FACING + Angle(0x8000_0001) + SNAP);
    }

    #[test]
    fn the_edge_to_the_right_is_a_twentieth_of_a_quarter_turn() {
        // -ANG90/20 as the C game sees it.
        assert_eq!(turned(0xfccc_cccc), FACING + Angle(0xfccc_cccc) + SNAP);
        assert_eq!(turned(0xfccc_cccd), FACING - TURN);
    }
}
