//! Movement and collision, after `p_map.c` and `p_maputl.c`.
//!
//! A thing moves by asking whether it fits at the new place
//! (`check_position`): the blockmap gives the lines and things near
//! there, and each is tested in turn. A player that is blocked slides
//! along the wall instead.

use super::mobj::Mobj;
use super::thinker::ThinkerId;
use super::World;
use crate::angle::{Angle, ANG180};
use crate::bbox::{BBox, BOXBOTTOM, BOXLEFT, BOXRIGHT, BOXTOP};
use crate::fixed::{Fixed, FRACBITS, FRACUNIT};
use crate::info::*;
use crate::level::{
    SlopeType, MAPBLOCKSHIFT, MAXRADIUS, ML_BLOCKING, ML_BLOCKMONSTERS, ML_TWOSIDED,
};
use crate::render::{point_in_subsector, point_to_angle2};
use crate::tables::{fine_cosine, fine_sine};

const MAPBLOCKSIZE: i32 = 128 << FRACBITS;
const MAPBTOFRAC: u32 = MAPBLOCKSHIFT - FRACBITS;

/// How far a player can reach to use a switch or a door.
pub const USERANGE: Fixed = Fixed::from_int(64);

pub const MELEERANGE: Fixed = Fixed::from_int(64);
pub const MISSILERANGE: Fixed = Fixed::from_int(32 * 64);

pub const PT_ADDLINES: i32 = 1;
pub const PT_ADDTHINGS: i32 = 2;
pub const PT_EARLYOUT: i32 = 4;

/// The highest step a thing can climb.
const MAXSTEP: Fixed = Fixed::from_int(24);

/// A line given by a point and a direction.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub struct DivLine {
    pub x: Fixed,
    pub y: Fixed,
    pub dx: Fixed,
    pub dy: Fixed,
}

/// What a traced path meets.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Hit {
    Line(usize),
    Thing(ThinkerId),
}

/// A place where a traced path meets a line or a thing.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Intercept {
    /// How far along the path, from 0 to 1.
    pub frac: Fixed,
    pub hit: Hit,
}

/// The state `p_map.c` and `p_maputl.c` keep between their functions.
#[derive(Clone, Debug, Default)]
pub struct MoveState {
    // The thing being moved and where to.
    pub tmthing: ThinkerId,
    pub tmflags: i32,
    pub tmx: Fixed,
    pub tmy: Fixed,
    pub tmbbox: BBox,

    /// If "floatok" true, move would be ok if within
    /// "tmfloorz - tmceilingz".
    pub floatok: bool,
    pub tmfloorz: Fixed,
    pub tmceilingz: Fixed,
    pub tmdropoffz: Fixed,

    /// Keep track of the line that lowers the ceiling, so missiles
    /// don't explode against sky hack walls.
    pub ceilingline: Option<usize>,

    /// Keep track of special lines as they are hit, but don't process
    /// them until the move is proven valid.
    pub spechit: Vec<usize>,

    // P_LineOpening
    pub opentop: Fixed,
    pub openbottom: Fixed,
    pub openrange: Fixed,
    pub lowfloor: Fixed,

    // P_SlideMove
    bestslidefrac: Fixed,
    bestslideline: usize,
    slidemo: ThinkerId,
    tmxmove: Fixed,
    tmymove: Fixed,

    // P_PathTraverse
    intercepts: Vec<Intercept>,
    pub trace: DivLine,
    earlyout: bool,

    usething: ThinkerId,

    // P_ChangeSector
    crushchange: bool,
    nofit: bool,

    // P_CheckSight
    pub(super) strace: DivLine,
    pub(super) t2x: Fixed,
    pub(super) t2y: Fixed,
    pub(super) sightzstart: Fixed,
    /// Slopes to the top and bottom of the target, shared by sight
    /// and aiming.
    pub(super) topslope: Fixed,
    pub(super) bottomslope: Fixed,

    // P_LineAttack
    /// Who got hit (or NULL).
    pub linetarget: Option<ThinkerId>,
    shootthing: ThinkerId,
    /// Height if not aiming up or down.
    shootz: Fixed,
    la_damage: i32,
    pub(super) attackrange: Fixed,
    aimslope: Fixed,

    // P_RadiusAttack
    bombsource: Option<ThinkerId>,
    bombspot: ThinkerId,
    bombdamage: i32,
}

/// `P_AproxDistance`: gives an estimation of distance (not exact).
pub fn aprox_distance(dx: Fixed, dy: Fixed) -> Fixed {
    let dx = dx.abs();
    let dy = dy.abs();
    if dx < dy {
        dx + dy - (dx >> 1)
    } else {
        dx + dy - (dy >> 1)
    }
}

/// `P_PointOnDivlineSide`: returns 0 or 1.
pub fn point_on_divline_side(x: Fixed, y: Fixed, line: &DivLine) -> i32 {
    if line.dx.0 == 0 {
        if x <= line.x {
            return (line.dy.0 > 0) as i32;
        }
        return (line.dy.0 < 0) as i32;
    }
    if line.dy.0 == 0 {
        if y <= line.y {
            return (line.dx.0 < 0) as i32;
        }
        return (line.dx.0 > 0) as i32;
    }

    let dx = x - line.x;
    let dy = y - line.y;

    // try to quickly decide by looking at sign bits
    if (line.dy.0 ^ line.dx.0 ^ dx.0 ^ dy.0) < 0 {
        if (line.dy.0 ^ dx.0) < 0 {
            // (left is negative)
            return 1;
        }
        return 0;
    }

    let left = (line.dy >> 8).mul(dx >> 8);
    let right = (dy >> 8).mul(line.dx >> 8);

    if right < left {
        // front side
        return 0;
    }
    // back side
    1
}

/// `P_InterceptVector`: returns the fractional intercept point along
/// the first divline. This is only called by the addthings and
/// addlines traversers.
pub fn intercept_vector(v2: &DivLine, v1: &DivLine) -> Fixed {
    let den = (v1.dy >> 8).mul(v2.dx) - (v1.dx >> 8).mul(v2.dy);

    if den.0 == 0 {
        // parallel
        return Fixed::ZERO;
    }

    let num = ((v1.x - v2.x) >> 8).mul(v1.dy) + ((v2.y - v1.y) >> 8).mul(v1.dx);

    num.div(den)
}

impl World {
    fn mo(&self, id: ThinkerId) -> &Mobj {
        self.thinkers.mobj(id)
    }

    fn mo_mut(&mut self, id: ThinkerId) -> &mut Mobj {
        self.thinkers.mobj_mut(id)
    }

    /// `P_PointOnLineSide`: returns 0 or 1.
    pub fn point_on_line_side(&self, x: Fixed, y: Fixed, line: usize) -> i32 {
        let line = &self.level.lines[line];
        let v1 = self.level.vertexes[line.v1];

        if line.dx.0 == 0 {
            if x <= v1.x {
                return (line.dy.0 > 0) as i32;
            }
            return (line.dy.0 < 0) as i32;
        }
        if line.dy.0 == 0 {
            if y <= v1.y {
                return (line.dx.0 < 0) as i32;
            }
            return (line.dx.0 > 0) as i32;
        }

        let dx = x - v1.x;
        let dy = y - v1.y;

        let left = (line.dy >> FRACBITS).mul(dx);
        let right = dy.mul(line.dx >> FRACBITS);

        if right < left {
            // front side
            return 0;
        }
        // back side
        1
    }

    /// `P_BoxOnLineSide`: considers the line to be infinite. Returns
    /// side 0 or 1, -1 if box crosses the line.
    pub fn box_on_line_side(&self, tmbox: &BBox, ld: usize) -> i32 {
        let line = &self.level.lines[ld];
        let v1 = self.level.vertexes[line.v1];

        let (p1, p2) = match line.slopetype {
            SlopeType::Horizontal => {
                let mut p1 = (tmbox[BOXTOP] > v1.y) as i32;
                let mut p2 = (tmbox[BOXBOTTOM] > v1.y) as i32;
                if line.dx.0 < 0 {
                    p1 ^= 1;
                    p2 ^= 1;
                }
                (p1, p2)
            }
            SlopeType::Vertical => {
                let mut p1 = (tmbox[BOXRIGHT] < v1.x) as i32;
                let mut p2 = (tmbox[BOXLEFT] < v1.x) as i32;
                if line.dy.0 < 0 {
                    p1 ^= 1;
                    p2 ^= 1;
                }
                (p1, p2)
            }
            SlopeType::Positive => (
                self.point_on_line_side(tmbox[BOXLEFT], tmbox[BOXTOP], ld),
                self.point_on_line_side(tmbox[BOXRIGHT], tmbox[BOXBOTTOM], ld),
            ),
            SlopeType::Negative => (
                self.point_on_line_side(tmbox[BOXRIGHT], tmbox[BOXTOP], ld),
                self.point_on_line_side(tmbox[BOXLEFT], tmbox[BOXBOTTOM], ld),
            ),
        };

        if p1 == p2 {
            p1
        } else {
            -1
        }
    }

    /// `P_LineOpening`: sets opentop and openbottom to the window
    /// through a two sided line. For a one sided line only the range
    /// is set, to zero; the rest keeps its last values.
    pub fn line_opening(&mut self, linedef: usize) {
        let line = &self.level.lines[linedef];

        if line.sidenum[1] == -1 {
            // single sided line
            self.mv.openrange = Fixed::ZERO;
            return;
        }

        let front = &self.level.sectors[line.frontsector.expect("a line has a front")];
        let back = &self.level.sectors[line.backsector.expect("a two sided line has a back")];

        self.mv.opentop = front.ceilingheight.min(back.ceilingheight);

        if front.floorheight > back.floorheight {
            self.mv.openbottom = front.floorheight;
            self.mv.lowfloor = back.floorheight;
        } else {
            self.mv.openbottom = back.floorheight;
            self.mv.lowfloor = front.floorheight;
        }

        self.mv.openrange = self.mv.opentop - self.mv.openbottom;
    }

    /// `P_BlockLinesIterator`: the validcount flags are used to avoid
    /// checking lines that are marked in multiple mapblocks, so
    /// increment validcount before the first call to
    /// P_BlockLinesIterator, then make one or more calls to it.
    pub fn block_lines_iterator(
        &mut self,
        x: i32,
        y: i32,
        func: fn(&mut World, usize) -> bool,
    ) -> bool {
        let blockmap = &self.level.blockmap;
        if x < 0 || y < 0 || x >= blockmap.width || y >= blockmap.height {
            return true;
        }

        let offset = (y * blockmap.width + x) as usize;
        let mut at = blockmap.offsets()[offset] as u16 as usize;

        loop {
            let entry = self.level.blockmap.lump[at];
            if entry == -1 {
                break;
            }
            at += 1;

            let ld = entry as usize;
            if self.line_validcount[ld] == self.validcount {
                // line has already been checked
                continue;
            }
            self.line_validcount[ld] = self.validcount;

            if !func(self, ld) {
                return false;
            }
        }

        // everything was checked
        true
    }

    /// `P_BlockThingsIterator`
    pub fn block_things_iterator(
        &mut self,
        x: i32,
        y: i32,
        func: fn(&mut World, ThinkerId) -> bool,
    ) -> bool {
        let blockmap = &self.level.blockmap;
        if x < 0 || y < 0 || x >= blockmap.width || y >= blockmap.height {
            return true;
        }

        let mut at = self.blocklinks[(y * blockmap.width + x) as usize];
        while let Some(mobj) = at {
            if !func(self, mobj) {
                return false;
            }
            // Read after the call, as the original: the thing may have
            // been taken out of the map by it.
            at = self.mo(mobj).bnext;
        }

        true
    }

    //
    // MOVEMENT ITERATOR FUNCTIONS
    //

    /// `PIT_CheckLine`: adjusts tmfloorz and tmceilingz as lines are
    /// contacted.
    fn pit_check_line(&mut self, ld: usize) -> bool {
        let line = &self.level.lines[ld];
        let tmbbox = self.mv.tmbbox;

        if tmbbox[BOXRIGHT] <= line.bbox[BOXLEFT]
            || tmbbox[BOXLEFT] >= line.bbox[BOXRIGHT]
            || tmbbox[BOXTOP] <= line.bbox[BOXBOTTOM]
            || tmbbox[BOXBOTTOM] >= line.bbox[BOXTOP]
        {
            return true;
        }

        if self.box_on_line_side(&tmbbox, ld) != -1 {
            return true;
        }

        // A line has been hit

        // The moving thing's destination position will cross
        // the given line.
        // If this should not be allowed, return false.
        // If the line is special, keep track of it
        // to process later if the move is proven ok.
        // NOTE: specials are NOT sorted by order,
        // so two special lines that are only 8 pixels apart
        // could be crossed in either order.

        let line = &self.level.lines[ld];
        if line.backsector.is_none() {
            // one sided line
            return false;
        }

        let tmthing = self.mo(self.mv.tmthing);
        if tmthing.flags & MF_MISSILE == 0 {
            if line.flags & ML_BLOCKING != 0 {
                // explicitly blocking everything
                return false;
            }

            if tmthing.player.is_none() && line.flags & ML_BLOCKMONSTERS != 0 {
                // block monsters only
                return false;
            }
        }
        let special = line.special;

        // set openrange, opentop, openbottom
        self.line_opening(ld);

        // adjust floor / ceiling heights
        if self.mv.opentop < self.mv.tmceilingz {
            self.mv.tmceilingz = self.mv.opentop;
            self.mv.ceilingline = Some(ld);
        }

        if self.mv.openbottom > self.mv.tmfloorz {
            self.mv.tmfloorz = self.mv.openbottom;
        }

        if self.mv.lowfloor < self.mv.tmdropoffz {
            self.mv.tmdropoffz = self.mv.lowfloor;
        }

        // if contacted a special line, add it to the list
        if special != 0 {
            self.mv.spechit.push(ld);
        }

        true
    }

    /// `PIT_CheckThing`
    fn pit_check_thing(&mut self, thing: ThinkerId) -> bool {
        let tmthing = self.mv.tmthing;
        let (t_flags, t_x, t_y, t_z, t_radius, t_height, t_kind) = {
            let t = self.mo(thing);
            (t.flags, t.x, t.y, t.z, t.radius, t.height, t.kind)
        };

        if t_flags & (MF_SOLID | MF_SPECIAL | MF_SHOOTABLE) == 0 {
            return true;
        }

        let blockdist = t_radius + self.mo(tmthing).radius;

        if (t_x - self.mv.tmx).abs() >= blockdist || (t_y - self.mv.tmy).abs() >= blockdist {
            // didn't hit it
            return true;
        }

        // don't clip against self
        if thing == tmthing {
            return true;
        }

        // check for skulls slamming into things
        if self.mo(tmthing).flags & MF_SKULLFLY != 0 {
            let damage = ((self.rng.p_random() % 8) + 1) * self.mo(tmthing).info().damage;

            self.damage_mobj(thing, Some(tmthing), Some(tmthing), damage);

            let spawnstate = self.mo(tmthing).info().spawnstate;
            let tm = self.mo_mut(tmthing);
            tm.flags &= !MF_SKULLFLY;
            tm.momx = Fixed::ZERO;
            tm.momy = Fixed::ZERO;
            tm.momz = Fixed::ZERO;

            self.set_mobj_state(tmthing, spawnstate);

            // stop moving
            return false;
        }

        // missiles can hit other things
        if self.mo(tmthing).flags & MF_MISSILE != 0 {
            let tm = self.mo(tmthing);

            // see if it went over / under
            if tm.z > t_z + t_height {
                // overhead
                return true;
            }
            if tm.z + tm.height < t_z {
                // underneath
                return true;
            }

            let target = tm.target;
            if let Some(target) = target {
                let target_kind = self.mo(target).kind;
                if target_kind == t_kind
                    || (target_kind == MT_KNIGHT && t_kind == MT_BRUISER)
                    || (target_kind == MT_BRUISER && t_kind == MT_KNIGHT)
                {
                    // Don't hit same species as originator.
                    if thing == target {
                        return true;
                    }

                    if t_kind != MT_PLAYER {
                        // Explode, but do no damage.
                        // Let players missile other players.
                        return false;
                    }
                }
            }

            if t_flags & MF_SHOOTABLE == 0 {
                // didn't do any damage
                return t_flags & MF_SOLID == 0;
            }

            // damage / explode
            let damage = ((self.rng.p_random() % 8) + 1) * self.mo(tmthing).info().damage;
            self.damage_mobj(thing, Some(tmthing), target, damage);

            // don't traverse any more
            return false;
        }

        // check for special pickup
        if t_flags & MF_SPECIAL != 0 {
            let solid = t_flags & MF_SOLID != 0;
            if self.mv.tmflags & MF_PICKUP != 0 {
                // can remove thing
                self.touch_special_thing(thing, tmthing);
            }
            return !solid;
        }

        t_flags & MF_SOLID == 0
    }

    //
    // MOVEMENT CLIPPING
    //

    /// `P_CheckPosition`: this is purely informative, nothing is
    /// modified (except things picked up).
    ///
    /// in:
    ///  a mobj_t (can be valid or invalid)
    ///  a position to be checked
    ///   (doesn't need to be related to the mobj_t->x,y)
    ///
    /// during:
    ///  special things are touched if MF_PICKUP
    ///  early out on solid lines?
    ///
    /// out:
    ///  newsubsec
    ///  floorz
    ///  ceilingz
    ///  tmdropoffz
    ///   the lowest point contacted
    ///   (monsters won't move to a dropoff)
    ///  speciallines[]
    ///  numspeciallines
    pub fn check_position(&mut self, thing: ThinkerId, x: Fixed, y: Fixed) -> bool {
        let (flags, radius) = {
            let t = self.mo(thing);
            (t.flags, t.radius)
        };

        self.mv.tmthing = thing;
        self.mv.tmflags = flags;

        self.mv.tmx = x;
        self.mv.tmy = y;

        self.mv.tmbbox[BOXTOP] = y + radius;
        self.mv.tmbbox[BOXBOTTOM] = y - radius;
        self.mv.tmbbox[BOXRIGHT] = x + radius;
        self.mv.tmbbox[BOXLEFT] = x - radius;

        let newsubsec = point_in_subsector(&self.level, x, y);
        self.mv.ceilingline = None;

        // The base floor / ceiling is from the subsector
        // that contains the point.
        // Any contacted lines the step closer together
        // will adjust them.
        let sector = &self.level.sectors[self.level.subsectors[newsubsec].sector];
        self.mv.tmfloorz = sector.floorheight;
        self.mv.tmdropoffz = sector.floorheight;
        self.mv.tmceilingz = sector.ceilingheight;

        self.validcount += 1;
        self.mv.spechit.clear();

        if flags & MF_NOCLIP != 0 {
            return true;
        }

        // Check things first, possibly picking things up.
        // The bounding box is extended by MAXRADIUS
        // because mobj_ts are grouped into mapblocks
        // based on their origin point, and can overlap
        // into adjacent blocks by up to MAXRADIUS units.
        let (orgx, orgy) = (self.level.blockmap.orgx, self.level.blockmap.orgy);
        let tmbbox = self.mv.tmbbox;

        let xl = (tmbbox[BOXLEFT] - orgx - MAXRADIUS).0 >> MAPBLOCKSHIFT;
        let xh = (tmbbox[BOXRIGHT] - orgx + MAXRADIUS).0 >> MAPBLOCKSHIFT;
        let yl = (tmbbox[BOXBOTTOM] - orgy - MAXRADIUS).0 >> MAPBLOCKSHIFT;
        let yh = (tmbbox[BOXTOP] - orgy + MAXRADIUS).0 >> MAPBLOCKSHIFT;

        for bx in xl..=xh {
            for by in yl..=yh {
                if !self.block_things_iterator(bx, by, World::pit_check_thing) {
                    return false;
                }
            }
        }

        // check lines
        let xl = (tmbbox[BOXLEFT] - orgx).0 >> MAPBLOCKSHIFT;
        let xh = (tmbbox[BOXRIGHT] - orgx).0 >> MAPBLOCKSHIFT;
        let yl = (tmbbox[BOXBOTTOM] - orgy).0 >> MAPBLOCKSHIFT;
        let yh = (tmbbox[BOXTOP] - orgy).0 >> MAPBLOCKSHIFT;

        for bx in xl..=xh {
            for by in yl..=yh {
                if !self.block_lines_iterator(bx, by, World::pit_check_line) {
                    return false;
                }
            }
        }

        true
    }

    /// `P_TryMove`: attempt to move to a new position, crossing
    /// special lines unless MF_TELEPORT is set.
    pub fn try_move(&mut self, thing: ThinkerId, x: Fixed, y: Fixed) -> bool {
        self.mv.floatok = false;
        if !self.check_position(thing, x, y) {
            // solid wall or thing
            return false;
        }

        let (flags, z, height) = {
            let t = self.mo(thing);
            (t.flags, t.z, t.height)
        };

        if flags & MF_NOCLIP == 0 {
            if self.mv.tmceilingz - self.mv.tmfloorz < height {
                // doesn't fit
                return false;
            }

            self.mv.floatok = true;

            if flags & MF_TELEPORT == 0 && self.mv.tmceilingz - z < height {
                // mobj must lower itself to fit
                return false;
            }

            if flags & MF_TELEPORT == 0 && self.mv.tmfloorz - z > MAXSTEP {
                // too big a step up
                return false;
            }

            if flags & (MF_DROPOFF | MF_FLOAT) == 0
                && self.mv.tmfloorz - self.mv.tmdropoffz > MAXSTEP
            {
                // don't stand over a dropoff
                return false;
            }
        }

        // the move is ok,
        // so link the thing into its new position
        self.unset_thing_position(thing);

        let (tmfloorz, tmceilingz) = (self.mv.tmfloorz, self.mv.tmceilingz);
        let t = self.mo_mut(thing);
        let oldx = t.x;
        let oldy = t.y;
        t.floorz = tmfloorz;
        t.ceilingz = tmceilingz;
        t.x = x;
        t.y = y;

        self.set_thing_position(thing);

        // if any special lines were hit, do the effect
        if flags & (MF_TELEPORT | MF_NOCLIP) == 0 {
            while let Some(ld) = self.mv.spechit.pop() {
                // see if the line was crossed
                let (tx, ty) = (self.mo(thing).x, self.mo(thing).y);
                let side = self.point_on_line_side(tx, ty, ld);
                let oldside = self.point_on_line_side(oldx, oldy, ld);
                if side != oldside && self.level.lines[ld].special != 0 {
                    self.cross_special_line(ld, oldside, thing);
                }
            }
        }

        true
    }

    /// `P_ThingHeightClip`: takes a valid thing and adjusts the
    /// thing->floorz, thing->ceilingz, and possibly thing->z. This is
    /// called for all nearby monsters whenever a sector changes
    /// height. If the thing doesn't fit, the z will be set to the
    /// lowest value and false will be returned.
    pub fn thing_height_clip(&mut self, thing: ThinkerId) -> bool {
        let (x, y, onfloor) = {
            let t = self.mo(thing);
            (t.x, t.y, t.z == t.floorz)
        };

        self.check_position(thing, x, y);
        // what about stranding a monster partially off an edge?

        let (tmfloorz, tmceilingz) = (self.mv.tmfloorz, self.mv.tmceilingz);
        let t = self.mo_mut(thing);
        t.floorz = tmfloorz;
        t.ceilingz = tmceilingz;

        if onfloor {
            // walking monsters rise and fall with the floor
            t.z = t.floorz;
        } else {
            // don't adjust a floating monster unless forced to
            if t.z + t.height > t.ceilingz {
                t.z = t.ceilingz - t.height;
            }
        }

        t.ceilingz - t.floorz >= t.height
    }

    /// `PIT_StompThing`
    fn pit_stomp_thing(&mut self, thing: ThinkerId) -> bool {
        let tmthing = self.mv.tmthing;
        let t = self.mo(thing);

        if t.flags & MF_SHOOTABLE == 0 {
            return true;
        }

        let blockdist = t.radius + self.mo(tmthing).radius;

        if (t.x - self.mv.tmx).abs() >= blockdist || (t.y - self.mv.tmy).abs() >= blockdist {
            // didn't hit it
            return true;
        }

        // don't clip against self
        if thing == tmthing {
            return true;
        }

        // monsters don't stomp things except on boss level
        if self.mo(tmthing).player.is_none() && self.settings.map != 30 {
            return false;
        }

        self.damage_mobj(thing, Some(tmthing), Some(tmthing), 10000);

        true
    }

    /// `P_TeleportMove`
    pub fn teleport_move(&mut self, thing: ThinkerId, x: Fixed, y: Fixed) -> bool {
        // kill anything occupying the position
        let (flags, radius) = {
            let t = self.mo(thing);
            (t.flags, t.radius)
        };

        self.mv.tmthing = thing;
        self.mv.tmflags = flags;

        self.mv.tmx = x;
        self.mv.tmy = y;

        self.mv.tmbbox[BOXTOP] = y + radius;
        self.mv.tmbbox[BOXBOTTOM] = y - radius;
        self.mv.tmbbox[BOXRIGHT] = x + radius;
        self.mv.tmbbox[BOXLEFT] = x - radius;

        let newsubsec = point_in_subsector(&self.level, x, y);
        self.mv.ceilingline = None;

        // The base floor/ceiling is from the subsector
        // that contains the point.
        // Any contacted lines the step closer together
        // will adjust them.
        let sector = &self.level.sectors[self.level.subsectors[newsubsec].sector];
        self.mv.tmfloorz = sector.floorheight;
        self.mv.tmdropoffz = sector.floorheight;
        self.mv.tmceilingz = sector.ceilingheight;

        self.validcount += 1;
        self.mv.spechit.clear();

        // stomp on any things contacted
        let (orgx, orgy) = (self.level.blockmap.orgx, self.level.blockmap.orgy);
        let tmbbox = self.mv.tmbbox;
        let xl = (tmbbox[BOXLEFT] - orgx - MAXRADIUS).0 >> MAPBLOCKSHIFT;
        let xh = (tmbbox[BOXRIGHT] - orgx + MAXRADIUS).0 >> MAPBLOCKSHIFT;
        let yl = (tmbbox[BOXBOTTOM] - orgy - MAXRADIUS).0 >> MAPBLOCKSHIFT;
        let yh = (tmbbox[BOXTOP] - orgy + MAXRADIUS).0 >> MAPBLOCKSHIFT;

        for bx in xl..=xh {
            for by in yl..=yh {
                if !self.block_things_iterator(bx, by, World::pit_stomp_thing) {
                    return false;
                }
            }
        }

        // the move is ok,
        // so link the thing into its new position
        self.unset_thing_position(thing);

        let (tmfloorz, tmceilingz) = (self.mv.tmfloorz, self.mv.tmceilingz);
        let t = self.mo_mut(thing);
        t.floorz = tmfloorz;
        t.ceilingz = tmceilingz;
        t.x = x;
        t.y = y;

        self.set_thing_position(thing);

        true
    }

    //
    // SECTOR HEIGHT CHANGING
    // After modifying a sectors floor or ceiling height,
    // call this routine to adjust the positions
    // of all things that touch the sector.
    //
    // If anything doesn't fit anymore, true will be returned.
    // If crunch is true, they will take damage
    //  as they are being crushed.
    // If Crunch is false, you should set the sector height back
    //  the way it was and call P_ChangeSector again
    //  to undo the changes.
    //

    /// `PIT_ChangeSector`
    fn pit_change_sector(&mut self, thing: ThinkerId) -> bool {
        if self.thing_height_clip(thing) {
            // keep checking
            return true;
        }

        // crunch bodies to giblets
        if self.mo(thing).health <= 0 {
            self.set_mobj_state(thing, S_GIBS);

            let t = self.mo_mut(thing);
            t.flags &= !MF_SOLID;
            t.height = Fixed::ZERO;
            t.radius = Fixed::ZERO;

            // keep checking
            return true;
        }

        // crunch dropped items
        if self.mo(thing).flags & MF_DROPPED != 0 {
            self.remove_mobj(thing);

            // keep checking
            return true;
        }

        if self.mo(thing).flags & MF_SHOOTABLE == 0 {
            // assume it is bloody gibs or something
            return true;
        }

        self.mv.nofit = true;

        if self.mv.crushchange && self.leveltime & 3 == 0 {
            self.damage_mobj(thing, None, None, 10);

            // spray blood in a random direction
            let (x, y, z) = {
                let t = self.mo(thing);
                (t.x, t.y, t.z + Fixed(t.height.0 / 2))
            };
            let mo = self.spawn_mobj(x, y, z, MT_BLOOD);

            let momx = Fixed((self.rng.p_random() - self.rng.p_random()) << 12);
            let momy = Fixed((self.rng.p_random() - self.rng.p_random()) << 12);
            let m = self.mo_mut(mo);
            m.momx = momx;
            m.momy = momy;
        }

        // keep checking (crush other things)
        true
    }

    /// `P_ChangeSector`
    pub fn change_sector(&mut self, sector: usize, crunch: bool) -> bool {
        self.mv.nofit = false;
        self.mv.crushchange = crunch;

        // re-check heights for all things near the moving sector
        let blockbox = self.level.sectors[sector].blockbox;
        for x in blockbox[BOXLEFT]..=blockbox[BOXRIGHT] {
            for y in blockbox[BOXBOTTOM]..=blockbox[BOXTOP] {
                self.block_things_iterator(x, y, World::pit_change_sector);
            }
        }

        self.mv.nofit
    }

    //
    // SLIDE MOVE
    // Allows the player to slide along any angled walls.
    //

    /// `P_HitSlideLine`: adjusts the xmove / ymove so that the next
    /// move will slide along the wall.
    fn hit_slide_line(&mut self, ld: usize) {
        let (slopetype, dx, dy) = {
            let line = &self.level.lines[ld];
            (line.slopetype, line.dx, line.dy)
        };

        if slopetype == SlopeType::Horizontal {
            self.mv.tmymove = Fixed::ZERO;
            return;
        }

        if slopetype == SlopeType::Vertical {
            self.mv.tmxmove = Fixed::ZERO;
            return;
        }

        let (sx, sy) = (self.mo(self.mv.slidemo).x, self.mo(self.mv.slidemo).y);
        let side = self.point_on_line_side(sx, sy, ld);

        let mut lineangle = point_to_angle2(Fixed::ZERO, Fixed::ZERO, dx, dy);

        if side == 1 {
            lineangle += ANG180;
        }

        let moveangle = point_to_angle2(Fixed::ZERO, Fixed::ZERO, self.mv.tmxmove, self.mv.tmymove);
        let mut deltaangle: Angle = moveangle - lineangle;

        if deltaangle.0 > ANG180.0 {
            deltaangle += ANG180;
        }
        //	I_Error ("SlideLine: ang>ANG180");

        let lineangle = lineangle.fine();
        let deltaangle = deltaangle.fine();

        let movelen = aprox_distance(self.mv.tmxmove, self.mv.tmymove);
        let newlen = movelen.mul(fine_cosine(deltaangle));

        self.mv.tmxmove = newlen.mul(fine_cosine(lineangle));
        self.mv.tmymove = newlen.mul(fine_sine(lineangle));
    }

    /// `PTR_SlideTraverse`
    fn ptr_slide_traverse(&mut self, inter: Intercept) -> bool {
        let Hit::Line(li) = inter.hit else {
            panic!("PTR_SlideTraverse: not a line?");
        };

        let (sx, sy, sz, sheight) = {
            let s = self.mo(self.mv.slidemo);
            (s.x, s.y, s.z, s.height)
        };

        let blocking = if self.level.lines[li].flags & ML_TWOSIDED == 0 {
            if self.point_on_line_side(sx, sy, li) != 0 {
                // don't hit the back side
                return true;
            }
            true
        } else {
            // set openrange, opentop, openbottom
            self.line_opening(li);

            // doesn't fit, or mobj is too high, or too big a step up
            self.mv.openrange < sheight
                || self.mv.opentop - sz < sheight
                || self.mv.openbottom - sz > MAXSTEP
        };

        if !blocking {
            // this line doesn't block movement
            return true;
        }

        // the line does block movement,
        // see if it is closer than best so far
        if inter.frac < self.mv.bestslidefrac {
            self.mv.bestslidefrac = inter.frac;
            self.mv.bestslideline = li;
        }

        // stop
        false
    }

    /// `P_SlideMove`: the momx / momy move is bad, so try to slide
    /// along a wall. Find the first line hit, move flush to it, and
    /// slide along it.
    ///
    /// This is a kludgy mess.
    pub fn slide_move(&mut self, mo: ThinkerId) {
        self.mv.slidemo = mo;
        let mut hitcount = 0;

        loop {
            hitcount += 1;
            if hitcount == 3 {
                // don't loop forever
                self.stair_step(mo);
                return;
            }

            let (x, y, radius, momx, momy) = {
                let m = self.mo(mo);
                (m.x, m.y, m.radius, m.momx, m.momy)
            };

            // trace along the three leading corners
            let (leadx, trailx) = if momx.0 > 0 {
                (x + radius, x - radius)
            } else {
                (x - radius, x + radius)
            };
            let (leady, traily) = if momy.0 > 0 {
                (y + radius, y - radius)
            } else {
                (y - radius, y + radius)
            };

            self.mv.bestslidefrac = FRACUNIT + Fixed(1);

            self.path_traverse(
                leadx,
                leady,
                leadx + momx,
                leady + momy,
                PT_ADDLINES,
                World::ptr_slide_traverse,
            );
            self.path_traverse(
                trailx,
                leady,
                trailx + momx,
                leady + momy,
                PT_ADDLINES,
                World::ptr_slide_traverse,
            );
            self.path_traverse(
                leadx,
                traily,
                leadx + momx,
                traily + momy,
                PT_ADDLINES,
                World::ptr_slide_traverse,
            );

            // move up to the wall
            if self.mv.bestslidefrac == FRACUNIT + Fixed(1) {
                // the move most have hit the middle, so stairstep
                self.stair_step(mo);
                return;
            }

            // fudge a bit to make sure it doesn't hit
            self.mv.bestslidefrac -= Fixed(0x800);
            if self.mv.bestslidefrac.0 > 0 {
                let newx = momx.mul(self.mv.bestslidefrac);
                let newy = momy.mul(self.mv.bestslidefrac);

                if !self.try_move(mo, x + newx, y + newy) {
                    self.stair_step(mo);
                    return;
                }
            }

            // Now continue along the wall.
            // First calculate remainder.
            self.mv.bestslidefrac = FRACUNIT - (self.mv.bestslidefrac + Fixed(0x800));

            if self.mv.bestslidefrac > FRACUNIT {
                self.mv.bestslidefrac = FRACUNIT;
            }

            if self.mv.bestslidefrac.0 <= 0 {
                return;
            }

            // Read again: a teleporter crossed on the way to the wall
            // has taken the momentum away.
            let (momx, momy) = (self.mo(mo).momx, self.mo(mo).momy);
            self.mv.tmxmove = momx.mul(self.mv.bestslidefrac);
            self.mv.tmymove = momy.mul(self.mv.bestslidefrac);

            // clip the moves
            self.hit_slide_line(self.mv.bestslideline);

            let (tmxmove, tmymove) = (self.mv.tmxmove, self.mv.tmymove);
            let m = self.mo_mut(mo);
            m.momx = tmxmove;
            m.momy = tmymove;
            let (x, y) = (m.x, m.y);

            if self.try_move(mo, x + tmxmove, y + tmymove) {
                return;
            }
        }
    }

    /// The end of `P_SlideMove`: move along one axis only.
    fn stair_step(&mut self, mo: ThinkerId) {
        let (x, y, momx, momy) = {
            let m = self.mo(mo);
            (m.x, m.y, m.momx, m.momy)
        };
        if !self.try_move(mo, x, y + momy) {
            self.try_move(mo, x + momx, y);
        }
    }

    //
    // INTERCEPT ROUTINES
    //

    /// `PIT_AddLineIntercepts`: looks for intersections of the trace
    /// with a line. A line is crossed if its endpoints are on opposite
    /// sides of the trace. Returns true if earlyout and a solid line
    /// hit.
    fn pit_add_line_intercepts(&mut self, ld: usize) -> bool {
        let trace = self.mv.trace;
        let line = &self.level.lines[ld];
        let v1 = self.level.vertexes[line.v1];
        let v2 = self.level.vertexes[line.v2];
        let dl = DivLine {
            x: v1.x,
            y: v1.y,
            dx: line.dx,
            dy: line.dy,
        };
        let onesided = line.backsector.is_none();

        let sixteen = Fixed::from_int(16);
        let (s1, s2);

        // avoid precision problems with two routines
        if trace.dx > sixteen || trace.dy > sixteen || trace.dx < -sixteen || trace.dy < -sixteen {
            s1 = point_on_divline_side(v1.x, v1.y, &trace);
            s2 = point_on_divline_side(v2.x, v2.y, &trace);
        } else {
            s1 = self.point_on_line_side(trace.x, trace.y, ld);
            s2 = self.point_on_line_side(trace.x + trace.dx, trace.y + trace.dy, ld);
        }

        if s1 == s2 {
            // line isn't crossed
            return true;
        }

        // hit the line
        let frac = intercept_vector(&trace, &dl);

        if frac.0 < 0 {
            // behind source
            return true;
        }

        // try to early out the check
        if self.mv.earlyout && frac < FRACUNIT && onesided {
            // stop checking
            return false;
        }

        self.mv.intercepts.push(Intercept {
            frac,
            hit: Hit::Line(ld),
        });

        // continue
        true
    }

    /// `PIT_AddThingIntercepts`
    fn pit_add_thing_intercepts(&mut self, thing: ThinkerId) -> bool {
        let trace = self.mv.trace;
        let (x, y, radius) = {
            let t = self.mo(thing);
            (t.x, t.y, t.radius)
        };

        let tracepositive = (trace.dx.0 ^ trace.dy.0) > 0;

        // check a corner to corner crossection for hit
        let (x1, y1, x2, y2) = if tracepositive {
            (x - radius, y + radius, x + radius, y - radius)
        } else {
            (x - radius, y - radius, x + radius, y + radius)
        };

        let s1 = point_on_divline_side(x1, y1, &trace);
        let s2 = point_on_divline_side(x2, y2, &trace);

        if s1 == s2 {
            // line isn't crossed
            return true;
        }

        let dl = DivLine {
            x: x1,
            y: y1,
            dx: x2 - x1,
            dy: y2 - y1,
        };

        let frac = intercept_vector(&trace, &dl);

        if frac.0 < 0 {
            // behind source
            return true;
        }

        self.mv.intercepts.push(Intercept {
            frac,
            hit: Hit::Thing(thing),
        });

        // keep going
        true
    }

    /// `P_TraverseIntercepts`: returns true if the traverser function
    /// returns true for all lines.
    fn traverse_intercepts(
        &mut self,
        func: fn(&mut World, Intercept) -> bool,
        maxfrac: Fixed,
    ) -> bool {
        for _ in 0..self.mv.intercepts.len() {
            let mut dist = Fixed::MAX;
            let mut nearest = None;
            for (i, scan) in self.mv.intercepts.iter().enumerate() {
                if scan.frac < dist {
                    dist = scan.frac;
                    nearest = Some(i);
                }
            }

            if dist > maxfrac {
                // checked everything in range
                return true;
            }

            // When every one left is at the far end, the original
            // calls the function with the last one it used.
            let Some(i) = nearest else { return true };

            if !func(self, self.mv.intercepts[i]) {
                // don't bother going farther
                return false;
            }

            self.mv.intercepts[i].frac = Fixed::MAX;
        }

        // everything was traversed
        true
    }

    /// `P_PathTraverse`: traces a line from x1,y1 to x2,y2, calling
    /// the traverser function for each. Returns true if the traverser
    /// function returns true for all lines.
    #[allow(clippy::too_many_arguments)]
    pub fn path_traverse(
        &mut self,
        mut x1: Fixed,
        mut y1: Fixed,
        mut x2: Fixed,
        mut y2: Fixed,
        flags: i32,
        trav: fn(&mut World, Intercept) -> bool,
    ) -> bool {
        self.mv.earlyout = flags & PT_EARLYOUT != 0;

        self.validcount += 1;
        self.mv.intercepts.clear();

        let (orgx, orgy) = (self.level.blockmap.orgx, self.level.blockmap.orgy);

        if (x1 - orgx).0 & (MAPBLOCKSIZE - 1) == 0 {
            // don't side exactly on a line
            x1 += FRACUNIT;
        }

        if (y1 - orgy).0 & (MAPBLOCKSIZE - 1) == 0 {
            // don't side exactly on a line
            y1 += FRACUNIT;
        }

        self.mv.trace = DivLine {
            x: x1,
            y: y1,
            dx: x2 - x1,
            dy: y2 - y1,
        };

        x1 -= orgx;
        y1 -= orgy;
        let xt1 = x1.0 >> MAPBLOCKSHIFT;
        let yt1 = y1.0 >> MAPBLOCKSHIFT;

        x2 -= orgx;
        y2 -= orgy;
        let xt2 = x2.0 >> MAPBLOCKSHIFT;
        let yt2 = y2.0 >> MAPBLOCKSHIFT;

        let frac_of = |v: Fixed| Fixed((v.0 >> MAPBTOFRAC) & (FRACUNIT.0 - 1));

        let (mapxstep, partial, ystep);
        if xt2 > xt1 {
            mapxstep = 1;
            partial = FRACUNIT - frac_of(x1);
            ystep = (y2 - y1).div((x2 - x1).abs());
        } else if xt2 < xt1 {
            mapxstep = -1;
            partial = frac_of(x1);
            ystep = (y2 - y1).div((x2 - x1).abs());
        } else {
            mapxstep = 0;
            partial = FRACUNIT;
            ystep = Fixed::from_int(256);
        }

        let mut yintercept = Fixed(y1.0 >> MAPBTOFRAC) + partial.mul(ystep);

        let (mapystep, partial, xstep);
        if yt2 > yt1 {
            mapystep = 1;
            partial = FRACUNIT - frac_of(y1);
            xstep = (x2 - x1).div((y2 - y1).abs());
        } else if yt2 < yt1 {
            mapystep = -1;
            partial = frac_of(y1);
            xstep = (x2 - x1).div((y2 - y1).abs());
        } else {
            mapystep = 0;
            partial = FRACUNIT;
            xstep = Fixed::from_int(256);
        }
        let mut xintercept = Fixed(x1.0 >> MAPBTOFRAC) + partial.mul(xstep);

        // Step through map blocks.
        // Count is present to prevent a round off error
        // from skipping the break.
        let mut mapx = xt1;
        let mut mapy = yt1;

        for _ in 0..64 {
            if flags & PT_ADDLINES != 0
                && !self.block_lines_iterator(mapx, mapy, World::pit_add_line_intercepts)
            {
                // early out
                return false;
            }

            if flags & PT_ADDTHINGS != 0
                && !self.block_things_iterator(mapx, mapy, World::pit_add_thing_intercepts)
            {
                // early out
                return false;
            }

            if mapx == xt2 && mapy == yt2 {
                break;
            }

            if (yintercept.0 >> FRACBITS) == mapy {
                yintercept += ystep;
                mapx += mapxstep;
            } else if (xintercept.0 >> FRACBITS) == mapx {
                xintercept += xstep;
                mapy += mapystep;
            }
        }

        // go through the sorted list
        self.traverse_intercepts(trav, FRACUNIT)
    }

    /// `PTR_AimTraverse`: sets linetaget and aimslope when a target is
    /// aimed at.
    fn ptr_aim_traverse(&mut self, inter: Intercept) -> bool {
        let th = match inter.hit {
            Hit::Line(li) => {
                if self.level.lines[li].flags & ML_TWOSIDED == 0 {
                    // stop
                    return false;
                }

                // Crosses a two sided line.
                // A two sided line will restrict
                // the possible target ranges.
                self.line_opening(li);

                if self.mv.openbottom >= self.mv.opentop {
                    // stop
                    return false;
                }

                let dist = self.mv.attackrange.mul(inter.frac);
                let line = &self.level.lines[li];
                let front = &self.level.sectors[line.frontsector.expect("a line has a front")];
                let back =
                    &self.level.sectors[line.backsector.expect("a two sided line has a back")];

                if front.floorheight != back.floorheight {
                    let slope = (self.mv.openbottom - self.mv.shootz).div(dist);
                    if slope > self.mv.bottomslope {
                        self.mv.bottomslope = slope;
                    }
                }

                if front.ceilingheight != back.ceilingheight {
                    let slope = (self.mv.opentop - self.mv.shootz).div(dist);
                    if slope < self.mv.topslope {
                        self.mv.topslope = slope;
                    }
                }

                // shot continues, unless the window has closed
                return self.mv.topslope > self.mv.bottomslope;
            }
            Hit::Thing(th) => th,
        };

        // shoot a thing
        if th == self.mv.shootthing {
            // can't shoot self
            return true;
        }

        let t = self.mo(th);
        if t.flags & MF_SHOOTABLE == 0 {
            // corpse or something
            return true;
        }

        // check angles to see if the thing can be aimed at
        let dist = self.mv.attackrange.mul(inter.frac);
        let mut thingtopslope = (t.z + t.height - self.mv.shootz).div(dist);

        if thingtopslope < self.mv.bottomslope {
            // shot over the thing
            return true;
        }

        let mut thingbottomslope = (t.z - self.mv.shootz).div(dist);

        if thingbottomslope > self.mv.topslope {
            // shot under the thing
            return true;
        }

        // this thing can be hit!
        if thingtopslope > self.mv.topslope {
            thingtopslope = self.mv.topslope;
        }

        if thingbottomslope < self.mv.bottomslope {
            thingbottomslope = self.mv.bottomslope;
        }

        self.mv.aimslope = Fixed((thingtopslope + thingbottomslope).0 / 2);
        self.mv.linetarget = Some(th);

        // don't go any farther
        false
    }

    /// `PTR_ShootTraverse`
    fn ptr_shoot_traverse(&mut self, inter: Intercept) -> bool {
        let trace = self.mv.trace;
        let attackrange = self.mv.attackrange;
        let aimslope = self.mv.aimslope;
        let shootz = self.mv.shootz;

        let th = match inter.hit {
            Hit::Line(li) => {
                if self.level.lines[li].special != 0 {
                    self.shoot_special_line(self.mv.shootthing, li);
                }

                let line = &self.level.lines[li];
                let front = line.frontsector.expect("a line has a front");
                let back = line.backsector;

                if line.flags & ML_TWOSIDED != 0 {
                    // crosses a two sided line
                    self.line_opening(li);

                    let dist = attackrange.mul(inter.frac);
                    let f = &self.level.sectors[front];
                    let b = &self.level.sectors[back.expect("a two sided line has a back")];

                    let hit_floor = f.floorheight != b.floorheight
                        && (self.mv.openbottom - shootz).div(dist) > aimslope;
                    let hit_ceiling = !hit_floor
                        && f.ceilingheight != b.ceilingheight
                        && (self.mv.opentop - shootz).div(dist) < aimslope;

                    if !hit_floor && !hit_ceiling {
                        // shot continues
                        return true;
                    }
                }

                // hit line
                // position a bit closer
                let frac = inter.frac - Fixed::from_int(4).div(attackrange);
                let x = trace.x + trace.dx.mul(frac);
                let y = trace.y + trace.dy.mul(frac);
                let z = shootz + aimslope.mul(frac.mul(attackrange));

                let f = &self.level.sectors[front];
                if f.ceilingpic as i32 == self.skyflatnum {
                    // don't shoot the sky!
                    if z > f.ceilingheight {
                        return false;
                    }

                    // it's a sky hack wall
                    if back
                        .is_some_and(|b| self.level.sectors[b].ceilingpic as i32 == self.skyflatnum)
                    {
                        return false;
                    }
                }

                // Spawn bullet puffs.
                self.spawn_puff(x, y, z);

                // don't go any farther
                return false;
            }
            Hit::Thing(th) => th,
        };

        // shoot a thing
        if th == self.mv.shootthing {
            // can't shoot self
            return true;
        }

        let t = self.mo(th);
        if t.flags & MF_SHOOTABLE == 0 {
            // corpse or something
            return true;
        }

        // check angles to see if the thing can be aimed at
        let dist = attackrange.mul(inter.frac);
        let thingtopslope = (t.z + t.height - shootz).div(dist);

        if thingtopslope < aimslope {
            // shot over the thing
            return true;
        }

        let thingbottomslope = (t.z - shootz).div(dist);

        if thingbottomslope > aimslope {
            // shot under the thing
            return true;
        }

        // hit thing
        // position a bit closer
        let frac = inter.frac - Fixed::from_int(10).div(attackrange);

        let x = trace.x + trace.dx.mul(frac);
        let y = trace.y + trace.dy.mul(frac);
        let z = shootz + aimslope.mul(frac.mul(attackrange));

        // Spawn bullet puffs or blod spots,
        // depending on target type.
        let damage = self.mv.la_damage;
        if t.flags & MF_NOBLOOD != 0 {
            self.spawn_puff(x, y, z);
        } else {
            self.spawn_blood(x, y, z, damage);
        }

        if damage != 0 {
            let shootthing = self.mv.shootthing;
            self.damage_mobj(th, Some(shootthing), Some(shootthing), damage);
        }

        // don't go any farther
        false
    }

    /// `P_AimLineAttack`: returns the slope to aim at, and sets
    /// `linetarget` to what would be hit.
    pub fn aim_line_attack(&mut self, t1: ThinkerId, angle: Angle, distance: Fixed) -> Fixed {
        let angle = angle.fine();
        let (x, y, z, height) = {
            let t = self.mo(t1);
            (t.x, t.y, t.z, t.height)
        };
        self.mv.shootthing = t1;

        let reach = distance.0 >> FRACBITS;
        let x2 = x + Fixed(reach.wrapping_mul(fine_cosine(angle).0));
        let y2 = y + Fixed(reach.wrapping_mul(fine_sine(angle).0));
        self.mv.shootz = z + (height >> 1) + Fixed::from_int(8);

        // can't shoot outside view angles
        self.mv.topslope = Fixed(100 * FRACUNIT.0 / 160);
        self.mv.bottomslope = Fixed(-100 * FRACUNIT.0 / 160);

        self.mv.attackrange = distance;
        self.mv.linetarget = None;

        self.path_traverse(
            x,
            y,
            x2,
            y2,
            PT_ADDLINES | PT_ADDTHINGS,
            World::ptr_aim_traverse,
        );

        if self.mv.linetarget.is_some() {
            return self.mv.aimslope;
        }

        Fixed::ZERO
    }

    /// `P_LineAttack`: if damage == 0, it is just a test trace that
    /// will leave linetarget set.
    pub fn line_attack(
        &mut self,
        t1: ThinkerId,
        angle: Angle,
        distance: Fixed,
        slope: Fixed,
        damage: i32,
    ) {
        let angle = angle.fine();
        let (x, y, z, height) = {
            let t = self.mo(t1);
            (t.x, t.y, t.z, t.height)
        };
        self.mv.shootthing = t1;
        self.mv.la_damage = damage;

        let reach = distance.0 >> FRACBITS;
        let x2 = x + Fixed(reach.wrapping_mul(fine_cosine(angle).0));
        let y2 = y + Fixed(reach.wrapping_mul(fine_sine(angle).0));
        self.mv.shootz = z + (height >> 1) + Fixed::from_int(8);
        self.mv.attackrange = distance;
        self.mv.aimslope = slope;

        self.path_traverse(
            x,
            y,
            x2,
            y2,
            PT_ADDLINES | PT_ADDTHINGS,
            World::ptr_shoot_traverse,
        );
    }

    //
    // RADIUS ATTACK
    //

    /// `PIT_RadiusAttack`: "bombsource" is the creature that caused
    /// the explosion at "bombspot".
    fn pit_radius_attack(&mut self, thing: ThinkerId) -> bool {
        let t = self.mo(thing);
        if t.flags & MF_SHOOTABLE == 0 {
            return true;
        }

        // Boss spider and cyborg
        // take no damage from concussion.
        if t.kind == MT_CYBORG || t.kind == MT_SPIDER {
            return true;
        }

        let bombspot = self.mv.bombspot;
        let spot = self.mo(bombspot);
        let dx = (t.x - spot.x).abs();
        let dy = (t.y - spot.y).abs();

        let dist = if dx > dy { dx } else { dy };
        let mut dist = (dist - t.radius).0 >> FRACBITS;

        if dist < 0 {
            dist = 0;
        }

        if dist >= self.mv.bombdamage {
            // out of range
            return true;
        }

        if self.check_sight(thing, bombspot) {
            // must be in direct path
            let (source, damage) = (self.mv.bombsource, self.mv.bombdamage - dist);
            self.damage_mobj(thing, Some(bombspot), source, damage);
        }

        true
    }

    /// `P_RadiusAttack`: source is the creature that caused the
    /// explosion at spot.
    pub fn radius_attack(&mut self, spot: ThinkerId, source: Option<ThinkerId>, damage: i32) {
        let (sx, sy) = (self.mo(spot).x, self.mo(spot).y);
        let (orgx, orgy) = (self.level.blockmap.orgx, self.level.blockmap.orgy);
        let (xl, xh) = blast_blocks(sx, orgx, damage);
        let (yl, yh) = blast_blocks(sy, orgy, damage);
        self.mv.bombspot = spot;
        self.mv.bombsource = source;
        self.mv.bombdamage = damage;

        for y in yl..=yh {
            for x in xl..=xh {
                self.block_things_iterator(x, y, World::pit_radius_attack);
            }
        }
    }

    //
    // USE LINES
    //

    /// `PTR_UseTraverse`
    fn ptr_use_traverse(&mut self, inter: Intercept) -> bool {
        let Hit::Line(line) = inter.hit else {
            // The original takes it for a line whatever it is; only
            // lines are asked for.
            return true;
        };

        if self.level.lines[line].special == 0 {
            self.line_opening(line);
            if self.mv.openrange.0 <= 0 {
                self.mobj_sound(self.mv.usething, SFX_NOWAY);

                // can't use through a wall
                return false;
            }
            // not a special line, but keep checking
            return true;
        }

        let usething = self.mv.usething;
        let (x, y) = (self.mo(usething).x, self.mo(usething).y);
        let side = if self.point_on_line_side(x, y, line) == 1 {
            1
        } else {
            0
        };

        //	return false;		// don't use back side

        self.use_special_line(usething, line, side);

        // can't use for than one special line in a row
        false
    }

    /// `P_UseLines`: looks for special lines in front of the player to
    /// activate.
    pub fn use_lines(&mut self, player: usize) {
        let mo = self.players[player].mo.expect("a player has a body");
        self.mv.usething = mo;

        let (x1, y1, angle) = {
            let m = self.mo(mo);
            (m.x, m.y, m.angle.fine())
        };

        let reach = USERANGE.0 >> FRACBITS;
        let x2 = x1 + Fixed(reach.wrapping_mul(fine_cosine(angle).0));
        let y2 = y1 + Fixed(reach.wrapping_mul(fine_sine(angle).0));

        self.path_traverse(x1, y1, x2, y2, PT_ADDLINES, World::ptr_use_traverse);
    }
}

/// The first and last square of the blockmap that `P_RadiusAttack`
/// searches along one axis, for a blast at `spot` on a map whose
/// blockmap starts at `org`.
///
/// The original means to reach MAXRADIUS further, but writes
/// `(damage+MAXRADIUS)<<FRACBITS` with a MAXRADIUS that is a fixed
/// point number already: shifted once more it leaves the 32 bits, and
/// the reach is the damage alone.
fn blast_blocks(spot: Fixed, org: Fixed, damage: i32) -> (i32, i32) {
    let dist = Fixed::from_int(damage);
    (
        (spot - dist - org).0 >> MAPBLOCKSHIFT,
        (spot + dist - org).0 >> MAPBLOCKSHIFT,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blast_searches_no_further_than_its_damage() {
        // From 142 to 398. 32 units more would begin in square 0.
        assert_eq!(blast_blocks(fx(270), fx(0), 128), (1, 3));
        // From 122 to 378. 32 units more would end in square 3.
        assert_eq!(blast_blocks(fx(250), fx(0), 128), (0, 2));
        // The same as the first, on a map that starts elsewhere.
        assert_eq!(blast_blocks(fx(-730), fx(-1000), 128), (1, 3));
    }

    #[test]
    fn a_blast_ending_on_the_edge_of_a_block_takes_in_that_block() {
        assert_eq!(blast_blocks(fx(256), fx(0), 128), (1, 3));
        assert_eq!(blast_blocks(fx(256) - Fixed(1), fx(0), 128), (0, 2));
    }

    fn fx(n: i32) -> Fixed {
        Fixed::from_int(n)
    }

    #[test]
    fn aprox_distance_takes_half_the_shorter_side_off() {
        assert_eq!(aprox_distance(fx(3), fx(4)), Fixed(fx(7).0 - fx(3).0 / 2));
        assert_eq!(aprox_distance(fx(-4), fx(3)), Fixed(fx(7).0 - fx(3).0 / 2));
        assert_eq!(aprox_distance(fx(0), fx(-5)), fx(5));
    }

    #[test]
    fn divline_sides() {
        // A line going up from the origin: its right is the front.
        let up = DivLine {
            x: fx(0),
            y: fx(0),
            dx: fx(0),
            dy: fx(10),
        };
        assert_eq!(point_on_divline_side(fx(5), fx(3), &up), 0);
        assert_eq!(point_on_divline_side(fx(-5), fx(3), &up), 1);

        let slanted = DivLine {
            x: fx(0),
            y: fx(0),
            dx: fx(10),
            dy: fx(10),
        };
        assert_eq!(point_on_divline_side(fx(5), fx(1), &slanted), 0);
        assert_eq!(point_on_divline_side(fx(1), fx(5), &slanted), 1);
    }

    #[test]
    fn intercept_is_a_fraction_of_the_first_line() {
        let path = DivLine {
            x: fx(0),
            y: fx(0),
            dx: fx(100),
            dy: fx(0),
        };
        let wall = DivLine {
            x: fx(25),
            y: fx(-10),
            dx: fx(0),
            dy: fx(20),
        };
        assert_eq!(intercept_vector(&path, &wall), Fixed(FRACUNIT.0 / 4));

        let parallel = DivLine {
            x: fx(0),
            y: fx(5),
            dx: fx(7),
            dy: fx(0),
        };
        assert_eq!(intercept_vector(&path, &parallel), Fixed::ZERO);
    }
}
