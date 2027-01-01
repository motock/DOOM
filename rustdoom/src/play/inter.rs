//! Things meeting things, after `p_inter.c`: picking things up,
//! taking damage and dying.
//!

/// The words, which the build takes from the C game's `d_englsh.h`.
mod text {
    include!(concat!(env!("OUT_DIR"), "/p_text.rs"));
}
pub(super) use text::*;

use super::mobj::ONFLOORZ;
use super::player::*;
use super::sound::Origin;
use super::thinker::ThinkerId;
use super::{Skill, World};
use crate::angle::ANG180;
use crate::fixed::{Fixed, FRACUNIT};
use crate::info::*;
use crate::render::point_to_angle2;
use crate::tables::{fine_cosine, fine_sine};

const BONUSADD: i32 = 6;
const BASETHRESHOLD: i32 = 100;

const INVULNTICS: i32 = 30 * 35;
const INVISTICS: i32 = 60 * 35;
const INFRATICS: i32 = 120 * 35;
const IRONTICS: i32 = 60 * 35;

impl World {
    //
    // GET STUFF
    //

    /// `P_GiveAmmo`: num is the number of clip loads, not the
    /// individual count (0 = 1/2 clip). Returns false if the ammo
    /// can't be picked up at all
    fn give_ammo(&mut self, player: usize, ammo: usize, num: i32) -> bool {
        if ammo == AM_NOAMMO {
            return false;
        }

        assert!(ammo < NUMAMMO, "P_GiveAmmo: bad type {ammo}");

        let skill = self.settings.skill;
        let p = &mut self.players[player];

        if p.ammo[ammo] == p.maxammo[ammo] {
            return false;
        }

        let mut num = if num != 0 {
            num * CLIPAMMO[ammo]
        } else {
            CLIPAMMO[ammo] / 2
        };

        if skill == Skill::Baby || skill == Skill::Nightmare {
            // give double ammo in trainer mode,
            // you'll need in nightmare
            num <<= 1;
        }

        let oldammo = p.ammo[ammo];
        p.ammo[ammo] += num;

        if p.ammo[ammo] > p.maxammo[ammo] {
            p.ammo[ammo] = p.maxammo[ammo];
        }

        // If non zero ammo,
        // don't change up weapons,
        // player was lower on purpose.
        if oldammo != 0 {
            return true;
        }

        // We were down to zero,
        // so select a new weapon.
        // Preferences are not user selectable.
        match ammo {
            AM_CLIP => {
                if p.readyweapon == WP_FIST {
                    p.pendingweapon = if p.weaponowned[WP_CHAINGUN] {
                        WP_CHAINGUN
                    } else {
                        WP_PISTOL
                    };
                }
            }
            AM_SHELL => {
                if (p.readyweapon == WP_FIST || p.readyweapon == WP_PISTOL)
                    && p.weaponowned[WP_SHOTGUN]
                {
                    p.pendingweapon = WP_SHOTGUN;
                }
            }
            AM_CELL => {
                if (p.readyweapon == WP_FIST || p.readyweapon == WP_PISTOL)
                    && p.weaponowned[WP_PLASMA]
                {
                    p.pendingweapon = WP_PLASMA;
                }
            }
            AM_MISL => {
                if p.readyweapon == WP_FIST && p.weaponowned[WP_MISSILE] {
                    p.pendingweapon = WP_MISSILE;
                }
            }
            _ => {}
        }

        true
    }

    /// `P_GiveWeapon`: the weapon name may have a MF_DROPPED flag ored
    /// in.
    fn give_weapon(&mut self, player: usize, weapon: usize, dropped: bool) -> bool {
        let ammo = WEAPONINFO[weapon].ammo;

        if self.settings.netgame && self.settings.deathmatch != 2 && !dropped {
            // leave placed weapons forever on net games
            if self.players[player].weaponowned[weapon] {
                return false;
            }

            self.players[player].bonuscount += BONUSADD;
            self.players[player].weaponowned[weapon] = true;

            let loads = if self.settings.deathmatch != 0 { 5 } else { 2 };
            self.give_ammo(player, ammo, loads);
            self.players[player].pendingweapon = weapon;

            if player == self.settings.consoleplayer {
                self.start_sound(Origin::None, SFX_WPNUP);
            }
            return false;
        }

        let gaveammo = if ammo != AM_NOAMMO {
            // give one clip with a dropped weapon,
            // two clips with a found weapon
            self.give_ammo(player, ammo, if dropped { 1 } else { 2 })
        } else {
            false
        };

        let p = &mut self.players[player];
        let gaveweapon = if p.weaponowned[weapon] {
            false
        } else {
            p.weaponowned[weapon] = true;
            p.pendingweapon = weapon;
            true
        };

        gaveweapon || gaveammo
    }

    /// `P_GiveBody`: returns false if the body isn't needed at all
    fn give_body(&mut self, player: usize, num: i32) -> bool {
        let p = &mut self.players[player];
        if p.health >= MAXHEALTH {
            return false;
        }

        p.health += num;
        if p.health > MAXHEALTH {
            p.health = MAXHEALTH;
        }
        let health = p.health;
        let mo = p.mo.expect("a player has a body");
        self.thinkers.mobj_mut(mo).health = health;

        true
    }

    /// `P_GiveArmor`: returns false if the armor is worse than the
    /// current armor.
    fn give_armor(&mut self, player: usize, armortype: i32) -> bool {
        let p = &mut self.players[player];
        let hits = armortype * 100;
        if p.armorpoints >= hits {
            // don't pick up
            return false;
        }

        p.armortype = armortype;
        p.armorpoints = hits;

        true
    }

    /// `P_GiveCard`
    fn give_card(&mut self, player: usize, card: usize) {
        let p = &mut self.players[player];
        if p.cards[card] {
            return;
        }

        p.bonuscount = BONUSADD;
        p.cards[card] = true;
    }

    /// `P_GivePower`
    pub fn give_power(&mut self, player: usize, power: usize) -> bool {
        match power {
            PW_INVULNERABILITY => {
                self.players[player].powers[power] = INVULNTICS;
                true
            }
            PW_INVISIBILITY => {
                self.players[player].powers[power] = INVISTICS;
                let mo = self.players[player].mo.expect("a player has a body");
                self.thinkers.mobj_mut(mo).flags |= MF_SHADOW;
                true
            }
            PW_INFRARED => {
                self.players[player].powers[power] = INFRATICS;
                true
            }
            PW_IRONFEET => {
                self.players[player].powers[power] = IRONTICS;
                true
            }
            PW_STRENGTH => {
                self.give_body(player, 100);
                self.players[player].powers[power] = 1;
                true
            }
            _ => {
                if self.players[player].powers[power] != 0 {
                    // already got it
                    return false;
                }

                self.players[player].powers[power] = 1;
                true
            }
        }
    }

    /// `P_TouchSpecialThing`
    pub(super) fn touch_special_thing(&mut self, special: ThinkerId, toucher: ThinkerId) {
        let (sprite, sflags, sz) = {
            let s = self.thinkers.mobj(special);
            (s.sprite, s.flags, s.z)
        };
        let (tz, theight, thealth, tplayer) = {
            let t = self.thinkers.mobj(toucher);
            (t.z, t.height, t.health, t.player)
        };

        let delta = sz - tz;

        if delta > theight || delta < Fixed::from_int(-8) {
            // out of reach
            return;
        }

        // Dead thing touching.
        // Can happen with a sliding player corpse.
        if thealth <= 0 {
            return;
        }

        // The original reads the player of a thing that has none when
        // a monster flagged to pick things up walks over one; no
        // monster is.
        let Some(player) = tplayer else { return };
        let dropped = sflags & MF_DROPPED != 0;
        let netgame = self.settings.netgame;

        let mut sound = SFX_ITEMUP;

        // Identify by sprite.
        match sprite {
            // armor
            SPR_ARM1 => {
                if !self.give_armor(player, 1) {
                    return;
                }
                self.players[player].message = Some(GOTARMOR);
            }
            SPR_ARM2 => {
                if !self.give_armor(player, 2) {
                    return;
                }
                self.players[player].message = Some(GOTMEGA);
            }

            // bonus items
            SPR_BON1 => {
                let p = &mut self.players[player];
                // can go over 100%
                p.health += 1;
                if p.health > 200 {
                    p.health = 200;
                }
                let (health, mo) = (p.health, p.mo.expect("a player has a body"));
                self.thinkers.mobj_mut(mo).health = health;
                self.players[player].message = Some(GOTHTHBONUS);
            }
            SPR_BON2 => {
                let p = &mut self.players[player];
                // can go over 100%
                p.armorpoints += 1;
                if p.armorpoints > 200 {
                    p.armorpoints = 200;
                }
                if p.armortype == 0 {
                    p.armortype = 1;
                }
                self.players[player].message = Some(GOTARMBONUS);
            }
            SPR_SOUL => {
                sound = SFX_GETPOW;
                let p = &mut self.players[player];
                p.health += 100;
                if p.health > 200 {
                    p.health = 200;
                }
                let (health, mo) = (p.health, p.mo.expect("a player has a body"));
                self.thinkers.mobj_mut(mo).health = health;
                self.players[player].message = Some(GOTSUPER);
            }
            SPR_MEGA => {
                sound = SFX_GETPOW;
                if self.settings.mode != super::GameMode::Commercial {
                    return;
                }
                let p = &mut self.players[player];
                p.health = 200;
                let mo = p.mo.expect("a player has a body");
                self.thinkers.mobj_mut(mo).health = 200;
                self.give_armor(player, 2);
                self.players[player].message = Some(GOTMSPHERE);
            }

            // cards
            // leave cards for everyone
            SPR_BKEY | SPR_YKEY | SPR_RKEY | SPR_BSKU | SPR_YSKU | SPR_RSKU => {
                let (card, message) = match sprite {
                    SPR_BKEY => (IT_BLUECARD, GOTBLUECARD),
                    SPR_YKEY => (IT_YELLOWCARD, GOTYELWCARD),
                    SPR_RKEY => (IT_REDCARD, GOTREDCARD),
                    SPR_BSKU => (IT_BLUESKULL, GOTBLUESKUL),
                    SPR_YSKU => (IT_YELLOWSKULL, GOTYELWSKUL),
                    _ => (IT_REDSKULL, GOTREDSKULL),
                };
                if !self.players[player].cards[card] {
                    self.players[player].message = Some(message);
                }
                self.give_card(player, card);
                if netgame {
                    return;
                }
            }

            // medikits, heals
            SPR_STIM => {
                if !self.give_body(player, 10) {
                    return;
                }
                self.players[player].message = Some(GOTSTIM);
            }
            SPR_MEDI => {
                if !self.give_body(player, 25) {
                    return;
                }

                // (The health is looked at after it has been given,
                // so the first of these is hardly ever said.)
                let p = &mut self.players[player];
                if p.health < 25 {
                    p.message = Some(GOTMEDINEED);
                } else {
                    p.message = Some(GOTMEDIKIT);
                }
            }

            // power ups
            SPR_PINV => {
                sound = SFX_GETPOW;
                if !self.give_power(player, PW_INVULNERABILITY) {
                    return;
                }
                self.players[player].message = Some(GOTINVUL);
            }
            SPR_PSTR => {
                sound = SFX_GETPOW;
                if !self.give_power(player, PW_STRENGTH) {
                    return;
                }
                let p = &mut self.players[player];
                if p.readyweapon != WP_FIST {
                    p.pendingweapon = WP_FIST;
                }
                self.players[player].message = Some(GOTBERSERK);
            }
            SPR_PINS => {
                sound = SFX_GETPOW;
                if !self.give_power(player, PW_INVISIBILITY) {
                    return;
                }
                self.players[player].message = Some(GOTINVIS);
            }
            SPR_SUIT => {
                sound = SFX_GETPOW;
                if !self.give_power(player, PW_IRONFEET) {
                    return;
                }
                self.players[player].message = Some(GOTSUIT);
            }
            SPR_PMAP => {
                sound = SFX_GETPOW;
                if !self.give_power(player, PW_ALLMAP) {
                    return;
                }
                self.players[player].message = Some(GOTMAP);
            }
            SPR_PVIS => {
                sound = SFX_GETPOW;
                if !self.give_power(player, PW_INFRARED) {
                    return;
                }
                self.players[player].message = Some(GOTVISOR);
            }

            // ammo
            SPR_CLIP => {
                if !self.give_ammo(player, AM_CLIP, if dropped { 0 } else { 1 }) {
                    return;
                }
                self.players[player].message = Some(GOTCLIP);
            }
            SPR_AMMO => {
                if !self.give_ammo(player, AM_CLIP, 5) {
                    return;
                }
                self.players[player].message = Some(GOTCLIPBOX);
            }
            SPR_ROCK => {
                if !self.give_ammo(player, AM_MISL, 1) {
                    return;
                }
                self.players[player].message = Some(GOTROCKET);
            }
            SPR_BROK => {
                if !self.give_ammo(player, AM_MISL, 5) {
                    return;
                }
                self.players[player].message = Some(GOTROCKBOX);
            }
            SPR_CELL => {
                if !self.give_ammo(player, AM_CELL, 1) {
                    return;
                }
                self.players[player].message = Some(GOTCELL);
            }
            SPR_CELP => {
                if !self.give_ammo(player, AM_CELL, 5) {
                    return;
                }
                self.players[player].message = Some(GOTCELLBOX);
            }
            SPR_SHEL => {
                if !self.give_ammo(player, AM_SHELL, 1) {
                    return;
                }
                self.players[player].message = Some(GOTSHELLS);
            }
            SPR_SBOX => {
                if !self.give_ammo(player, AM_SHELL, 5) {
                    return;
                }
                self.players[player].message = Some(GOTSHELLBOX);
            }
            SPR_BPAK => {
                let p = &mut self.players[player];
                if !p.backpack {
                    for max in &mut p.maxammo {
                        *max *= 2;
                    }
                    p.backpack = true;
                }
                for i in 0..NUMAMMO {
                    self.give_ammo(player, i, 1);
                }
                self.players[player].message = Some(GOTBACKPACK);
            }

            // weapons
            SPR_BFUG => {
                sound = SFX_WPNUP;
                if !self.give_weapon(player, WP_BFG, false) {
                    return;
                }
                self.players[player].message = Some(GOTBFG9000);
            }
            SPR_MGUN => {
                sound = SFX_WPNUP;
                if !self.give_weapon(player, WP_CHAINGUN, dropped) {
                    return;
                }
                self.players[player].message = Some(GOTCHAINGUN);
            }
            SPR_CSAW => {
                sound = SFX_WPNUP;
                if !self.give_weapon(player, WP_CHAINSAW, false) {
                    return;
                }
                self.players[player].message = Some(GOTCHAINSAW);
            }
            SPR_LAUN => {
                sound = SFX_WPNUP;
                if !self.give_weapon(player, WP_MISSILE, false) {
                    return;
                }
                self.players[player].message = Some(GOTLAUNCHER);
            }
            SPR_PLAS => {
                sound = SFX_WPNUP;
                if !self.give_weapon(player, WP_PLASMA, false) {
                    return;
                }
                self.players[player].message = Some(GOTPLASMA);
            }
            SPR_SHOT => {
                sound = SFX_WPNUP;
                if !self.give_weapon(player, WP_SHOTGUN, dropped) {
                    return;
                }
                self.players[player].message = Some(GOTSHOTGUN);
            }
            SPR_SGN2 => {
                sound = SFX_WPNUP;
                if !self.give_weapon(player, WP_SUPERSHOTGUN, dropped) {
                    return;
                }
                self.players[player].message = Some(GOTSHOTGUN2);
            }

            _ => panic!("P_SpecialThing: Unknown gettable thing"),
        }

        if sflags & MF_COUNTITEM != 0 {
            self.players[player].itemcount += 1;
        }
        self.remove_mobj(special);
        self.players[player].bonuscount += BONUSADD;
        if player == self.settings.consoleplayer {
            self.start_sound(Origin::None, sound);
        }
    }

    /// `P_KillMobj`
    fn kill_mobj(&mut self, source: Option<ThinkerId>, target: ThinkerId) {
        let source_player = source.and_then(|s| self.thinkers.mobj(s).player);

        let t = self.thinkers.mobj_mut(target);
        t.flags &= !(MF_SHOOTABLE | MF_FLOAT | MF_SKULLFLY);

        if t.kind != MT_SKULL {
            t.flags &= !MF_NOGRAVITY;
        }

        t.flags |= MF_CORPSE | MF_DROPOFF;
        t.height = t.height >> 2;

        let countkill = t.flags & MF_COUNTKILL != 0;
        let target_player = t.player;

        if let Some(sp) = source_player {
            // count for intermission
            if countkill {
                self.players[sp].killcount += 1;
            }

            if let Some(tp) = target_player {
                self.players[sp].frags[tp] += 1;
            }
        } else if !self.settings.netgame && countkill {
            // count all monster deaths,
            // even those caused by other monsters
            self.players[0].killcount += 1;
        }

        if let Some(tp) = target_player {
            // count environment kills against you
            if source.is_none() {
                self.players[tp].frags[tp] += 1;
            }

            self.thinkers.mobj_mut(target).flags &= !MF_SOLID;
            self.players[tp].playerstate = PlayerState::Dead;
            // P_DropWeapon
            let downstate = WEAPONINFO[self.players[tp].readyweapon].downstate;
            self.set_psprite(tp, PS_WEAPON, downstate);

            if tp == self.settings.consoleplayer {
                // don't die in auto map,
                // switch view prior to dying
                self.am_stop = true;
            }
        }

        let t = self.thinkers.mobj(target);
        let info = t.info();
        let state = if t.health < -info.spawnhealth && info.xdeathstate != S_NULL {
            info.xdeathstate
        } else {
            info.deathstate
        };
        self.set_mobj_state(target, state);

        let random = self.rng.p_random() & 3;
        let t = self.thinkers.mobj_mut(target);
        t.tics -= random;

        if t.tics < 1 {
            t.tics = 1;
        }

        // Drop stuff.
        // This determines the kind of object spawned
        // during the death frame of a thing.
        let item = match t.kind {
            MT_WOLFSS | MT_POSSESSED => MT_CLIP,
            MT_SHOTGUY => MT_SHOTGUN,
            MT_CHAINGUY => MT_CHAINGUN,
            _ => return,
        };

        let (x, y) = (t.x, t.y);
        let mo = self.spawn_mobj(x, y, ONFLOORZ, item);
        // special versions of items
        self.thinkers.mobj_mut(mo).flags |= MF_DROPPED;
    }

    /// `P_DamageMobj`: damages both enemies and players.
    ///
    /// "inflictor" is the thing that caused the damage: creature or
    /// missile, can be NULL (slime, etc). "source" is the thing to
    /// target after taking damage: creature or NULL. Source and
    /// inflictor are the same for melee attacks. Source can be NULL
    /// for slime, barrel explosions and other environmental stuff.
    pub fn damage_mobj(
        &mut self,
        target: ThinkerId,
        inflictor: Option<ThinkerId>,
        source: Option<ThinkerId>,
        mut damage: i32,
    ) {
        let t = self.thinkers.mobj_mut(target);

        if t.flags & MF_SHOOTABLE == 0 {
            // shouldn't happen...
            return;
        }

        if t.health <= 0 {
            return;
        }

        if t.flags & MF_SKULLFLY != 0 {
            t.momx = Fixed::ZERO;
            t.momy = Fixed::ZERO;
            t.momz = Fixed::ZERO;
        }

        let player = t.player;
        if player.is_some() && self.settings.skill == Skill::Baby {
            // take half damage in trainer mode
            damage >>= 1;
        }

        // Some close combat weapons should not
        // inflict thrust and push the victim out of reach,
        // thus kick away unless using the chainsaw.
        let chainsaw = source
            .and_then(|s| self.thinkers.mobj(s).player)
            .is_some_and(|p| self.players[p].readyweapon == WP_CHAINSAW);

        let t = self.thinkers.mobj(target);
        if let Some(inflictor) = inflictor {
            if t.flags & MF_NOCLIP == 0 && !chainsaw {
                let i = self.thinkers.mobj(inflictor);
                let mut ang = point_to_angle2(i.x, i.y, t.x, t.y);

                let mut thrust =
                    damage.wrapping_mul(FRACUNIT.0 >> 3).wrapping_mul(100) / t.info().mass;

                // make fall forwards sometimes
                if damage < 40
                    && damage > t.health
                    && t.z - i.z > Fixed::from_int(64)
                    && self.rng.p_random() & 1 != 0
                {
                    ang += ANG180;
                    thrust = thrust.wrapping_mul(4);
                }

                let ang = ang.fine();
                let t = self.thinkers.mobj_mut(target);
                t.momx += Fixed(thrust).mul(fine_cosine(ang));
                t.momy += Fixed(thrust).mul(fine_sine(ang));
            }
        }

        // player specific
        if let Some(p) = player {
            let t = self.thinkers.mobj(target);

            // end of game hell hack
            if self.level.sectors[self.level.subsectors[t.subsector].sector].special == 11
                && damage >= t.health
            {
                damage = t.health - 1;
            }

            let player = &mut self.players[p];

            // Below certain threshold,
            // ignore damage in GOD mode, or with INVUL power.
            if damage < 1000
                && (player.cheats & CF_GODMODE != 0 || player.powers[PW_INVULNERABILITY] != 0)
            {
                return;
            }

            if player.armortype != 0 {
                let mut saved = if player.armortype == 1 {
                    damage / 3
                } else {
                    damage / 2
                };

                if player.armorpoints <= saved {
                    // armor is used up
                    saved = player.armorpoints;
                    player.armortype = 0;
                }
                player.armorpoints -= saved;
                damage -= saved;
            }

            // mirror mobj health here for Dave
            player.health -= damage;
            if player.health < 0 {
                player.health = 0;
            }

            player.attacker = source;
            // add damage after armor / invuln
            player.damagecount += damage;

            if player.damagecount > 100 {
                // teleport stomp does 10k points...
                player.damagecount = 100;
            }
        }

        // do the damage
        let t = self.thinkers.mobj_mut(target);
        t.health -= damage;
        if t.health <= 0 {
            self.kill_mobj(source, target);
            return;
        }

        let info = t.info();
        if self.rng.p_random() < info.painchance
            && self.thinkers.mobj(target).flags & MF_SKULLFLY == 0
        {
            // fight back!
            self.thinkers.mobj_mut(target).flags |= MF_JUSTHIT;

            self.set_mobj_state(target, info.painstate);
        }

        let t = self.thinkers.mobj_mut(target);
        // we're awake now...
        t.reactiontime = 0;

        if let Some(source) = source {
            if (t.threshold == 0 || t.kind == MT_VILE) && source != target {
                let source_kind = self.thinkers.mobj(source).kind;
                if source_kind != MT_VILE {
                    // if not intent on another player,
                    // chase after this one
                    let t = self.thinkers.mobj_mut(target);
                    t.target = Some(source);
                    t.threshold = BASETHRESHOLD;
                    if t.state == info.spawnstate && info.seestate != S_NULL {
                        self.set_mobj_state(target, info.seestate);
                    }
                }
            }
        }
    }
}
