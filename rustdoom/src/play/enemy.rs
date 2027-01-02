//! How monsters behave, after `p_enemy.c`: they hear, look, chase and
//! attack. Enemies are allways spawned with targetplayer = -1,
//! threshold = 0. Most monsters are spawned unaware of all players,
//! but some can be made preaware.
//!
//! The monsters that only DOOM II has are not all written yet.

use super::doors::DoorKind;
use super::floor::FloorKind;
use super::map::{aprox_distance, MELEERANGE, MISSILERANGE};
use super::mobj::FLOATSPEED;
use super::player::MAXPLAYERS;
use super::sound::Origin;
use super::spec::Exit;
use super::thinker::ThinkerId;
use super::{GameMode, Skill, World};
use crate::angle::{Angle, ANG180, ANG270, ANG90};
use crate::fixed::{Fixed, FRACUNIT};
use crate::info::*;
use crate::level::{ML_SOUNDBLOCK, ML_TWOSIDED};
use crate::render::point_to_angle2;
use crate::tables::{fine_cosine, fine_sine};

// The directions a monster walks in.
const DI_EAST: i32 = 0;
const DI_NORTHEAST: i32 = 1;
const DI_NORTH: i32 = 2;
const DI_NORTHWEST: i32 = 3;
const DI_WEST: i32 = 4;
const DI_SOUTHWEST: i32 = 5;
const DI_SOUTH: i32 = 6;
const DI_SOUTHEAST: i32 = 7;
pub const DI_NODIR: i32 = 8;

// P_NewChaseDir related LUT.
const OPPOSITE: [i32; 9] = [
    DI_WEST,
    DI_SOUTHWEST,
    DI_SOUTH,
    DI_SOUTHEAST,
    DI_EAST,
    DI_NORTHEAST,
    DI_NORTH,
    DI_NORTHWEST,
    DI_NODIR,
];

const DIAGS: [i32; 4] = [DI_NORTHWEST, DI_NORTHEAST, DI_SOUTHWEST, DI_SOUTHEAST];

const XSPEED: [i32; 8] = [FRACUNIT.0, 47000, 0, -47000, -FRACUNIT.0, -47000, 0, 47000];
const YSPEED: [i32; 8] = [0, 47000, FRACUNIT.0, 47000, 0, -47000, -FRACUNIT.0, -47000];

const SKULLSPEED: Fixed = Fixed::from_int(20);

impl World {
    //
    // Called by P_NoiseAlert.
    // Recursively traverse adjacent sectors,
    // sound blocking lines cut off traversal.
    //

    /// `P_RecursiveSound`
    fn recursive_sound(&mut self, sec: usize, soundblocks: i32) {
        // wake up all monsters in this sector
        let sector = &mut self.level.sectors[sec];
        if sector.validcount == self.validcount && sector.soundtraversed <= soundblocks + 1 {
            // already flooded
            return;
        }

        sector.validcount = self.validcount;
        sector.soundtraversed = soundblocks + 1;
        sector.soundtarget = self.soundtarget;

        for i in 0..self.level.sectors[sec].lines.len() {
            let check = self.level.sectors[sec].lines[i];
            if self.level.lines[check].flags & ML_TWOSIDED == 0 {
                continue;
            }

            self.line_opening(check);

            if self.mv.openrange.0 <= 0 {
                // closed door
                continue;
            }

            let line = &self.level.lines[check];
            let front = self.level.sides[line.sidenum[0] as usize].sector;
            let other = if front == sec {
                self.level.sides[line.sidenum[1] as usize].sector
            } else {
                front
            };

            if line.flags & ML_SOUNDBLOCK != 0 {
                if soundblocks == 0 {
                    self.recursive_sound(other, 1);
                }
            } else {
                self.recursive_sound(other, soundblocks);
            }
        }
    }

    /// `P_NoiseAlert`: if a monster yells at a player, it will alert
    /// other monsters to the player.
    pub(super) fn noise_alert(&mut self, target: ThinkerId, emitter: ThinkerId) {
        self.soundtarget = Some(target);
        self.validcount += 1;
        let sector = self.level.subsectors[self.thinkers.mobj(emitter).subsector].sector;
        self.recursive_sound(sector, 0);
    }

    /// `P_CheckMeleeRange`
    fn check_melee_range(&mut self, actor: ThinkerId) -> bool {
        let a = self.thinkers.mobj(actor);
        let Some(target) = a.target else { return false };

        let pl = self.thinkers.mobj(target);
        let dist = aprox_distance(pl.x - a.x, pl.y - a.y);

        if dist >= MELEERANGE - Fixed::from_int(20) + Fixed(pl.info().radius) {
            return false;
        }

        self.check_sight(actor, target)
    }

    /// `P_CheckMissileRange`
    fn check_missile_range(&mut self, actor: ThinkerId) -> bool {
        let target = self
            .thinkers
            .mobj(actor)
            .target
            .expect("P_CheckMissileRange: no target");

        if !self.check_sight(actor, target) {
            return false;
        }

        let a = self.thinkers.mobj_mut(actor);
        if a.flags & MF_JUSTHIT != 0 {
            // the target just hit the enemy,
            // so fight back!
            a.flags &= !MF_JUSTHIT;
            return true;
        }

        if a.reactiontime != 0 {
            // do not attack yet
            return false;
        }

        // OPTIMIZE: get this from a global checksight
        let a = self.thinkers.mobj(actor);
        let t = self.thinkers.mobj(target);
        let mut dist = aprox_distance(a.x - t.x, a.y - t.y) - Fixed::from_int(64);

        if a.info().meleestate == S_NULL {
            // no melee attack, so fire more
            dist -= Fixed::from_int(128);
        }

        let mut dist = dist.0 >> 16;

        if a.kind == MT_VILE && dist > 14 * 64 {
            // too far away
            return false;
        }

        if a.kind == MT_UNDEAD {
            if dist < 196 {
                // close for fist attack
                return false;
            }
            dist >>= 1;
        }

        if a.kind == MT_CYBORG || a.kind == MT_SPIDER || a.kind == MT_SKULL {
            dist >>= 1;
        }

        if dist > 200 {
            dist = 200;
        }

        if a.kind == MT_CYBORG && dist > 160 {
            dist = 160;
        }

        self.rng.p_random() >= dist
    }

    /// `P_Move`: move in the current direction, returns false if the
    /// move is blocked.
    fn p_move(&mut self, actor: ThinkerId) -> bool {
        let a = self.thinkers.mobj(actor);
        if a.movedir == DI_NODIR {
            return false;
        }

        assert!((a.movedir as u32) < 8, "Weird actor->movedir!");

        let speed = a.info().speed;
        let tryx = a.x + Fixed(speed.wrapping_mul(XSPEED[a.movedir as usize]));
        let tryy = a.y + Fixed(speed.wrapping_mul(YSPEED[a.movedir as usize]));

        if !self.try_move(actor, tryx, tryy) {
            // open any specials
            let tmfloorz = self.mv.tmfloorz;
            let floatok = self.mv.floatok;
            let a = self.thinkers.mobj_mut(actor);
            if a.flags & MF_FLOAT != 0 && floatok {
                // must adjust height
                if a.z < tmfloorz {
                    a.z += FLOATSPEED;
                } else {
                    a.z -= FLOATSPEED;
                }

                a.flags |= MF_INFLOAT;
                return true;
            }

            if self.mv.spechit.is_empty() {
                return false;
            }

            a.movedir = DI_NODIR;
            let mut good = false;
            while let Some(ld) = self.mv.spechit.pop() {
                // if the special is not a door
                // that can be opened,
                // return false
                if self.use_special_line(actor, ld, 0) {
                    good = true;
                }
            }
            return good;
        }

        let a = self.thinkers.mobj_mut(actor);
        a.flags &= !MF_INFLOAT;

        if a.flags & MF_FLOAT == 0 {
            a.z = a.floorz;
        }
        true
    }

    /// `P_TryWalk`: attempts to move actor on in its current (ob->
    /// moveangle) direction. If blocked by either a wall or an actor
    /// returns FALSE. If move is either clear or blocked only by a
    /// door, returns TRUE and sets... If a door is in the way, an
    /// OpenDoor call is made to start it opening.
    fn try_walk(&mut self, actor: ThinkerId) -> bool {
        if !self.p_move(actor) {
            return false;
        }

        let count = self.rng.p_random() & 15;
        self.thinkers.mobj_mut(actor).movecount = count;
        true
    }

    /// Sets the direction and tries to walk that way.
    fn try_dir(&mut self, actor: ThinkerId, dir: i32) -> bool {
        self.thinkers.mobj_mut(actor).movedir = dir;
        self.try_walk(actor)
    }

    /// `P_NewChaseDir`
    fn new_chase_dir(&mut self, actor: ThinkerId) {
        let a = self.thinkers.mobj(actor);
        let Some(target) = a.target else {
            panic!("P_NewChaseDir: called with no target");
        };
        let t = self.thinkers.mobj(target);

        let olddir = a.movedir;
        let turnaround = OPPOSITE[olddir as usize];

        let deltax = t.x - a.x;
        let deltay = t.y - a.y;
        let ten = Fixed::from_int(10);

        let mut d1 = if deltax > ten {
            DI_EAST
        } else if deltax < -ten {
            DI_WEST
        } else {
            DI_NODIR
        };

        let mut d2 = if deltay < -ten {
            DI_SOUTH
        } else if deltay > ten {
            DI_NORTH
        } else {
            DI_NODIR
        };

        // try direct route
        if d1 != DI_NODIR && d2 != DI_NODIR {
            let dir = DIAGS[(((deltay.0 < 0) as usize) << 1) + (deltax.0 > 0) as usize];
            self.thinkers.mobj_mut(actor).movedir = dir;
            if dir != turnaround && self.try_walk(actor) {
                return;
            }
        }

        // try other directions
        if self.rng.p_random() > 200 || deltay.abs() > deltax.abs() {
            std::mem::swap(&mut d1, &mut d2);
        }

        if d1 == turnaround {
            d1 = DI_NODIR;
        }
        if d2 == turnaround {
            d2 = DI_NODIR;
        }

        if d1 != DI_NODIR && self.try_dir(actor, d1) {
            // either moved forward or attacked
            return;
        }

        if d2 != DI_NODIR && self.try_dir(actor, d2) {
            return;
        }

        // there is no direct path to the player,
        // so pick another direction.
        if olddir != DI_NODIR && self.try_dir(actor, olddir) {
            return;
        }

        // randomly determine direction of search
        if self.rng.p_random() & 1 != 0 {
            for tdir in DI_EAST..=DI_SOUTHEAST {
                if tdir != turnaround && self.try_dir(actor, tdir) {
                    return;
                }
            }
        } else {
            for tdir in (DI_EAST..=DI_SOUTHEAST).rev() {
                if tdir != turnaround && self.try_dir(actor, tdir) {
                    return;
                }
            }
        }

        if turnaround != DI_NODIR && self.try_dir(actor, turnaround) {
            return;
        }

        // can not move
        self.thinkers.mobj_mut(actor).movedir = DI_NODIR;
    }

    /// `P_LookForPlayers`: if allaround is false, only look 180
    /// degrees in front. Returns true if a player is targeted.
    fn look_for_players(&mut self, actor: ThinkerId, allaround: bool) -> bool {
        let mut c = 0;
        let stop = (self.thinkers.mobj(actor).lastlook - 1) & 3;

        loop {
            let lastlook = self.thinkers.mobj(actor).lastlook;
            let next = (lastlook + 1) & 3;

            if !self.settings.playeringame[lastlook as usize] {
                self.thinkers.mobj_mut(actor).lastlook = next;
                continue;
            }

            let done = c == 2 || lastlook == stop;
            c += 1;
            if done {
                // done looking
                return false;
            }

            let player = &self.players[lastlook as usize];
            let mo = player.mo.expect("a player has a body");

            let seen = 'seen: {
                if player.health <= 0 {
                    // dead
                    break 'seen false;
                }

                if !self.check_sight(actor, mo) {
                    // out of sight
                    break 'seen false;
                }

                if !allaround {
                    let a = self.thinkers.mobj(actor);
                    let p = self.thinkers.mobj(mo);
                    let an = point_to_angle2(a.x, a.y, p.x, p.y) - a.angle;

                    if an.0 > ANG90.0 && an.0 < ANG270.0 {
                        let dist = aprox_distance(p.x - a.x, p.y - a.y);
                        // if real close, react anyway
                        if dist > MELEERANGE {
                            // behind back
                            break 'seen false;
                        }
                    }
                }
                true
            };

            if seen {
                self.thinkers.mobj_mut(actor).target = Some(mo);
                return true;
            }

            self.thinkers.mobj_mut(actor).lastlook = next;
        }
    }

    /// Whether another thing of the same kind is still alive.
    fn others_alive(&self, mo: ThinkerId) -> bool {
        let kind = self.thinkers.mobj(mo).kind;
        self.thinkers
            .mobjs()
            .any(|(id, other)| id != mo && other.kind == kind && other.health > 0)
    }

    /// A line that is nowhere in the map, to start what its tag
    /// names. Returns the line; `forget_line` takes it away again.
    fn junk_line(&mut self, tag: i16) -> usize {
        let mut junk = self.level.lines[0].clone();
        junk.tag = tag;
        junk.special = 0;
        self.level.lines.push(junk);
        self.level.lines.len() - 1
    }

    fn forget_line(&mut self) {
        self.level.lines.pop();
    }

    /// `A_KeenDie`: DOOM II special, map 32. Uses special tag 666.
    fn a_keen_die(&mut self, mo: ThinkerId) {
        self.thinkers.mobj_mut(mo).flags &= !MF_SOLID;

        // scan the remaining thinkers
        // to see if all Keens are dead
        if self.others_alive(mo) {
            // other Keen not dead
            return;
        }

        let junk = self.junk_line(666);
        self.ev_do_door(junk, DoorKind::Open);
        self.forget_line();
    }

    //
    // ACTION ROUTINES
    //

    /// `A_Look`: stay in state until a player is sighted.
    fn a_look(&mut self, actor: ThinkerId) {
        let a = self.thinkers.mobj_mut(actor);
        // any shot will wake up
        a.threshold = 0;
        let ambush = a.flags & MF_AMBUSH != 0;
        let sector = self.level.subsectors[a.subsector].sector;

        let mut seen = false;
        if let Some(targ) = self.level.sectors[sector].soundtarget {
            if self.thinkers.mobj(targ).flags & MF_SHOOTABLE != 0 {
                self.thinkers.mobj_mut(actor).target = Some(targ);

                seen = !ambush || self.check_sight(actor, targ);
            }
        }

        if !seen && !self.look_for_players(actor, false) {
            return;
        }

        // go into chase state
        let info = self.thinkers.mobj(actor).info();
        if info.seesound != 0 {
            let sound = match info.seesound {
                SFX_POSIT1 | SFX_POSIT2 | SFX_POSIT3 => {
                    SFX_POSIT1 + (self.rng.p_random() % 3) as usize
                }
                SFX_BGSIT1 | SFX_BGSIT2 => SFX_BGSIT1 + (self.rng.p_random() % 2) as usize,
                other => other,
            };

            let kind = self.thinkers.mobj(actor).kind;
            if kind == MT_SPIDER || kind == MT_CYBORG {
                // full volume
                self.start_sound(Origin::None, sound);
            } else {
                self.mobj_sound(actor, sound);
            }
        }

        self.set_mobj_state(actor, info.seestate);
    }

    /// `A_Chase`: actor has a melee attack, so it tries to close as
    /// fast as possible
    fn a_chase(&mut self, actor: ThinkerId) {
        let target_health = {
            let a = self.thinkers.mobj(actor);
            a.target.map(|t| self.thinkers.mobj(t).health)
        };
        let a = self.thinkers.mobj_mut(actor);

        if a.reactiontime != 0 {
            a.reactiontime -= 1;
        }

        // modify target threshold
        if a.threshold != 0 {
            if target_health.is_none_or(|health| health <= 0) {
                a.threshold = 0;
            } else {
                a.threshold -= 1;
            }
        }

        // turn towards movement direction if not there yet
        if a.movedir < 8 {
            a.angle.0 &= 7 << 29;
            let delta = a.angle.0.wrapping_sub((a.movedir as u32) << 29) as i32;

            if delta > 0 {
                a.angle -= Angle(ANG90.0 / 2);
            } else if delta < 0 {
                a.angle += Angle(ANG90.0 / 2);
            }
        }

        let info = a.info();
        let target = a.target;
        let target = match target {
            Some(t) if self.thinkers.mobj(t).flags & MF_SHOOTABLE != 0 => t,
            _ => {
                // look for a new target
                if self.look_for_players(actor, true) {
                    // got a new target
                    return;
                }

                self.set_mobj_state(actor, info.spawnstate);
                return;
            }
        };

        let fast = self.settings.skill == Skill::Nightmare || self.settings.fastparm;

        // do not attack twice in a row
        let a = self.thinkers.mobj_mut(actor);
        if a.flags & MF_JUSTATTACKED != 0 {
            a.flags &= !MF_JUSTATTACKED;
            if !fast {
                self.new_chase_dir(actor);
            }
            return;
        }

        // check for melee attack
        if info.meleestate != S_NULL && self.check_melee_range(actor) {
            if info.attacksound != 0 {
                self.mobj_sound(actor, info.attacksound);
            }
            self.set_mobj_state(actor, info.meleestate);
            return;
        }

        // check for missile attack
        if info.missilestate != S_NULL {
            let waiting = !fast && self.thinkers.mobj(actor).movecount != 0;
            if !waiting && self.check_missile_range(actor) {
                self.set_mobj_state(actor, info.missilestate);
                self.thinkers.mobj_mut(actor).flags |= MF_JUSTATTACKED;
                return;
            }
        }

        // possibly choose another target
        if self.settings.netgame
            && self.thinkers.mobj(actor).threshold == 0
            && !self.check_sight(actor, target)
            && self.look_for_players(actor, true)
        {
            // got a new target
            return;
        }

        // chase towards player
        let a = self.thinkers.mobj_mut(actor);
        a.movecount -= 1;
        if a.movecount < 0 || !self.p_move(actor) {
            self.new_chase_dir(actor);
        }

        // make active sound
        if info.activesound != 0 && self.rng.p_random() < 3 {
            self.mobj_sound(actor, info.activesound);
        }
    }

    /// `A_FaceTarget`
    fn a_face_target(&mut self, actor: ThinkerId) {
        let a = self.thinkers.mobj(actor);
        let Some(target) = a.target else { return };
        let t = self.thinkers.mobj(target);

        let angle = point_to_angle2(a.x, a.y, t.x, t.y);
        let shadow = t.flags & MF_SHADOW != 0;

        let a = self.thinkers.mobj_mut(actor);
        a.flags &= !MF_AMBUSH;
        a.angle = angle;

        if shadow {
            let spread = (self.rng.p_random() - self.rng.p_random()) << 21;
            self.thinkers.mobj_mut(actor).angle += Angle(spread as u32);
        }
    }

    /// One shot of a soldier, a little off its aim.
    fn soldier_shot(&mut self, actor: ThinkerId, bangle: Angle, slope: Fixed) {
        let angle = bangle + Angle(((self.rng.p_random() - self.rng.p_random()) << 20) as u32);
        let damage = ((self.rng.p_random() % 5) + 1) * 3;
        self.line_attack(actor, angle, MISSILERANGE, slope, damage);
    }

    /// `A_PosAttack`, `A_SPosAttack` and `A_CPosAttack`: the soldiers
    /// fire a number of shots.
    fn a_pos_attack(&mut self, actor: ThinkerId, shots: i32, sound: usize) {
        if self.thinkers.mobj(actor).target.is_none() {
            return;
        }
        // The pistol sounds after taking aim, the shotgun before.
        if sound != SFX_PISTOL {
            self.mobj_sound(actor, sound);
        }

        self.a_face_target(actor);
        let bangle = self.thinkers.mobj(actor).angle;
        let slope = self.aim_line_attack(actor, bangle, MISSILERANGE);

        if sound == SFX_PISTOL {
            self.mobj_sound(actor, sound);
        }
        for _ in 0..shots {
            self.soldier_shot(actor, bangle, slope);
        }
    }

    /// `A_CPosRefire` and `A_SpidRefire`: keep firing unless target
    /// got out of sight.
    fn a_refire(&mut self, actor: ThinkerId, chance: i32) {
        self.a_face_target(actor);

        if self.rng.p_random() < chance {
            return;
        }

        let stop = match self.thinkers.mobj(actor).target {
            None => true,
            Some(t) => self.thinkers.mobj(t).health <= 0 || !self.check_sight(actor, t),
        };
        if stop {
            let seestate = self.thinkers.mobj(actor).info().seestate;
            self.set_mobj_state(actor, seestate);
        }
    }

    /// A monster that claws when close and throws something when not:
    /// `A_TroopAttack`, `A_HeadAttack`, `A_BruisAttack`.
    fn a_claw_or_missile(
        &mut self,
        actor: ThinkerId,
        face: bool,
        claw: bool,
        sides: i32,
        scale: i32,
        missile: usize,
    ) {
        let Some(target) = self.thinkers.mobj(actor).target else {
            return;
        };

        if face {
            self.a_face_target(actor);
        }
        if self.check_melee_range(actor) {
            if claw {
                self.mobj_sound(actor, SFX_CLAW);
            }
            let damage = (self.rng.p_random() % sides + 1) * scale;
            self.damage_mobj(target, Some(actor), Some(actor), damage);
            return;
        }

        // launch a missile
        self.spawn_missile(actor, target, missile);
    }

    /// A monster that only bites or punches: `A_SargAttack`,
    /// `A_SkelFist`.
    fn a_melee(&mut self, actor: ThinkerId, scale: i32, sound: Option<usize>) {
        let Some(target) = self.thinkers.mobj(actor).target else {
            return;
        };

        self.a_face_target(actor);
        if self.check_melee_range(actor) {
            let damage = ((self.rng.p_random() % 10) + 1) * scale;
            if let Some(sound) = sound {
                self.mobj_sound(actor, sound);
            }
            self.damage_mobj(target, Some(actor), Some(actor), damage);
        }
    }

    /// A monster that only throws something: `A_CyberAttack`,
    /// `A_BspiAttack`.
    fn a_missile(&mut self, actor: ThinkerId, missile: usize) {
        let Some(target) = self.thinkers.mobj(actor).target else {
            return;
        };

        self.a_face_target(actor);
        self.spawn_missile(actor, target, missile);
    }

    /// `A_SkullAttack`: fly at the player like a missile.
    fn a_skull_attack(&mut self, actor: ThinkerId) {
        let Some(dest) = self.thinkers.mobj(actor).target else {
            return;
        };

        self.thinkers.mobj_mut(actor).flags |= MF_SKULLFLY;

        let attacksound = self.thinkers.mobj(actor).info().attacksound;
        self.mobj_sound(actor, attacksound);

        self.a_face_target(actor);
        let (dx, dy, dz, dheight) = {
            let d = self.thinkers.mobj(dest);
            (d.x, d.y, d.z, d.height)
        };
        let a = self.thinkers.mobj_mut(actor);
        let an = a.angle.fine();
        a.momx = SKULLSPEED.mul(fine_cosine(an));
        a.momy = SKULLSPEED.mul(fine_sine(an));
        let mut dist = aprox_distance(dx - a.x, dy - a.y).0 / SKULLSPEED.0;

        if dist < 1 {
            dist = 1;
        }
        a.momz = Fixed((dz + (dheight >> 1) - a.z).0 / dist);
    }

    /// `A_PainShootSkull`: spawn a lost soul and launch it at the
    /// target
    fn a_pain_shoot_skull(&mut self, actor: ThinkerId, angle: Angle) {
        // count total number of skull currently on the level
        let count = self
            .thinkers
            .mobjs()
            .filter(|(_, m)| m.kind == MT_SKULL)
            .count();

        // if there are allready 20 skulls on the level,
        // don't spit another one
        if count > 20 {
            return;
        }

        // okay, there's playe for another one
        let a = self.thinkers.mobj(actor);
        let an = angle.fine();

        let prestep = Fixed(4 * FRACUNIT.0 + 3 * (a.info().radius + MOBJINFO[MT_SKULL].radius) / 2);

        let x = a.x + prestep.mul(fine_cosine(an));
        let y = a.y + prestep.mul(fine_sine(an));
        let z = a.z + Fixed::from_int(8);
        let target = a.target;

        let newmobj = self.spawn_mobj(x, y, z, MT_SKULL);

        // Check for movements.
        if !self.try_move(newmobj, x, y) {
            // kill it immediately
            self.damage_mobj(newmobj, Some(actor), Some(actor), 10000);
            return;
        }

        self.thinkers.mobj_mut(newmobj).target = target;
        self.a_skull_attack(newmobj);
    }

    /// `A_Scream`: the sound of dying, which is one of a few for some
    /// monsters.
    fn a_scream(&mut self, actor: ThinkerId) {
        let sound = match self.thinkers.mobj(actor).info().deathsound {
            0 => return,
            SFX_PODTH1 | SFX_PODTH2 | SFX_PODTH3 => SFX_PODTH1 + (self.rng.p_random() % 3) as usize,
            SFX_BGDTH1 | SFX_BGDTH2 => SFX_BGDTH1 + (self.rng.p_random() % 2) as usize,
            other => other,
        };

        // Check for bosses.
        let kind = self.thinkers.mobj(actor).kind;
        if kind == MT_SPIDER || kind == MT_CYBORG {
            // full volume
            self.start_sound(Origin::None, sound);
        } else {
            self.mobj_sound(actor, sound);
        }
    }

    /// `A_BossDeath`: possibly trigger special effects if on first
    /// boss level
    fn a_boss_death(&mut self, mo: ThinkerId) {
        let kind = self.thinkers.mobj(mo).kind;
        let (episode, map) = (self.settings.episode, self.settings.map);
        let commercial = self.settings.mode == GameMode::Commercial;

        let wanted = if commercial {
            map == 7 && (kind == MT_FATSO || kind == MT_BABY)
        } else {
            match episode {
                1 => map == 8 && kind == MT_BRUISER,
                2 => map == 8 && kind == MT_CYBORG,
                3 => map == 8 && kind == MT_SPIDER,
                4 => (map == 6 && kind == MT_CYBORG) || (map == 8 && kind == MT_SPIDER),
                _ => map == 8,
            }
        };
        if !wanted {
            return;
        }

        // make sure there is a player alive for victory
        if !(0..MAXPLAYERS).any(|i| self.settings.playeringame[i] && self.players[i].health > 0) {
            // no one left alive, so do not end game
            return;
        }

        // scan the remaining thinkers to see
        // if all bosses are dead
        if self.others_alive(mo) {
            // other boss not dead
            return;
        }

        // victory!
        let effect = if commercial {
            match kind {
                MT_FATSO => Some((666, FloorKind::LowerFloorToLowest)),
                _ => Some((667, FloorKind::RaiseToTexture)),
            }
        } else {
            match (episode, map) {
                (1, _) | (4, 8) => Some((666, FloorKind::LowerFloorToLowest)),
                (4, 6) => {
                    let junk = self.junk_line(666);
                    self.ev_do_door(junk, DoorKind::BlazeOpen);
                    self.forget_line();
                    return;
                }
                _ => None,
            }
        };

        match effect {
            Some((tag, floor)) => {
                let junk = self.junk_line(tag);
                self.ev_do_floor(junk, floor);
                self.forget_line();
            }
            None => self.exit_level(Exit::Normal),
        }
    }

    /// What a state of a thing does: the `A_` functions.
    pub(super) fn mobj_action(&mut self, action: Action, mobj: ThinkerId) {
        match action {
            Action::Look => self.a_look(mobj),
            Action::Chase => self.a_chase(mobj),
            Action::Hoof | Action::Metal | Action::BabyMetal => {
                let sound = match action {
                    Action::Hoof => SFX_HOOF,
                    Action::Metal => SFX_METAL,
                    _ => SFX_BSPWLK,
                };
                self.mobj_sound(mobj, sound);
                self.a_chase(mobj)
            }
            Action::FaceTarget => self.a_face_target(mobj),
            Action::PosAttack => self.a_pos_attack(mobj, 1, SFX_PISTOL),
            Action::SPosAttack => self.a_pos_attack(mobj, 3, SFX_SHOTGN),
            Action::CPosAttack => self.a_pos_attack(mobj, 1, SFX_SHOTGN),
            Action::CPosRefire => self.a_refire(mobj, 40),
            Action::SpidRefire => self.a_refire(mobj, 10),
            Action::BspiAttack => self.a_missile(mobj, MT_ARACHPLAZ),
            Action::TroopAttack => self.a_claw_or_missile(mobj, true, true, 8, 3, MT_TROOPSHOT),
            Action::SargAttack => self.a_melee(mobj, 4, None),
            Action::HeadAttack => self.a_claw_or_missile(mobj, true, false, 6, 10, MT_HEADSHOT),
            Action::CyberAttack => self.a_missile(mobj, MT_ROCKET),
            Action::BruisAttack => self.a_claw_or_missile(mobj, false, true, 8, 10, MT_BRUISERSHOT),
            Action::SkelWhoosh => {
                if self.thinkers.mobj(mobj).target.is_some() {
                    self.a_face_target(mobj);
                    self.mobj_sound(mobj, SFX_SKESWG);
                }
            }
            Action::SkelFist => self.a_melee(mobj, 6, Some(SFX_SKEPCH)),
            Action::SkullAttack => self.a_skull_attack(mobj),
            Action::PainAttack => {
                if self.thinkers.mobj(mobj).target.is_some() {
                    self.a_face_target(mobj);
                    let angle = self.thinkers.mobj(mobj).angle;
                    self.a_pain_shoot_skull(mobj, angle);
                }
            }
            Action::PainDie => {
                self.thinkers.mobj_mut(mobj).flags &= !MF_SOLID;
                let angle = self.thinkers.mobj(mobj).angle;
                self.a_pain_shoot_skull(mobj, angle + ANG90);
                self.a_pain_shoot_skull(mobj, angle + ANG180);
                self.a_pain_shoot_skull(mobj, angle + ANG270);
            }
            Action::Scream => self.a_scream(mobj),
            // These only make a sound.
            Action::Pain => {
                let painsound = self.thinkers.mobj(mobj).info().painsound;
                if painsound != 0 {
                    self.mobj_sound(mobj, painsound);
                }
            }
            Action::XScream => self.mobj_sound(mobj, SFX_SLOP),
            Action::PlayerScream => {
                // Default death sound.
                let mut sound = SFX_PLDETH;

                if self.settings.mode == GameMode::Commercial
                    && self.thinkers.mobj(mobj).health < -50
                {
                    // IF THE PLAYER DIES
                    // LESS THAN -50% WITHOUT GIBBING
                    sound = SFX_PDIEHI;
                }

                self.mobj_sound(mobj, sound);
            }
            Action::BrainPain => self.start_sound(Origin::None, SFX_BOSPN),
            // `A_Fall`: actor is on ground, it can be walked over
            Action::Fall => self.thinkers.mobj_mut(mobj).flags &= !MF_SOLID,
            Action::Explode => {
                let source = self.thinkers.mobj(mobj).target;
                self.radius_attack(mobj, source, 128);
            }
            Action::BossDeath => self.a_boss_death(mobj),
            Action::KeenDie => self.a_keen_die(mobj),
            Action::BFGSpray => self.a_bfg_spray(mobj),
            Action::BrainDie => self.exit_level(Exit::Normal),
            Action::BrainAwake
            | Action::BrainExplode
            | Action::BrainScream
            | Action::BrainSpit
            | Action::FatAttack1
            | Action::FatAttack2
            | Action::FatAttack3
            | Action::FatRaise
            | Action::Fire
            | Action::FireCrackle
            | Action::SkelMissile
            | Action::SpawnFly
            | Action::SpawnSound
            | Action::StartFire
            | Action::Tracer
            | Action::VileAttack
            | Action::VileChase
            | Action::VileStart
            | Action::VileTarget => self.unported("a DOOM II monster's action"),
            other => panic!("not a thing's action: {other:?}"),
        }
    }
}
