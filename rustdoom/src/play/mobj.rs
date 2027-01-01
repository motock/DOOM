//! Things in the map, after `p_mobj.h` and `p_mobj.c`.

use super::map::{aprox_distance, MELEERANGE};
use super::player::CF_NOMOMENTUM;
use super::sound::Origin;
use super::thinker::ThinkerId;
use super::World;
use crate::angle::{Angle, ANG45};
use crate::fixed::{Fixed, FRACUNIT};
use crate::info::*;
use crate::level::MapThing;
use crate::render::{point_in_subsector, point_to_angle2};
use crate::tables::{fine_cosine, fine_sine};

/// Asks `spawn_mobj` to put the thing on the floor.
pub const ONFLOORZ: Fixed = Fixed::MIN;
/// Asks `spawn_mobj` to hang the thing from the ceiling.
pub const ONCEILINGZ: Fixed = Fixed::MAX;

/// The flag of a map thing that makes a monster deaf.
pub const MTF_AMBUSH: i16 = 8;

/// A thing in the map (`mobj_t`): a player, a monster, a missile, an
/// item, a decoration.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Mobj {
    // Info for drawing: position.
    pub x: Fixed,
    pub y: Fixed,
    pub z: Fixed,

    /// More list: links in sector (if needed).
    pub snext: Option<ThinkerId>,
    pub sprev: Option<ThinkerId>,

    // More drawing info: to determine current sprite.
    /// Orientation.
    pub angle: Angle,
    /// Used to find patch_t and flip value.
    pub sprite: usize,
    /// Might be ORed with FF_FULLBRIGHT.
    pub frame: i32,

    /// Interaction info, by BLOCKMAP. Links in blocks (if needed).
    pub bnext: Option<ThinkerId>,
    pub bprev: Option<ThinkerId>,

    pub subsector: usize,

    /// The closest interval over all contacted sectors.
    pub floorz: Fixed,
    pub ceilingz: Fixed,

    /// For movement checking.
    pub radius: Fixed,
    pub height: Fixed,

    /// Momentums, used to update position.
    pub momx: Fixed,
    pub momy: Fixed,
    pub momz: Fixed,

    /// If == validcount, already checked.
    pub validcount: i32,

    /// The kind of thing: an index into `MOBJINFO`.
    pub kind: usize,

    /// State tic counter.
    pub tics: i32,
    /// An index into `STATES`.
    pub state: usize,
    pub flags: i32,
    pub health: i32,

    /// Movement direction, movement generation (zig-zagging). 0-7.
    pub movedir: i32,
    /// When 0, select a new dir.
    pub movecount: i32,

    /// Thing being chased/attacked (or `None`), also the originator for
    /// missiles.
    pub target: Option<ThinkerId>,

    /// Reaction time: if non 0, don't attack yet. Used by player to
    /// freeze a bit after teleporting.
    pub reactiontime: i32,

    /// If >0, the target will be chased no matter what (even if shot).
    pub threshold: i32,

    /// Additional info record for player avatars only: which player.
    pub player: Option<usize>,

    /// Player number last looked for.
    pub lastlook: i32,

    /// For nightmare respawn.
    pub spawnpoint: MapThing,

    /// Thing being chased/attacked for tracers.
    pub tracer: Option<ThinkerId>,
}

impl Mobj {
    /// A thing of this kind with everything else zero, as
    /// `P_SpawnMobj` starts from.
    pub fn blank(kind: usize) -> Mobj {
        Mobj {
            x: Fixed::ZERO,
            y: Fixed::ZERO,
            z: Fixed::ZERO,
            snext: None,
            sprev: None,
            angle: Angle(0),
            sprite: 0,
            frame: 0,
            bnext: None,
            bprev: None,
            subsector: 0,
            floorz: Fixed::ZERO,
            ceilingz: Fixed::ZERO,
            radius: Fixed::ZERO,
            height: Fixed::ZERO,
            momx: Fixed::ZERO,
            momy: Fixed::ZERO,
            momz: Fixed::ZERO,
            validcount: 0,
            kind,
            tics: 0,
            state: 0,
            flags: 0,
            health: 0,
            movedir: 0,
            movecount: 0,
            target: None,
            reactiontime: 0,
            threshold: 0,
            player: None,
            lastlook: 0,
            spawnpoint: MapThing {
                x: 0,
                y: 0,
                angle: 0,
                kind: 0,
                options: 0,
            },
            tracer: None,
        }
    }

    /// What kind of thing this is.
    pub fn info(&self) -> &'static MobjInfo {
        &MOBJINFO[self.kind]
    }
}

//
// Movement and states.
//

const STOPSPEED: i32 = 0x1000;
const FRICTION: Fixed = Fixed(0xe800);
pub const GRAVITY: Fixed = FRACUNIT;
pub const MAXMOVE: Fixed = Fixed::from_int(30);
pub const FLOATSPEED: Fixed = Fixed::from_int(4);

/// How many picked up items wait to come back, in the later
/// deathmatch rules.
pub const ITEMQUESIZE: usize = 128;

impl World {
    /// `P_SetMobjState`: returns true if the mobj is still present.
    pub fn set_mobj_state(&mut self, mobj: ThinkerId, mut state: usize) -> bool {
        loop {
            if state == S_NULL {
                self.thinkers.mobj_mut(mobj).state = S_NULL;
                self.remove_mobj(mobj);
                return false;
            }

            let st = &STATES[state];
            let tics = self.state_tics(state);
            let m = self.thinkers.mobj_mut(mobj);
            m.state = state;
            m.tics = tics;
            m.sprite = st.sprite;
            m.frame = st.frame;

            // Modified handling.
            // Call action functions when the state is set
            if st.action != Action::None {
                self.mobj_action(st.action, mobj);
            }

            state = st.nextstate;

            if self.thinkers.mobj(mobj).tics != 0 {
                break;
            }
        }

        true
    }

    /// `P_ExplodeMissile`
    pub fn explode_missile(&mut self, mo: ThinkerId) {
        let m = self.thinkers.mobj_mut(mo);
        m.momx = Fixed::ZERO;
        m.momy = Fixed::ZERO;
        m.momz = Fixed::ZERO;
        let deathstate = m.info().deathstate;

        self.set_mobj_state(mo, deathstate);

        let random = self.rng.p_random() & 3;
        let m = self.thinkers.mobj_mut(mo);
        m.tics -= random;

        if m.tics < 1 {
            m.tics = 1;
        }

        m.flags &= !MF_MISSILE;

        let deathsound = m.info().deathsound;
        if deathsound != 0 {
            self.mobj_sound(mo, deathsound);
        }
    }

    /// `P_XYMovement`
    fn xy_movement(&mut self, mo: ThinkerId) {
        let m = self.thinkers.mobj_mut(mo);

        if m.momx.0 == 0 && m.momy.0 == 0 {
            if m.flags & MF_SKULLFLY != 0 {
                // the skull slammed into something
                m.flags &= !MF_SKULLFLY;
                m.momx = Fixed::ZERO;
                m.momy = Fixed::ZERO;
                m.momz = Fixed::ZERO;
                let spawnstate = m.info().spawnstate;

                self.set_mobj_state(mo, spawnstate);
            }
            return;
        }

        let player = m.player;

        m.momx = m.momx.clamp(-MAXMOVE, MAXMOVE);
        m.momy = m.momy.clamp(-MAXMOVE, MAXMOVE);

        let mut xmove = m.momx;
        let mut ymove = m.momy;

        loop {
            let m = self.thinkers.mobj(mo);
            let (ptryx, ptryy);
            if xmove.0 > MAXMOVE.0 / 2 || ymove.0 > MAXMOVE.0 / 2 {
                ptryx = m.x + Fixed(xmove.0 / 2);
                ptryy = m.y + Fixed(ymove.0 / 2);
                xmove = xmove >> 1;
                ymove = ymove >> 1;
            } else {
                ptryx = m.x + xmove;
                ptryy = m.y + ymove;
                xmove = Fixed::ZERO;
                ymove = Fixed::ZERO;
            }

            if !self.try_move(mo, ptryx, ptryy) {
                // blocked move
                let m = self.thinkers.mobj(mo);
                if m.player.is_some() {
                    // try to slide along it
                    self.slide_move(mo);
                } else if m.flags & MF_MISSILE != 0 {
                    // explode a missile
                    let sky = self.mv.ceilingline.is_some_and(|line| {
                        self.level.lines[line].backsector.is_some_and(|back| {
                            self.level.sectors[back].ceilingpic as i32 == self.skyflatnum
                        })
                    });
                    if sky {
                        // Hack to prevent missiles exploding
                        // against the sky.
                        // Does not handle sky floors.
                        self.remove_mobj(mo);
                        return;
                    }
                    self.explode_missile(mo);
                } else {
                    let m = self.thinkers.mobj_mut(mo);
                    m.momx = Fixed::ZERO;
                    m.momy = Fixed::ZERO;
                }
            }

            if xmove.0 == 0 && ymove.0 == 0 {
                break;
            }
        }

        // slow down
        if let Some(p) = player {
            if self.players[p].cheats & CF_NOMOMENTUM != 0 {
                // debug option for no sliding at all
                let m = self.thinkers.mobj_mut(mo);
                m.momx = Fixed::ZERO;
                m.momy = Fixed::ZERO;
                return;
            }
        }

        let m = self.thinkers.mobj(mo);

        if m.flags & (MF_MISSILE | MF_SKULLFLY) != 0 {
            // no friction for missiles ever
            return;
        }

        if m.z > m.floorz {
            // no friction when airborne
            return;
        }

        if m.flags & MF_CORPSE != 0 {
            // do not stop sliding
            //  if halfway off a step with some momentum
            let quarter = FRACUNIT.0 / 4;
            if (m.momx.0 > quarter
                || m.momx.0 < -quarter
                || m.momy.0 > quarter
                || m.momy.0 < -quarter)
                && m.floorz
                    != self.level.sectors[self.level.subsectors[m.subsector].sector].floorheight
            {
                return;
            }
        }

        let idle = match player {
            None => true,
            Some(p) => self.players[p].cmd.forwardmove == 0 && self.players[p].cmd.sidemove == 0,
        };

        if m.momx.0 > -STOPSPEED
            && m.momx.0 < STOPSPEED
            && m.momy.0 > -STOPSPEED
            && m.momy.0 < STOPSPEED
            && idle
        {
            // if in a walking frame, stop moving
            if let Some(p) = player {
                let body = self.players[p].mo.expect("a player has a body");
                let state = self.thinkers.mobj(body).state;
                if (state.wrapping_sub(S_PLAY_RUN1) as u32) < 4 {
                    self.set_mobj_state(body, S_PLAY);
                }
            }

            let m = self.thinkers.mobj_mut(mo);
            m.momx = Fixed::ZERO;
            m.momy = Fixed::ZERO;
        } else {
            let m = self.thinkers.mobj_mut(mo);
            m.momx = m.momx.mul(FRICTION);
            m.momy = m.momy.mul(FRICTION);
        }
    }

    /// `P_ZMovement`
    fn z_movement(&mut self, mo: ThinkerId) {
        let m = self.thinkers.mobj(mo);

        // check for smooth step up
        if let Some(p) = m.player {
            if m.z < m.floorz {
                let step = m.floorz - m.z;
                let player = &mut self.players[p];
                player.viewheight -= step;
                player.deltaviewheight = (super::player::VIEWHEIGHT - player.viewheight) >> 3;
            }
        }

        // adjust height
        let target = {
            let m = self.thinkers.mobj_mut(mo);
            m.z += m.momz;
            m.target
        };

        let m = self.thinkers.mobj(mo);
        if m.flags & MF_FLOAT != 0 {
            if let Some(target) = target {
                // float down towards target if too close
                if m.flags & MF_SKULLFLY == 0 && m.flags & MF_INFLOAT == 0 {
                    let t = self.thinkers.mobj(target);
                    let dist = aprox_distance(m.x - t.x, m.y - t.y);
                    let delta = (t.z + (m.height >> 1)) - m.z;
                    let delta3 = Fixed(delta.0.wrapping_mul(3));

                    let m = self.thinkers.mobj_mut(mo);
                    if delta.0 < 0 && dist < -delta3 {
                        m.z -= FLOATSPEED;
                    } else if delta.0 > 0 && dist < delta3 {
                        m.z += FLOATSPEED;
                    }
                }
            }
        }

        // clip movement
        let m = self.thinkers.mobj_mut(mo);
        if m.z <= m.floorz {
            // hit the floor

            // Note (id):
            //  somebody left this after the setting momz to 0,
            //  kinda useless there.
            if m.flags & MF_SKULLFLY != 0 {
                // the skull slammed into something
                m.momz = -m.momz;
            }

            let mut oof = false;
            if m.momz.0 < 0 {
                if let Some(p) = m.player {
                    if m.momz < -Fixed(GRAVITY.0 * 8) {
                        // Squat down.
                        // Decrease viewheight for a moment
                        // after hitting the ground (hard),
                        // and utter appropriate sound.
                        self.players[p].deltaviewheight = m.momz >> 3;
                        oof = true;
                    }
                }
                m.momz = Fixed::ZERO;
            }
            m.z = m.floorz;
            if oof {
                self.mobj_sound(mo, SFX_OOF);
            }
            let m = self.thinkers.mobj_mut(mo);

            if m.flags & MF_MISSILE != 0 && m.flags & MF_NOCLIP == 0 {
                self.explode_missile(mo);
                return;
            }
        } else if m.flags & MF_NOGRAVITY == 0 {
            if m.momz.0 == 0 {
                m.momz = -Fixed(GRAVITY.0 * 2);
            } else {
                m.momz -= GRAVITY;
            }
        }

        let m = self.thinkers.mobj_mut(mo);
        if m.z + m.height > m.ceilingz {
            // hit the ceiling
            if m.momz.0 > 0 {
                m.momz = Fixed::ZERO;
            }
            m.z = m.ceilingz - m.height;

            if m.flags & MF_SKULLFLY != 0 {
                // the skull slammed into something
                m.momz = -m.momz;
            }

            if m.flags & MF_MISSILE != 0 && m.flags & MF_NOCLIP == 0 {
                self.explode_missile(mo);
            }
        }
    }

    /// `P_NightmareRespawn`
    fn nightmare_respawn(&mut self, mobj: ThinkerId) {
        let (spawnpoint, mx, my, subsector, kind) = {
            let m = self.thinkers.mobj(mobj);
            (m.spawnpoint, m.x, m.y, m.subsector, m.kind)
        };
        let x = Fixed::from_int(spawnpoint.x as i32);
        let y = Fixed::from_int(spawnpoint.y as i32);

        // somthing is occupying it's position?
        if !self.check_position(mobj, x, y) {
            // no respwan
            return;
        }

        // spawn a teleport fog at old spot
        // because of removal of the body?
        let floor = self.level.sectors[self.level.subsectors[subsector].sector].floorheight;
        let fog = self.spawn_mobj(mx, my, floor, MT_TFOG);
        // initiate teleport sound
        self.mobj_sound(fog, SFX_TELEPT);

        // spawn a teleport fog at the new spot
        let ss = point_in_subsector(&self.level, x, y);
        let floor = self.level.sectors[self.level.subsectors[ss].sector].floorheight;
        let fog = self.spawn_mobj(x, y, floor, MT_TFOG);

        self.mobj_sound(fog, SFX_TELEPT);

        // spawn the new monster
        let z = if MOBJINFO[kind].flags & MF_SPAWNCEILING != 0 {
            ONCEILINGZ
        } else {
            ONFLOORZ
        };

        // inherit attributes from deceased one
        let mo = self.spawn_mobj(x, y, z, kind);
        let m = self.thinkers.mobj_mut(mo);
        m.spawnpoint = spawnpoint;
        m.angle = Angle(ANG45.0.wrapping_mul((spawnpoint.angle as i32 / 45) as u32));

        if spawnpoint.options & MTF_AMBUSH != 0 {
            m.flags |= MF_AMBUSH;
        }

        m.reactiontime = 18;

        // remove the old monster,
        self.remove_mobj(mobj);
    }

    /// `P_MobjThinker`
    pub(super) fn mobj_thinker(&mut self, mobj: ThinkerId) {
        // momentum movement
        let m = self.thinkers.mobj(mobj);
        if m.momx.0 != 0 || m.momy.0 != 0 || m.flags & MF_SKULLFLY != 0 {
            self.xy_movement(mobj);

            if self.thinkers.is_removed(mobj) {
                // mobj was removed
                return;
            }
        }

        let m = self.thinkers.mobj(mobj);
        if m.z != m.floorz || m.momz.0 != 0 {
            self.z_movement(mobj);

            if self.thinkers.is_removed(mobj) {
                // mobj was removed
                return;
            }
        }

        // cycle through states,
        // calling action functions at transitions
        let m = self.thinkers.mobj_mut(mobj);
        if m.tics != -1 {
            m.tics -= 1;

            // you can cycle through multiple states in a tic
            if m.tics == 0 {
                let next = STATES[m.state].nextstate;
                self.set_mobj_state(mobj, next);
            }
        } else {
            // check for nightmare respawn
            if m.flags & MF_COUNTKILL == 0 {
                return;
            }

            if !self.respawnmonsters {
                return;
            }

            m.movecount += 1;

            if m.movecount < 12 * 35 {
                return;
            }

            if self.leveltime & 31 != 0 {
                return;
            }

            if self.rng.p_random() > 4 {
                return;
            }

            self.nightmare_respawn(mobj);
        }
    }

    /// `P_RemoveMobj`
    pub fn remove_mobj(&mut self, mobj: ThinkerId) {
        let m = self.thinkers.mobj(mobj);
        if m.flags & MF_SPECIAL != 0
            && m.flags & MF_DROPPED == 0
            && m.kind != MT_INV
            && m.kind != MT_INS
        {
            self.itemrespawnque[self.iquehead] = m.spawnpoint;
            self.itemrespawntime[self.iquehead] = self.leveltime;
            self.iquehead = (self.iquehead + 1) & (ITEMQUESIZE - 1);

            // lose one off the end?
            if self.iquehead == self.iquetail {
                self.iquetail = (self.iquetail + 1) & (ITEMQUESIZE - 1);
            }
        }

        // unlink from sector and block lists
        self.unset_thing_position(mobj);

        // stop any playing sound
        self.stop_sound(Origin::Mobj(mobj));

        // free block
        self.thinkers.remove(mobj);
    }

    /// `P_RespawnSpecials`
    pub(super) fn respawn_specials(&mut self) {
        // only respawn items in deathmatch
        if self.settings.deathmatch != 2 {
            return;
        }

        // nothing left to respawn?
        if self.iquehead == self.iquetail {
            return;
        }

        // wait at least 30 seconds
        if self.leveltime - self.itemrespawntime[self.iquetail] < 30 * 35 {
            return;
        }

        let mthing = self.itemrespawnque[self.iquetail];

        let x = Fixed::from_int(mthing.x as i32);
        let y = Fixed::from_int(mthing.y as i32);

        // spawn a teleport fog at the new spot
        let ss = point_in_subsector(&self.level, x, y);
        let floor = self.level.sectors[self.level.subsectors[ss].sector].floorheight;
        let fog = self.spawn_mobj(x, y, floor, MT_IFOG);
        self.mobj_sound(fog, SFX_ITMBK);

        // find which type to spawn
        let i = MOBJINFO
            .iter()
            .position(|info| mthing.kind as i32 == info.doomednum)
            .expect("an item that was in the map has a kind");

        // spawn it
        let z = if MOBJINFO[i].flags & MF_SPAWNCEILING != 0 {
            ONCEILINGZ
        } else {
            ONFLOORZ
        };

        let mo = self.spawn_mobj(x, y, z, i);
        let m = self.thinkers.mobj_mut(mo);
        m.spawnpoint = mthing;
        m.angle = Angle(ANG45.0.wrapping_mul((mthing.angle as i32 / 45) as u32));

        // pull it from the que
        self.iquetail = (self.iquetail + 1) & (ITEMQUESIZE - 1);
    }

    //
    // GAME SPAWN FUNCTIONS
    //

    /// `P_SpawnPuff`
    pub(super) fn spawn_puff(&mut self, x: Fixed, y: Fixed, z: Fixed) {
        let z = z + Fixed((self.rng.p_random() - self.rng.p_random()) << 10);

        let th = self.spawn_mobj(x, y, z, MT_PUFF);
        let random = self.rng.p_random() & 3;
        let t = self.thinkers.mobj_mut(th);
        t.momz = FRACUNIT;
        t.tics -= random;

        if t.tics < 1 {
            t.tics = 1;
        }

        // don't make punches spark on the wall
        if self.mv.attackrange == MELEERANGE {
            self.set_mobj_state(th, S_PUFF3);
        }
    }

    /// `P_SpawnBlood`
    pub(super) fn spawn_blood(&mut self, x: Fixed, y: Fixed, z: Fixed, damage: i32) {
        let z = z + Fixed((self.rng.p_random() - self.rng.p_random()) << 10);
        let th = self.spawn_mobj(x, y, z, MT_BLOOD);
        let random = self.rng.p_random() & 3;
        let t = self.thinkers.mobj_mut(th);
        t.momz = Fixed(FRACUNIT.0 * 2);
        t.tics -= random;

        if t.tics < 1 {
            t.tics = 1;
        }

        if (9..=12).contains(&damage) {
            self.set_mobj_state(th, S_BLOOD2);
        } else if damage < 9 {
            self.set_mobj_state(th, S_BLOOD3);
        }
    }

    /// `P_CheckMissileSpawn`: moves the missile forward a bit and
    /// possibly explodes it right there.
    fn check_missile_spawn(&mut self, th: ThinkerId) {
        let random = self.rng.p_random() & 3;
        let t = self.thinkers.mobj_mut(th);
        t.tics -= random;
        if t.tics < 1 {
            t.tics = 1;
        }

        // move a little forward so an angle can
        // be computed if it immediately explodes
        t.x += t.momx >> 1;
        t.y += t.momy >> 1;
        t.z += t.momz >> 1;
        let (x, y) = (t.x, t.y);

        if !self.try_move(th, x, y) {
            self.explode_missile(th);
        }
    }

    /// `P_SpawnMissile`
    pub(super) fn spawn_missile(
        &mut self,
        source: ThinkerId,
        dest: ThinkerId,
        kind: usize,
    ) -> ThinkerId {
        let (sx, sy, sz) = {
            let s = self.thinkers.mobj(source);
            (s.x, s.y, s.z)
        };
        let (dx, dy, dz, shadow) = {
            let d = self.thinkers.mobj(dest);
            (d.x, d.y, d.z, d.flags & MF_SHADOW != 0)
        };

        let th = self.spawn_mobj(sx, sy, sz + Fixed::from_int(4 * 8), kind);

        let seesound = MOBJINFO[kind].seesound;
        if seesound != 0 {
            self.mobj_sound(th, seesound);
        }

        let mut an = point_to_angle2(sx, sy, dx, dy);

        // fuzzy player
        if shadow {
            an += Angle(((self.rng.p_random() - self.rng.p_random()) << 20) as u32);
        }

        let speed_of_kind = self.speed_of(kind);
        let t = self.thinkers.mobj_mut(th);
        // where it came from
        t.target = Some(source);
        t.angle = an;
        let speed = speed_of_kind;
        t.momx = Fixed(speed).mul(fine_cosine(an.fine()));
        t.momy = Fixed(speed).mul(fine_sine(an.fine()));

        let mut dist = aprox_distance(dx - sx, dy - sy).0 / speed;

        if dist < 1 {
            dist = 1;
        }

        t.momz = Fixed((dz - sz).0 / dist);
        self.check_missile_spawn(th);

        th
    }

    /// `P_SpawnPlayerMissile`: tries to aim at a nearby monster
    pub(super) fn spawn_player_missile(&mut self, source: ThinkerId, kind: usize) {
        // see which target is to be aimed at
        let range = Fixed::from_int(16 * 64);
        let start = self.thinkers.mobj(source).angle;
        let mut an = start;
        let mut slope = self.aim_line_attack(source, an, range);

        if self.mv.linetarget.is_none() {
            an += Angle(1 << 26);
            slope = self.aim_line_attack(source, an, range);

            if self.mv.linetarget.is_none() {
                an -= Angle(2 << 26);
                slope = self.aim_line_attack(source, an, range);
            }

            if self.mv.linetarget.is_none() {
                an = start;
                slope = Fixed::ZERO;
            }
        }

        let (x, y, z) = {
            let s = self.thinkers.mobj(source);
            (s.x, s.y, s.z + Fixed::from_int(4 * 8))
        };

        let th = self.spawn_mobj(x, y, z, kind);

        let seesound = MOBJINFO[kind].seesound;
        if seesound != 0 {
            self.mobj_sound(th, seesound);
        }

        let t = self.thinkers.mobj_mut(th);
        t.target = Some(source);
        t.angle = an;
        let speed = Fixed(t.info().speed);
        t.momx = speed.mul(fine_cosine(an.fine()));
        t.momy = speed.mul(fine_sine(an.fine()));
        t.momz = speed.mul(slope);

        self.check_missile_spawn(th);
    }
}
