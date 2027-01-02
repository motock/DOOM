//! The automap, after `am_map.c`: the level drawn from above as
//! lines, with the player as an arrow.
//!
//! The map is drawn over the view, above the status bar. Positions on
//! the map are in the level's fixed-point units (the `m_` names),
//! positions on the screen in pixels (the `f_` names).

use crate::angle::ANGLETOFINESHIFT;
use crate::fixed::{Fixed, FRACBITS};
use crate::game::{Event, Game, KEY_DOWNARROW, KEY_LEFTARROW, KEY_RIGHTARROW, KEY_UPARROW};
use crate::level::{MAPBLOCKUNITS, ML_DONTDRAW, ML_MAPPED, ML_SECRET};
use crate::play::player::{MAXPLAYERS, PW_ALLMAP, PW_INVISIBILITY};
use crate::play::World;
use crate::render::{SCREENHEIGHT, SCREENWIDTH};
use crate::status_bar::CheatSeq;
use crate::tables::{fine_cosine, fine_sine};
use crate::video::{draw_patch, Patch};
use crate::wad::{Wad, WadError};

/// The words, which the build takes from the C game's `d_englsh.h`.
mod text {
    include!(concat!(env!("OUT_DIR"), "/am_text.rs"));
}
use text::*;

const FRACUNIT: i32 = 1 << FRACBITS;
const MAXINT: i32 = i32::MAX;
const PLAYERRADIUS: i32 = 16 * FRACUNIT;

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

// drawing stuff
const AM_ZOOMINKEY: usize = b'=' as usize;
const AM_ZOOMOUTKEY: usize = b'-' as usize;
/// The key that brings the map up and takes it away.
pub const KEY_TAB: usize = 9;
const AM_GOBIGKEY: usize = b'0' as usize;
const AM_FOLLOWKEY: usize = b'f' as usize;
const AM_GRIDKEY: usize = b'g' as usize;
const AM_MARKKEY: usize = b'm' as usize;
const AM_CLEARMARKKEY: usize = b'c' as usize;

const AM_NUMMARKPOINTS: usize = 10;

/// how much the automap moves window per tic in frame-buffer
/// coordinates: moves 140 pixels in 1 second
const F_PANINC: i32 = 4;
/// how much zoom-in per tic: goes to 2x in 1 second
const M_ZOOMIN: i32 = (1.02 * FRACUNIT as f64) as i32;
/// how much zoom-out per tic: pulls out to 0.5x in 1 second
const M_ZOOMOUT: i32 = (FRACUNIT as f64 / 1.02) as i32;

/// scale on entry
const INITSCALEMTOF: i32 = (0.2 * FRACUNIT as f64) as i32;

fn fixed_mul(a: i32, b: i32) -> i32 {
    Fixed(a).mul(Fixed(b)).0
}

fn fixed_div(a: i32, b: i32) -> i32 {
    Fixed(a).div(Fixed(b)).0
}

/// A line on the map (`mline_t`): two points.
type MLine = [[i32; 2]; 2];

/// A line on the screen (`fline_t`).
#[derive(Copy, Clone, Debug)]
struct FLine {
    a: (i32, i32),
    b: (i32, i32),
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
const THINTRIANGLE_GUY: [MLine; 3] = {
    let half = -(0.5 * FRACUNIT as f64) as i32;
    let side = (0.7 * FRACUNIT as f64) as i32;
    [
        [[half, -side], [FRACUNIT, 0]],
        [[FRACUNIT, 0], [half, side]],
        [[half, side], [half, -side]],
    ]
};

/// The map. One is kept for the whole run of the program: how far it
/// is zoomed, the grid and the marks stay from one look to the next.
///
/// Places and sizes on the level wrap around when they get too big, as
/// they do in the original. Some do on a level more than 32767 units
/// wide.
#[derive(Clone, Debug)]
pub struct Automap {
    /// 0, 1 (all lines shown) or 2 (things too).
    cheating: i32,
    grid: bool,

    /// Whether the map is up (`automapactive`).
    pub active: bool,

    // location of window on screen
    f_x: i32,
    f_y: i32,

    // size of window on screen
    f_w: i32,
    f_h: i32,

    /// used for funky strobing effect
    lightlev: i32,
    amclock: i32,

    /// how far the window pans each tic (map coords)
    m_paninc: (i32, i32),
    /// how far the window zooms in each tic (map coords)
    mtof_zoommul: i32,
    /// how far the window zooms in each tic (fb coords)
    ftom_zoommul: i32,

    // LL x,y where the window is on the map (map coords)
    m_x: i32,
    m_y: i32,
    // UR x,y where the window is on the map (map coords)
    m_x2: i32,
    m_y2: i32,

    // width/height of window on map (map coords)
    m_w: i32,
    m_h: i32,

    // based on level size
    min_x: i32,
    min_y: i32,
    max_x: i32,
    max_y: i32,

    /// used to tell when to stop zooming out
    min_scale_mtof: i32,
    /// used to tell when to stop zooming in
    max_scale_mtof: i32,

    // old stuff for recovery later
    old_m_w: i32,
    old_m_h: i32,
    old_m_x: i32,
    old_m_y: i32,

    /// old location used by the Follower routine
    f_oldloc: (i32, i32),

    /// used by MTOF to scale from map-to-frame-buffer coords
    scale_mtof: i32,
    /// used by FTOM to scale from frame-buffer-to-map coords (=1/scale_mtof)
    scale_ftom: i32,

    /// the player represented by an arrow
    plr: usize,

    /// where the points are
    markpoints: [(i32, i32); AM_NUMMARKPOINTS],
    /// next point to be assigned
    markpointnum: usize,

    /// specifies whether to follow the player around
    followplayer: bool,

    cheat_amap: CheatSeq,

    stopped: bool,

    // What the original keeps in its functions.
    lastlevel: i32,
    lastepisode: i32,
    bigstate: bool,
}

impl Default for Automap {
    fn default() -> Automap {
        Automap::new()
    }
}

impl Automap {
    pub fn new() -> Automap {
        Automap {
            cheating: 0,
            grid: false,
            active: false,
            f_x: 0,
            f_y: 0,
            f_w: 0,
            f_h: 0,
            lightlev: 0,
            amclock: 0,
            m_paninc: (0, 0),
            mtof_zoommul: 0,
            ftom_zoommul: 0,
            m_x: 0,
            m_y: 0,
            m_x2: 0,
            m_y2: 0,
            m_w: 0,
            m_h: 0,
            min_x: 0,
            min_y: 0,
            max_x: 0,
            max_y: 0,
            min_scale_mtof: 0,
            max_scale_mtof: 0,
            old_m_w: 0,
            old_m_h: 0,
            old_m_x: 0,
            old_m_y: 0,
            f_oldloc: (0, 0),
            scale_mtof: INITSCALEMTOF,
            scale_ftom: 0,
            plr: 0,
            markpoints: [(0, 0); AM_NUMMARKPOINTS],
            markpointnum: 0,
            followplayer: true,
            cheat_amap: CheatSeq::new(&[0xb2, 0x26, 0x26, 0x2e, 0xff]),
            stopped: true,
            lastlevel: -1,
            lastepisode: -1,
            bigstate: false,
        }
    }

    // translates between frame-buffer and map distances
    fn ftom(&self, x: i32) -> i32 {
        fixed_mul(x << 16, self.scale_ftom)
    }

    fn mtof(&self, x: i32) -> i32 {
        fixed_mul(x, self.scale_mtof) >> 16
    }

    // translates between frame-buffer and map coordinates
    fn cxmtof(&self, x: i32) -> i32 {
        self.f_x + self.mtof(x.wrapping_sub(self.m_x))
    }

    fn cymtof(&self, y: i32) -> i32 {
        self.f_y + (self.f_h - self.mtof(y.wrapping_sub(self.m_y)))
    }

    /// `AM_activateNewScale`
    fn activate_new_scale(&mut self) {
        self.m_x = self.m_x.wrapping_add(self.m_w / 2);
        self.m_y = self.m_y.wrapping_add(self.m_h / 2);
        self.m_w = self.ftom(self.f_w);
        self.m_h = self.ftom(self.f_h);
        self.m_x = self.m_x.wrapping_sub(self.m_w / 2);
        self.m_y = self.m_y.wrapping_sub(self.m_h / 2);
        self.m_x2 = self.m_x.wrapping_add(self.m_w);
        self.m_y2 = self.m_y.wrapping_add(self.m_h);
    }

    /// `AM_saveScaleAndLoc`
    fn save_scale_and_loc(&mut self) {
        self.old_m_x = self.m_x;
        self.old_m_y = self.m_y;
        self.old_m_w = self.m_w;
        self.old_m_h = self.m_h;
    }

    /// Where the player's thing is.
    fn player_at(&self, world: &World) -> (i32, i32, u32) {
        let mo = world.players[self.plr].mo.expect("the player has a thing");
        let mo = world.thinkers.mobj(mo);
        (mo.x.0, mo.y.0, mo.angle.0)
    }

    /// `AM_restoreScaleAndLoc`
    fn restore_scale_and_loc(&mut self, world: &World) {
        self.m_w = self.old_m_w;
        self.m_h = self.old_m_h;
        if !self.followplayer {
            self.m_x = self.old_m_x;
            self.m_y = self.old_m_y;
        } else {
            let (x, y, _) = self.player_at(world);
            self.m_x = x.wrapping_sub(self.m_w / 2);
            self.m_y = y.wrapping_sub(self.m_h / 2);
        }
        self.m_x2 = self.m_x.wrapping_add(self.m_w);
        self.m_y2 = self.m_y.wrapping_add(self.m_h);

        // Change the scaling multipliers
        self.scale_mtof = fixed_div(self.f_w << FRACBITS, self.m_w);
        self.scale_ftom = fixed_div(FRACUNIT, self.scale_mtof);
    }

    /// `AM_addMark`: adds a marker at the current location
    fn add_mark(&mut self) {
        self.markpoints[self.markpointnum] = (
            self.m_x.wrapping_add(self.m_w / 2),
            self.m_y.wrapping_add(self.m_h / 2),
        );
        self.markpointnum = (self.markpointnum + 1) % AM_NUMMARKPOINTS;
    }

    /// `AM_findMinMaxBoundaries`: determines bounding box of all
    /// vertices, sets global variables controlling zoom range.
    fn find_min_max_boundaries(&mut self, world: &World) {
        self.min_x = MAXINT;
        self.min_y = MAXINT;
        self.max_x = -MAXINT;
        self.max_y = -MAXINT;

        for vertex in &world.level.vertexes {
            if vertex.x.0 < self.min_x {
                self.min_x = vertex.x.0;
            } else if vertex.x.0 > self.max_x {
                self.max_x = vertex.x.0;
            }

            if vertex.y.0 < self.min_y {
                self.min_y = vertex.y.0;
            } else if vertex.y.0 > self.max_y {
                self.max_y = vertex.y.0;
            }
        }

        let max_w = self.max_x.wrapping_sub(self.min_x);
        let max_h = self.max_y.wrapping_sub(self.min_y);

        let a = fixed_div(self.f_w << FRACBITS, max_w);
        let b = fixed_div(self.f_h << FRACBITS, max_h);

        self.min_scale_mtof = a.min(b);
        self.max_scale_mtof = fixed_div(self.f_h << FRACBITS, 2 * PLAYERRADIUS);
    }

    /// `AM_changeWindowLoc`
    fn change_window_loc(&mut self) {
        if self.m_paninc.0 != 0 || self.m_paninc.1 != 0 {
            self.followplayer = false;
            self.f_oldloc.0 = MAXINT;
        }

        self.m_x = self.m_x.wrapping_add(self.m_paninc.0);
        self.m_y = self.m_y.wrapping_add(self.m_paninc.1);

        if self.m_x.wrapping_add(self.m_w / 2) > self.max_x {
            self.m_x = self.max_x.wrapping_sub(self.m_w / 2);
        } else if self.m_x.wrapping_add(self.m_w / 2) < self.min_x {
            self.m_x = self.min_x.wrapping_sub(self.m_w / 2);
        }

        if self.m_y.wrapping_add(self.m_h / 2) > self.max_y {
            self.m_y = self.max_y.wrapping_sub(self.m_h / 2);
        } else if self.m_y.wrapping_add(self.m_h / 2) < self.min_y {
            self.m_y = self.min_y.wrapping_sub(self.m_h / 2);
        }

        self.m_x2 = self.m_x.wrapping_add(self.m_w);
        self.m_y2 = self.m_y.wrapping_add(self.m_h);
    }

    /// `AM_initVariables`
    fn init_variables(&mut self, game: &mut Game) {
        self.active = true;

        self.f_oldloc.0 = MAXINT;
        self.amclock = 0;
        self.lightlev = 0;

        self.m_paninc = (0, 0);
        self.ftom_zoommul = FRACUNIT;
        self.mtof_zoommul = FRACUNIT;

        self.m_w = self.ftom(self.f_w);
        self.m_h = self.ftom(self.f_h);

        // find player to center on initially
        let mut pnum = game.consoleplayer;
        if !game.playeringame[pnum] {
            pnum = (0..MAXPLAYERS)
                .find(|&i| game.playeringame[i])
                .unwrap_or(MAXPLAYERS);
        }

        self.plr = pnum;
        let world = game.world.as_ref().expect("a level is being played");
        let (x, y, _) = self.player_at(world);
        self.m_x = x.wrapping_sub(self.m_w / 2);
        self.m_y = y.wrapping_sub(self.m_h / 2);
        self.change_window_loc();

        // for saving & restoring
        self.save_scale_and_loc();

        // inform the status bar of the change
        game.status_bar.automap_entered();
    }

    /// `AM_clearMarks`
    fn clear_marks(&mut self) {
        for mark in &mut self.markpoints {
            mark.0 = -1; // means empty
        }
        self.markpointnum = 0;
    }

    /// `AM_LevelInit`: should be called at the start of every level;
    /// right now, i figure it out myself
    fn level_init(&mut self, world: &World) {
        self.f_x = 0;
        self.f_y = 0;
        self.f_w = SCREENWIDTH as i32;
        self.f_h = SCREENHEIGHT as i32 - 32;

        self.clear_marks();

        self.find_min_max_boundaries(world);
        self.scale_mtof = fixed_div(self.min_scale_mtof, (0.7 * FRACUNIT as f64) as i32);
        if self.scale_mtof > self.max_scale_mtof {
            self.scale_mtof = self.min_scale_mtof;
        }
        self.scale_ftom = fixed_div(FRACUNIT, self.scale_mtof);
    }

    /// `AM_Stop`: takes the map away.
    pub fn stop(&mut self, game: &mut Game) {
        self.active = false;
        // The original means to tell the status bar that the map has
        // gone, but fills the event in wrongly: what the bar gets is
        // the pressing of a key numbered 1, which breaks off any cheat
        // code that was being typed.
        game.status_bar_responder(Event::KeyDown(1));
        self.stopped = true;
    }

    /// `AM_Start`
    fn start(&mut self, game: &mut Game) {
        if !self.stopped {
            self.stop(game);
        }
        self.stopped = false;
        if self.lastlevel != game.map || self.lastepisode != game.episode {
            let world = game.world.as_ref().expect("a level is being played");
            self.level_init(world);
            self.lastlevel = game.map;
            self.lastepisode = game.episode;
        }
        self.init_variables(game);
    }

    /// `AM_minOutWindowScale`: set the window scale to the maximum size
    fn min_out_window_scale(&mut self) {
        self.scale_mtof = self.min_scale_mtof;
        self.scale_ftom = fixed_div(FRACUNIT, self.scale_mtof);
        self.activate_new_scale();
    }

    /// `AM_maxOutWindowScale`: set the window scale to the minimum size
    fn max_out_window_scale(&mut self) {
        self.scale_mtof = self.max_scale_mtof;
        self.scale_ftom = fixed_div(FRACUNIT, self.scale_mtof);
        self.activate_new_scale();
    }

    /// `AM_Responder`: handle events (user inputs) in automap mode.
    /// Returns whether the map kept the event to itself.
    pub fn responder(&mut self, game: &mut Game, ev: Event) -> bool {
        let mut rc = false;

        if !self.active {
            if ev == Event::KeyDown(KEY_TAB) {
                self.start(game);
                game.viewactive = false;
                rc = true;
            }
        } else if let Event::KeyDown(key) = ev {
            rc = true;
            let mut message = None;
            match key {
                KEY_RIGHTARROW => {
                    // pan right
                    if !self.followplayer {
                        self.m_paninc.0 = self.ftom(F_PANINC);
                    } else {
                        rc = false;
                    }
                }
                KEY_LEFTARROW => {
                    // pan left
                    if !self.followplayer {
                        self.m_paninc.0 = self.ftom(F_PANINC).wrapping_neg();
                    } else {
                        rc = false;
                    }
                }
                KEY_UPARROW => {
                    // pan up
                    if !self.followplayer {
                        self.m_paninc.1 = self.ftom(F_PANINC);
                    } else {
                        rc = false;
                    }
                }
                KEY_DOWNARROW => {
                    // pan down
                    if !self.followplayer {
                        self.m_paninc.1 = self.ftom(F_PANINC).wrapping_neg();
                    } else {
                        rc = false;
                    }
                }
                AM_ZOOMOUTKEY => {
                    // zoom out
                    self.mtof_zoommul = M_ZOOMOUT;
                    self.ftom_zoommul = M_ZOOMIN;
                }
                AM_ZOOMINKEY => {
                    // zoom in
                    self.mtof_zoommul = M_ZOOMIN;
                    self.ftom_zoommul = M_ZOOMOUT;
                }
                KEY_TAB => {
                    self.bigstate = false;
                    game.viewactive = true;
                    self.stop(game);
                }
                AM_GOBIGKEY => {
                    self.bigstate = !self.bigstate;
                    if self.bigstate {
                        self.save_scale_and_loc();
                        self.min_out_window_scale();
                    } else {
                        let world = game.world.as_ref().expect("a level is being played");
                        self.restore_scale_and_loc(world);
                    }
                }
                AM_FOLLOWKEY => {
                    self.followplayer = !self.followplayer;
                    self.f_oldloc.0 = MAXINT;
                    message = Some(if self.followplayer {
                        AMSTR_FOLLOWON
                    } else {
                        AMSTR_FOLLOWOFF
                    });
                }
                AM_GRIDKEY => {
                    self.grid = !self.grid;
                    message = Some(if self.grid {
                        AMSTR_GRIDON
                    } else {
                        AMSTR_GRIDOFF
                    });
                }
                AM_MARKKEY => {
                    let buffer = format!("{} {}", AMSTR_MARKEDSPOT, self.markpointnum);
                    // The message must last as long as the program:
                    // each mark keeps a few bytes for good.
                    message = Some(&*Box::leak(buffer.into_boxed_str()));
                    self.add_mark();
                }
                AM_CLEARMARKKEY => {
                    self.clear_marks();
                    message = Some(AMSTR_MARKSCLEARED);
                }
                _ => {
                    rc = false;
                }
            }
            if let (Some(message), Some(world)) = (message, game.world.as_mut()) {
                world.players[self.plr].message = Some(message);
            }
            if game.deathmatch == 0 && self.cheat_amap.check(key as u8) {
                rc = false;
                self.cheating = (self.cheating + 1) % 3;
            }
        } else if let Event::KeyUp(key) = ev {
            match key {
                KEY_RIGHTARROW | KEY_LEFTARROW => {
                    if !self.followplayer {
                        self.m_paninc.0 = 0;
                    }
                }
                KEY_UPARROW | KEY_DOWNARROW => {
                    if !self.followplayer {
                        self.m_paninc.1 = 0;
                    }
                }
                AM_ZOOMOUTKEY | AM_ZOOMINKEY => {
                    self.mtof_zoommul = FRACUNIT;
                    self.ftom_zoommul = FRACUNIT;
                }
                _ => {}
            }
        }

        rc
    }

    /// For comparing with the C game: whether the map is up, where
    /// its corner is, its scale, the state of its cheat code and
    /// whether it follows the player.
    pub fn state(&self) -> String {
        format!(
            "{} {} {} {} {} {}",
            self.active as i32,
            self.m_x,
            self.m_y,
            self.scale_mtof,
            self.cheating,
            self.followplayer as i32
        )
    }

    /// `AM_changeWindowScale`: zooming
    fn change_window_scale(&mut self) {
        // Change the scaling multipliers
        self.scale_mtof = fixed_mul(self.scale_mtof, self.mtof_zoommul);
        self.scale_ftom = fixed_div(FRACUNIT, self.scale_mtof);

        if self.scale_mtof < self.min_scale_mtof {
            self.min_out_window_scale();
        } else if self.scale_mtof > self.max_scale_mtof {
            self.max_out_window_scale();
        } else {
            self.activate_new_scale();
        }
    }

    /// `AM_doFollowPlayer`
    fn do_follow_player(&mut self, world: &World) {
        let (x, y, _) = self.player_at(world);
        if self.f_oldloc != (x, y) {
            self.m_x = self.ftom(self.mtof(x)).wrapping_sub(self.m_w / 2);
            self.m_y = self.ftom(self.mtof(y)).wrapping_sub(self.m_h / 2);
            self.m_x2 = self.m_x.wrapping_add(self.m_w);
            self.m_y2 = self.m_y.wrapping_add(self.m_h);
            self.f_oldloc = (x, y);
        }
    }

    /// `AM_Ticker`: updates on Game Tick
    pub fn ticker(&mut self, world: &World) {
        if !self.active {
            return;
        }

        self.amclock += 1;

        if self.followplayer {
            self.do_follow_player(world);
        }

        // Change the zoom if necessary
        if self.ftom_zoommul != FRACUNIT {
            self.change_window_scale();
        }

        // Change x,y location
        if self.m_paninc.0 != 0 || self.m_paninc.1 != 0 {
            self.change_window_loc();
        }

        // Update light level
        // AM_updateLightLev();
    }

    /// `AM_clipMline`: automap clipping of lines.
    ///
    /// Based on Cohen-Sutherland clipping algorithm but with a
    /// slightly faster reject and precalculated slopes. If the speed
    /// is needed, use a hash algorithm to handle the common cases.
    fn clip_mline(&self, ml: &MLine) -> Option<FLine> {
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
    fn draw_fline(&self, fb: &mut [u8], fl: &FLine, color: i32) {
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
    fn gridlines(low: i32, size: i32, origin: i32) -> impl Iterator<Item = i32> {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn map(scale: i32) -> Automap {
        let mut map = Automap::new();
        map.f_w = 320;
        map.f_h = 168;
        map.scale_mtof = scale;
        map.scale_ftom = fixed_div(FRACUNIT, scale);
        map.m_w = map.ftom(map.f_w);
        map.m_h = map.ftom(map.f_h);
        map.m_x2 = map.m_x + map.m_w;
        map.m_y2 = map.m_y + map.m_h;
        map
    }

    #[test]
    fn the_constants_are_the_c_ones() {
        assert_eq!(INITSCALEMTOF, 13107);
        assert_eq!(M_ZOOMIN, 66846);
        assert_eq!(M_ZOOMOUT, 64250);
        assert_eq!(THINTRIANGLE_GUY[0], [[-32768, -45875], [65536, 0]]);
    }

    #[test]
    fn a_line_outside_the_window_is_not_drawn() {
        let map = map(FRACUNIT);
        let far = 1000 * FRACUNIT;
        assert!(map
            .clip_mline(&[[far, far], [far + FRACUNIT, far]])
            .is_none());
        assert!(map.clip_mline(&[[-far, 0], [-far, far]]).is_none());
    }

    #[test]
    fn a_line_across_the_window_is_cut_to_it() {
        let map = map(FRACUNIT);
        let y = 100 * FRACUNIT;
        let fl = map
            .clip_mline(&[[-50 * FRACUNIT, y], [500 * FRACUNIT, y]])
            .unwrap();
        assert_eq!((fl.a, fl.b), ((0, 68), (319, 68)));

        let mut fb = vec![0u8; 320 * 168];
        map.draw_fline(&mut fb, &fl, 7);
        assert_eq!(fb.iter().filter(|&&dot| dot == 7).count(), 320);
        assert!(fb[68 * 320..69 * 320].iter().all(|&dot| dot == 7));
    }

    #[test]
    fn marks_go_round_after_ten() {
        let mut map = map(FRACUNIT);
        map.clear_marks();
        for _ in 0..11 {
            map.add_mark();
        }
        assert_eq!(map.markpointnum, 1);
        assert!(map.markpoints.iter().all(|mark| mark.0 != -1));
        map.clear_marks();
        assert!(map.markpoints.iter().all(|mark| mark.0 == -1));
    }

    #[test]
    fn the_grid_has_a_line_at_each_block() {
        let unit = 128 * FRACUNIT;
        let lines =
            |low, size, origin| -> Vec<i32> { Automap::gridlines(low, size, origin).collect() };
        assert_eq!(lines(0, 2 * unit, 0), [0, unit]);
        assert_eq!(lines(1, 2 * unit, 0), [unit, 2 * unit]);
        // Left of the blocks the first line is left out, as in the
        // original.
        assert_eq!(lines(0, 2 * unit, 5 * FRACUNIT), [unit + 5 * FRACUNIT]);
        assert_eq!(lines(0, 0, 0), []);
    }

    #[test]
    fn the_grid_ends_where_the_numbers_do() {
        let unit = 128 * FRACUNIT;
        let low = MAXINT - 2 * unit;
        let lines: Vec<i32> = Automap::gridlines(low, 2 * unit, low).collect();
        assert_eq!(lines, [low, low + unit]);
    }

    #[test]
    fn a_line_of_any_length_is_cut() {
        // As long as lines can be on the screen's scale.
        let map = map(FRACUNIT);
        let ends = [i32::MIN, -FRACUNIT, 0, 100 * FRACUNIT, MAXINT];
        for a in ends.map(|x| ends.map(|y| [x, y])).concat() {
            for b in ends.map(|x| ends.map(|y| [x, y])).concat() {
                if let Some(fl) = map.clip_mline(&[a, b]) {
                    let inside = |(x, y)| (0..320).contains(&x) && (0..168).contains(&y);
                    assert!(inside(fl.a) && inside(fl.b), "{a:?} {b:?}");
                }
            }
        }
    }
}
