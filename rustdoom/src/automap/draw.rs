//! The drawing of the map, in lines.

use super::{fixed_mul, Automap, FRACUNIT, PLAYERRADIUS};
use crate::angle::ANGLETOFINESHIFT;
use crate::fixed::FRACBITS;
use crate::game::Game;
use crate::level::{MAPBLOCKUNITS, ML_DONTDRAW, ML_MAPPED, ML_SECRET};
use crate::play::player::{MAXPLAYERS, PW_ALLMAP, PW_INVISIBILITY};
use crate::play::World;
use crate::tables::{fine_cosine, fine_sine};
use crate::video::{draw_patch, Patch};
use crate::wad::{Wad, WadError};

// For use if I do walls with outsides/insides
const REDS: i32 = 256 - 5 * 16;
const GREENS: i32 = 7 * 16;
const GRAYS: i32 = 6 * 16;
const GRAYSRANGE: i32 = 16;
const BROWNS: i32 = 4 * 16;
const YELLOWS: i32 = 256 - 32 + 7;
const BLACK: i32 = 0;
const WHITE: i32 = 256 - 47;

// Automap colors
const BACKGROUND: i32 = BLACK;
const WALLCOLORS: i32 = REDS;
const WALLRANGE: i32 = 16;
const TSWALLCOLORS: i32 = GRAYS;
const FDWALLCOLORS: i32 = BROWNS;
const CDWALLCOLORS: i32 = YELLOWS;
const THINGCOLORS: i32 = GREENS;
const SECRETWALLCOLORS: i32 = WALLCOLORS;
const GRIDCOLORS: i32 = GRAYS + GRAYSRANGE / 2;
const XHAIRCOLORS: i32 = GRAYS;

/// A line on the map (`mline_t`): two points.
pub(super) type MLine = [[i32; 2]; 2];

/// A line on the screen (`fline_t`).
#[derive(Copy, Clone, Debug)]
pub(super) struct FLine {
    pub(super) a: (i32, i32),
    pub(super) b: (i32, i32),
}

//
// The vector graphics for the automap.
//  A line drawing of the player pointing right,
//   starting from the middle.
//
const R: i32 = (8 * PLAYERRADIUS) / 7;
const PLAYER_ARROW: [MLine; 7] = [
    [[-R + R / 8, 0], [R, 0]],                   // -----
    [[R, 0], [R - R / 2, R / 4]],                // ----->
    [[R, 0], [R - R / 2, -R / 4]],               //
    [[-R + R / 8, 0], [-R - R / 8, R / 4]],      // >---->
    [[-R + R / 8, 0], [-R - R / 8, -R / 4]],     //
    [[-R + 3 * R / 8, 0], [-R + R / 8, R / 4]],  // >>--->
    [[-R + 3 * R / 8, 0], [-R + R / 8, -R / 4]], //
];

const CHEAT_PLAYER_ARROW: [MLine; 16] = [
    [[-R + R / 8, 0], [R, 0]],                   // -----
    [[R, 0], [R - R / 2, R / 6]],                // ----->
    [[R, 0], [R - R / 2, -R / 6]],               //
    [[-R + R / 8, 0], [-R - R / 8, R / 6]],      // >----->
    [[-R + R / 8, 0], [-R - R / 8, -R / 6]],     //
    [[-R + 3 * R / 8, 0], [-R + R / 8, R / 6]],  // >>----->
    [[-R + 3 * R / 8, 0], [-R + R / 8, -R / 6]], //
    [[-R / 2, 0], [-R / 2, -R / 6]],             // >>-d--->
    [[-R / 2, -R / 6], [-R / 2 + R / 6, -R / 6]],
    [[-R / 2 + R / 6, -R / 6], [-R / 2 + R / 6, R / 4]],
    [[-R / 6, 0], [-R / 6, -R / 6]], // >>-dd-->
    [[-R / 6, -R / 6], [0, -R / 6]],
    [[0, -R / 6], [0, R / 4]],
    [[R / 6, R / 4], [R / 6, -R / 7]], // >>-ddt->
    [[R / 6, -R / 7], [R / 6 + R / 32, -R / 7 - R / 32]],
    [[R / 6 + R / 32, -R / 7 - R / 32], [R / 6 + R / 10, -R / 7]],
];

/// The shape of a thing, when things are shown.
pub(super) const THINTRIANGLE_GUY: [MLine; 3] = {
    let half = -(0.5 * FRACUNIT as f64) as i32;
    let side = (0.7 * FRACUNIT as f64) as i32;
    [
        [[half, -side], [FRACUNIT, 0]],
        [[FRACUNIT, 0], [half, side]],
        [[half, side], [half, -side]],
    ]
};

impl Automap {
    /// `AM_clipMline`: automap clipping of lines.
    ///
    /// Based on Cohen-Sutherland clipping algorithm but with a
    /// slightly faster reject and precalculated slopes. If the speed
    /// is needed, use a hash algorithm to handle the common cases.
    pub(super) fn clip_mline(&self, ml: &MLine) -> Option<FLine> {
        const LEFT: i32 = 1;
        const RIGHT: i32 = 2;
        const BOTTOM: i32 = 4;
        const TOP: i32 = 8;

        let [a, b] = *ml;
        let mut outcode1 = 0;
        let mut outcode2 = 0;

        // do trivial rejects and outcodes
        if a[1] > self.m_y2 {
            outcode1 = TOP;
        } else if a[1] < self.m_y {
            outcode1 = BOTTOM;
        }

        if b[1] > self.m_y2 {
            outcode2 = TOP;
        } else if b[1] < self.m_y {
            outcode2 = BOTTOM;
        }

        if outcode1 & outcode2 != 0 {
            return None; // trivially outside
        }

        if a[0] < self.m_x {
            outcode1 |= LEFT;
        } else if a[0] > self.m_x2 {
            outcode1 |= RIGHT;
        }

        if b[0] < self.m_x {
            outcode2 |= LEFT;
        } else if b[0] > self.m_x2 {
            outcode2 |= RIGHT;
        }

        if outcode1 & outcode2 != 0 {
            return None; // trivially outside
        }

        // transform to frame-buffer coordinates.
        let mut fl = FLine {
            a: (self.cxmtof(a[0]), self.cymtof(a[1])),
            b: (self.cxmtof(b[0]), self.cymtof(b[1])),
        };

        let (f_w, f_h) = (self.f_w, self.f_h);
        let do_outcode = |(mx, my): (i32, i32)| {
            let mut oc = 0;
            if my < 0 {
                oc |= TOP;
            } else if my >= f_h {
                oc |= BOTTOM;
            }
            if mx < 0 {
                oc |= LEFT;
            } else if mx >= f_w {
                oc |= RIGHT;
            }
            oc
        };

        outcode1 = do_outcode(fl.a);
        outcode2 = do_outcode(fl.b);

        if outcode1 & outcode2 != 0 {
            return None;
        }

        // How far along the one axis the line is cut, when it is cut
        // this far along the other. With the longest lines the original
        // overflows here; then it may never be done with cutting.
        let part =
            |length: i32, cut: i32, whole: i32| (length as i64 * cut as i64 / whole as i64) as i32;

        while outcode1 | outcode2 != 0 {
            // may be partially inside box
            // find an outside point
            let outside = if outcode1 != 0 { outcode1 } else { outcode2 };

            // clip to each side
            let mut tmp = (0, 0);
            if outside & TOP != 0 {
                let dy = fl.a.1 - fl.b.1;
                let dx = fl.b.0 - fl.a.0;
                tmp.0 = fl.a.0 + part(dx, fl.a.1, dy);
                tmp.1 = 0;
            } else if outside & BOTTOM != 0 {
                let dy = fl.a.1 - fl.b.1;
                let dx = fl.b.0 - fl.a.0;
                tmp.0 = fl.a.0 + part(dx, fl.a.1 - f_h, dy);
                tmp.1 = f_h - 1;
            } else if outside & RIGHT != 0 {
                let dy = fl.b.1 - fl.a.1;
                let dx = fl.b.0 - fl.a.0;
                tmp.1 = fl.a.1 + part(dy, f_w - 1 - fl.a.0, dx);
                tmp.0 = f_w - 1;
            } else if outside & LEFT != 0 {
                let dy = fl.b.1 - fl.a.1;
                let dx = fl.b.0 - fl.a.0;
                tmp.1 = fl.a.1 + part(dy, -fl.a.0, dx);
                tmp.0 = 0;
            }

            if outside == outcode1 {
                fl.a = tmp;
                outcode1 = do_outcode(fl.a);
            } else {
                fl.b = tmp;
                outcode2 = do_outcode(fl.b);
            }

            if outcode1 & outcode2 != 0 {
                return None; // trivially outside
            }
        }

        Some(fl)
    }

    /// `AM_drawFline`: classic Bresenham w/ whatever optimizations
    /// needed for speed
    pub(super) fn draw_fline(&self, fb: &mut [u8], fl: &FLine, color: i32) {
        // For debugging only
        if fl.a.0 < 0
            || fl.a.0 >= self.f_w
            || fl.a.1 < 0
            || fl.a.1 >= self.f_h
            || fl.b.0 < 0
            || fl.b.0 >= self.f_w
            || fl.b.1 < 0
            || fl.b.1 >= self.f_h
        {
            return;
        }

        let f_w = self.f_w;
        let mut putdot = |x: i32, y: i32| fb[(y * f_w + x) as usize] = color as u8;

        let dx = fl.b.0 - fl.a.0;
        let ax = 2 * dx.abs();
        let sx = if dx < 0 { -1 } else { 1 };

        let dy = fl.b.1 - fl.a.1;
        let ay = 2 * dy.abs();
        let sy = if dy < 0 { -1 } else { 1 };

        let mut x = fl.a.0;
        let mut y = fl.a.1;

        if ax > ay {
            let mut d = ay - ax / 2;
            loop {
                putdot(x, y);
                if x == fl.b.0 {
                    return;
                }
                if d >= 0 {
                    y += sy;
                    d -= ax;
                }
                x += sx;
                d += ay;
            }
        } else {
            let mut d = ax - ay / 2;
            loop {
                putdot(x, y);
                if y == fl.b.1 {
                    return;
                }
                if d >= 0 {
                    x += sx;
                    d -= ay;
                }
                y += sy;
                d += ax;
            }
        }
    }

    /// `AM_drawMline`: clip lines, draw visible parts of lines.
    fn draw_mline(&self, fb: &mut [u8], ml: &MLine, color: i32) {
        if let Some(fl) = self.clip_mline(ml) {
            self.draw_fline(fb, &fl, color); // draws it on frame buffer using fb coords
        }
    }

    /// The places of the grid's lines along one axis: every block's
    /// edge from `low` to `low + size`. At the far end of the numbers
    /// this stops, where the original goes round and never ends.
    pub(super) fn gridlines(low: i32, size: i32, origin: i32) -> impl Iterator<Item = i32> {
        let unit = MAPBLOCKUNITS << FRACBITS;

        // Figure out start of gridlines
        let mut start = low;
        let past = start.wrapping_sub(origin) % unit;
        if past != 0 {
            start = start.wrapping_add(unit - past);
        }
        let end = low.wrapping_add(size);

        std::iter::successors(Some(start), move |at| at.checked_add(unit))
            .take_while(move |&at| at < end)
    }

    /// `AM_drawGrid`: draws flat (floor/ceiling tile) aligned grid
    /// lines.
    fn draw_grid(&self, world: &World, fb: &mut [u8], color: i32) {
        let blockmap = &world.level.blockmap;

        // draw vertical gridlines
        let (low, high) = (self.m_y, self.m_y.wrapping_add(self.m_h));
        for x in Self::gridlines(self.m_x, self.m_w, blockmap.orgx.0) {
            self.draw_mline(fb, &[[x, low], [x, high]], color);
        }

        // draw horizontal gridlines
        let (low, high) = (self.m_x, self.m_x.wrapping_add(self.m_w));
        for y in Self::gridlines(self.m_y, self.m_h, blockmap.orgy.0) {
            self.draw_mline(fb, &[[low, y], [high, y]], color);
        }
    }

    /// `AM_drawWalls`: determines visible lines, draws them. This is
    /// LineDef based, not LineSeg based.
    fn draw_walls(&self, world: &World, fb: &mut [u8]) {
        let level = &world.level;
        let cheating = self.cheating != 0;
        let lightlev = self.lightlev;

        for line in &level.lines {
            let v1 = &level.vertexes[line.v1];
            let v2 = &level.vertexes[line.v2];
            let l = [[v1.x.0, v1.y.0], [v2.x.0, v2.y.0]];

            if cheating || line.flags & ML_MAPPED != 0 {
                if line.flags & ML_DONTDRAW != 0 && !cheating {
                    continue;
                }
                let Some(back) = line.backsector else {
                    self.draw_mline(fb, &l, WALLCOLORS + lightlev);
                    continue;
                };
                let back = &level.sectors[back];
                let front = &level.sectors[line.frontsector.expect("a line has a front")];

                if line.special == 39 {
                    // teleporters
                    self.draw_mline(fb, &l, WALLCOLORS + WALLRANGE / 2);
                } else if line.flags & ML_SECRET != 0 {
                    // secret door
                    if cheating {
                        self.draw_mline(fb, &l, SECRETWALLCOLORS + lightlev);
                    } else {
                        self.draw_mline(fb, &l, WALLCOLORS + lightlev);
                    }
                } else if back.floorheight != front.floorheight {
                    // floor level change
                    self.draw_mline(fb, &l, FDWALLCOLORS + lightlev);
                } else if back.ceilingheight != front.ceilingheight {
                    // ceiling level change
                    self.draw_mline(fb, &l, CDWALLCOLORS + lightlev);
                } else if cheating {
                    self.draw_mline(fb, &l, TSWALLCOLORS + lightlev);
                }
            } else if world.players[self.plr].powers[PW_ALLMAP] != 0
                && line.flags & ML_DONTDRAW == 0
            {
                self.draw_mline(fb, &l, GRAYS + 3);
            }
        }
    }

    /// `AM_drawLineCharacter`
    #[allow(clippy::too_many_arguments)]
    fn draw_line_character(
        &self,
        fb: &mut [u8],
        lineguy: &[MLine],
        scale: i32,
        angle: u32,
        color: i32,
        x: i32,
        y: i32,
    ) {
        let place = |point: [i32; 2]| {
            let [mut px, mut py] = point;

            if scale != 0 {
                px = fixed_mul(scale, px);
                py = fixed_mul(scale, py);
            }

            if angle != 0 {
                // AM_rotate: rotation in 2D. Used to rotate player
                // arrow line character.
                let fine = (angle >> ANGLETOFINESHIFT) as usize;
                let (cos, sin) = (fine_cosine(fine).0, fine_sine(fine).0);
                let tmpx = fixed_mul(px, cos) - fixed_mul(py, sin);
                py = fixed_mul(px, sin) + fixed_mul(py, cos);
                px = tmpx;
            }

            [px.wrapping_add(x), py.wrapping_add(y)]
        };

        for line in lineguy {
            self.draw_mline(fb, &[place(line[0]), place(line[1])], color);
        }
    }

    /// `AM_drawPlayers`
    fn draw_players(&self, game: &Game, world: &World, fb: &mut [u8]) {
        const THEIR_COLORS: [i32; 4] = [GREENS, GRAYS, BROWNS, REDS];

        if !game.netgame {
            let (x, y, angle) = self.player_at(world);
            if self.cheating != 0 {
                self.draw_line_character(fb, &CHEAT_PLAYER_ARROW, 0, angle, WHITE, x, y);
            } else {
                self.draw_line_character(fb, &PLAYER_ARROW, 0, angle, WHITE, x, y);
            }
            return;
        }

        for i in 0..MAXPLAYERS {
            if game.deathmatch != 0 && !game.singledemo && i != self.plr {
                continue;
            }

            if !game.playeringame[i] {
                continue;
            }

            let p = &world.players[i];
            let color = if p.powers[PW_INVISIBILITY] != 0 {
                246 // *close* to black
            } else {
                THEIR_COLORS[i]
            };

            let mo = world.thinkers.mobj(p.mo.expect("the player has a thing"));
            self.draw_line_character(fb, &PLAYER_ARROW, 0, mo.angle.0, color, mo.x.0, mo.y.0);
        }
    }

    /// `AM_drawThings`
    fn draw_things(&self, world: &World, fb: &mut [u8], colors: i32) {
        for &first in &world.thinglists {
            let mut next = first;
            while let Some(id) = next {
                let t = world.thinkers.mobj(id);
                self.draw_line_character(
                    fb,
                    &THINTRIANGLE_GUY,
                    16 << FRACBITS,
                    t.angle.0,
                    colors + self.lightlev,
                    t.x.0,
                    t.y.0,
                );
                next = t.snext;
            }
        }
    }

    /// `AM_drawMarks`
    fn draw_marks(&self, wad: &Wad, fb: &mut [u8]) -> Result<(), WadError> {
        for (i, mark) in self.markpoints.iter().enumerate() {
            if mark.0 != -1 {
                //      w = SHORT(marknums[i]->width);
                //      h = SHORT(marknums[i]->height);
                let w = 5; // because something's wrong with the wad, i guess
                let h = 6; // because something's wrong with the wad, i guess
                let fx = self.cxmtof(mark.0);
                let fy = self.cymtof(mark.1);
                if fx >= self.f_x && fx <= self.f_w - w && fy >= self.f_y && fy <= self.f_h - h {
                    let patch = Patch(wad.lump_by_name(&format!("AMMNUM{i}"))?);
                    draw_patch(fb, fx, fy, patch);
                }
            }
        }
        Ok(())
    }

    /// `AM_Drawer`: draws the map over the view, if the map is up.
    pub fn drawer(&self, wad: &Wad, game: &Game, screen: &mut [u8]) -> Result<(), WadError> {
        if !self.active {
            return Ok(());
        }
        let world = game.world.as_ref().expect("a level is being played");

        // AM_clearFB: clear automap frame buffer.
        screen[..(self.f_w * self.f_h) as usize].fill(BACKGROUND as u8);

        if self.grid {
            self.draw_grid(world, screen, GRIDCOLORS);
        }
        self.draw_walls(world, screen);
        self.draw_players(game, world, screen);
        if self.cheating == 2 {
            self.draw_things(world, screen, THINGCOLORS);
        }

        // AM_drawCrosshair
        screen[((self.f_w * (self.f_h + 1)) / 2) as usize] = XHAIRCOLORS as u8; // single point for now

        self.draw_marks(wad, screen)
    }
}
