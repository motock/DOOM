//! The automap, after `am_map.c`: the level drawn from above as
//! lines, with the player as an arrow.
//!
//! The map is drawn over the view, above the status bar. Positions on
//! the map are in the level's fixed-point units (the `m_` names),
//! positions on the screen in pixels (the `f_` names). `draw` has the
//! drawing.

use crate::fixed::{Fixed, FRACBITS};
use crate::game::{Event, Game, KEY_DOWNARROW, KEY_LEFTARROW, KEY_RIGHTARROW, KEY_UPARROW};
use crate::play::player::MAXPLAYERS;
use crate::play::World;
use crate::render::{SCREENHEIGHT, SCREENWIDTH};
use crate::status_bar::CheatSeq;

mod draw;

/// The words, which the build takes from the C game's `d_englsh.h`.
mod text {
    include!(concat!(env!("OUT_DIR"), "/am_text.rs"));
}
use text::*;

const FRACUNIT: i32 = 1 << FRACBITS;
const MAXINT: i32 = i32::MAX;
const PLAYERRADIUS: i32 = 16 * FRACUNIT;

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
}

#[cfg(test)]
mod tests;
