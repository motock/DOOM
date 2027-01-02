//! Whether one thing can see another, after `p_sight.c`.

use super::map::DivLine;
use super::thinker::ThinkerId;
use super::World;
use crate::fixed::{Fixed, FRACBITS};
use crate::level::{ML_TWOSIDED, NF_SUBSECTOR};

/// `P_DivlineSide`: returns side 0 (front), 1 (back), or 2 (on).
fn divline_side(x: Fixed, y: Fixed, node: &DivLine) -> i32 {
    if node.dx.0 == 0 {
        if x == node.x {
            return 2;
        }

        if x <= node.x {
            return (node.dy.0 > 0) as i32;
        }

        return (node.dy.0 < 0) as i32;
    }

    if node.dy.0 == 0 {
        // The original compares x with the line's y here.
        if x == node.y {
            return 2;
        }

        if y <= node.y {
            return (node.dx.0 < 0) as i32;
        }

        return (node.dx.0 > 0) as i32;
    }

    let dx = x - node.x;
    let dy = y - node.y;

    let left = (node.dy.0 >> FRACBITS).wrapping_mul(dx.0 >> FRACBITS);
    let right = (dy.0 >> FRACBITS).wrapping_mul(node.dx.0 >> FRACBITS);

    if right < left {
        // front side
        return 0;
    }

    if left == right {
        return 2;
    }
    // back side
    1
}

/// `P_InterceptVector2`: returns the fractional intercept point along
/// the first divline. This is only called by the addthings and
/// addlines traversers.
fn intercept_vector2(v2: &DivLine, v1: &DivLine) -> Fixed {
    let den = (v1.dy >> 8).mul(v2.dx) - (v1.dx >> 8).mul(v2.dy);

    if den.0 == 0 {
        return Fixed::ZERO;
    }
    //	I_Error ("P_InterceptVector: parallel");

    let num = ((v1.x - v2.x) >> 8).mul(v1.dy) + ((v2.y - v1.y) >> 8).mul(v1.dx);
    num.div(den)
}

impl World {
    /// `P_CrossSubsector`: returns true if strace crosses the given
    /// subsector successfully.
    fn cross_subsector(&mut self, num: usize) -> bool {
        let strace = self.mv.strace;
        let first = self.level.subsectors[num].firstline as usize;
        let count = self.level.subsectors[num].numlines as usize;

        // check lines
        for seg in &self.level.segs[first..first + count] {
            let line = &self.level.lines[seg.linedef];

            // allready checked other side?
            if self.line_validcount[seg.linedef] == self.validcount {
                continue;
            }

            self.line_validcount[seg.linedef] = self.validcount;

            let v1 = self.level.vertexes[line.v1];
            let v2 = self.level.vertexes[line.v2];
            let s1 = divline_side(v1.x, v1.y, &strace);
            let s2 = divline_side(v2.x, v2.y, &strace);

            // line isn't crossed?
            if s1 == s2 {
                continue;
            }

            let divl = DivLine {
                x: v1.x,
                y: v1.y,
                dx: v2.x - v1.x,
                dy: v2.y - v1.y,
            };
            let s1 = divline_side(strace.x, strace.y, &divl);
            let s2 = divline_side(self.mv.t2x, self.mv.t2y, &divl);

            // line isn't crossed?
            if s1 == s2 {
                continue;
            }

            // stop because it is not two sided anyway
            // might do this after updating validcount?
            if line.flags & ML_TWOSIDED == 0 {
                return false;
            }

            // crosses a two sided line
            let front = &self.level.sectors[seg.frontsector];
            let back = &self.level.sectors[seg.backsector.expect("a two sided line has a back")];

            // no wall to block sight with?
            if front.floorheight == back.floorheight && front.ceilingheight == back.ceilingheight {
                continue;
            }

            // possible occluder
            // because of ceiling height differences
            let opentop = front.ceilingheight.min(back.ceilingheight);

            // because of floor height differences
            let openbottom = front.floorheight.max(back.floorheight);

            // quick test for totally closed doors
            if openbottom >= opentop {
                // stop
                return false;
            }

            let frac = intercept_vector2(&strace, &divl);

            if front.floorheight != back.floorheight {
                let slope = (openbottom - self.mv.sightzstart).div(frac);
                if slope > self.mv.bottomslope {
                    self.mv.bottomslope = slope;
                }
            }

            if front.ceilingheight != back.ceilingheight {
                let slope = (opentop - self.mv.sightzstart).div(frac);
                if slope < self.mv.topslope {
                    self.mv.topslope = slope;
                }
            }

            if self.mv.topslope <= self.mv.bottomslope {
                // stop
                return false;
            }
        }
        // passed the subsector ok
        true
    }

    /// `P_CrossBSPNode`: returns true if strace crosses the given node
    /// successfully.
    fn cross_bsp_node(&mut self, bspnum: u16) -> bool {
        if bspnum & NF_SUBSECTOR != 0 {
            if bspnum == 0xffff {
                return self.cross_subsector(0);
            }
            return self.cross_subsector((bspnum & !NF_SUBSECTOR) as usize);
        }

        let (children, partition) = {
            let bsp = &self.level.nodes[bspnum as usize];
            (
                bsp.children,
                DivLine {
                    x: bsp.x,
                    y: bsp.y,
                    dx: bsp.dx,
                    dy: bsp.dy,
                },
            )
        };

        // decide which side the start point is on
        let mut side = divline_side(self.mv.strace.x, self.mv.strace.y, &partition);
        if side == 2 {
            // an "on" should cross both sides
            side = 0;
        }

        // cross the starting side
        if !self.cross_bsp_node(children[side as usize]) {
            return false;
        }

        // the partition plane is crossed here
        if side == divline_side(self.mv.t2x, self.mv.t2y, &partition) {
            // the line doesn't touch the other side
            return true;
        }

        // cross the ending side
        self.cross_bsp_node(children[(side ^ 1) as usize])
    }

    /// `P_CheckSight`: returns true if a straight line between t1 and
    /// t2 is unobstructed. Uses REJECT.
    pub fn check_sight(&mut self, t1: ThinkerId, t2: ThinkerId) -> bool {
        let a = self.thinkers.mobj(t1);
        let b = self.thinkers.mobj(t2);

        // First check for trivial rejection.

        // Determine subsector entries in REJECT table.
        let s1 = self.level.subsectors[a.subsector].sector;
        let s2 = self.level.subsectors[b.subsector].sector;
        let pnum = s1 * self.level.sectors.len() + s2;
        let bytenum = pnum >> 3;
        let bitnum = 1 << (pnum & 7);

        // Check in REJECT table.
        if self.level.reject.get(bytenum).copied().unwrap_or(0) & bitnum != 0 {
            // can't possibly be connected
            return false;
        }

        // An unobstructed LOS is possible.
        // Now look from eyes of t1 to any part of t2.
        self.validcount += 1;

        self.mv.sightzstart = a.z + a.height - (a.height >> 2);
        self.mv.topslope = (b.z + b.height) - self.mv.sightzstart;
        self.mv.bottomslope = b.z - self.mv.sightzstart;

        self.mv.strace = DivLine {
            x: a.x,
            y: a.y,
            dx: b.x - a.x,
            dy: b.y - a.y,
        };
        self.mv.t2x = b.x;
        self.mv.t2y = b.y;

        // The head node is the last node output. Without nodes that is
        // -1, which stands for the only subsector.
        self.cross_bsp_node(self.level.nodes.len().wrapping_sub(1) as u16)
    }
}
