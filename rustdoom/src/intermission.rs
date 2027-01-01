//! Intermission screens, after `wi_stuff.c`: the tally after a level
//! and the map of the episode with the way to the next one.
//!
//! Sounds and music are not played here: they are put in `sounds` and
//! `music` for whoever runs the game to take.

use crate::game::WbStart;
use crate::info::{SFX_BAREXP, SFX_PISTOL, SFX_PLDETH, SFX_SGCOCK, SFX_SLOP};
use crate::play::player::{Player, MAXPLAYERS};
use crate::play::sound::{start_plain, SoundEvent};
use crate::play::user::{BT_ATTACK, BT_USE};
use crate::play::GameMode;
use crate::random::Random;
use crate::render::{SCREENHEIGHT, SCREENWIDTH};
use crate::video::{draw_patch, Patch};
use crate::wad::{Wad, WadError};

const TICRATE: i32 = 35;

//
// Data needed to add patches to full screen intermission pics.
// Patches are statistics messages, and animations.
// Loads of by-pixel layout and placement, offsets etc.
//

// GLOBAL LOCATIONS
const WI_TITLEY: i32 = 2;
const WI_SPACINGY: i32 = 33;

// SINGLE-PLAYER STUFF
const SP_STATSX: i32 = 50;
const SP_STATSY: i32 = 50;

const SP_TIMEX: i32 = 16;
const SP_TIMEY: i32 = SCREENHEIGHT as i32 - 32;

// NET GAME STUFF
const NG_STATSY: i32 = 50;
const NG_SPACINGX: i32 = 64;

// DEATHMATCH STUFF
const DM_MATRIXX: i32 = 42;
const DM_MATRIXY: i32 = 68;

const DM_SPACINGX: i32 = 40;

const DM_TOTALSX: i32 = 269;

const DM_KILLERSX: i32 = 10;
const DM_KILLERSY: i32 = 100;
const DM_VICTIMSX: i32 = 5;
const DM_VICTIMSY: i32 = 50;

/// in seconds
const SHOWNEXTLOCDELAY: i32 = 4;

const W: i32 = SCREENWIDTH as i32;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum AnimKind {
    Always,
    /// (Not used by any of the tables.)
    #[allow(dead_code)]
    Random,
    Level,
}

/// Animation (`anim_t`), the part that is fixed. There is another
/// anim_t used in p_spec.
struct AnimInfo {
    kind: AnimKind,
    /// period in tics between animations
    period: i32,
    /// number of animation frames
    nanims: i32,
    /// location of animation
    loc: (i32, i32),
    /// ALWAYS: n/a, RANDOM: period deviation (<256), LEVEL: level
    data1: i32,
    /// ALWAYS: n/a, RANDOM: random base period, LEVEL: n/a
    data2: i32,
}

const fn always(period: i32, x: i32, y: i32) -> AnimInfo {
    AnimInfo {
        kind: AnimKind::Always,
        period,
        nanims: 3,
        loc: (x, y),
        data1: 0,
        data2: 0,
    }
}

const fn level(nanims: i32, x: i32, y: i32, level: i32) -> AnimInfo {
    AnimInfo {
        kind: AnimKind::Level,
        period: TICRATE / 3,
        nanims,
        loc: (x, y),
        data1: level,
        data2: 0,
    }
}

/// The part of an animation that changes.
#[derive(Copy, Clone, Default, Debug)]
struct AnimState {
    /// next value of bcnt (used in conjunction with period)
    nexttic: i32,
    /// next frame number to animate
    ctr: i32,
}

/// Where the levels are on the map of each episode (`lnodes`).
static LNODES: [[(i32, i32); 9]; 3] = [
    // Episode 0 World Map
    [
        (185, 164), // location of level 0 (CJ)
        (148, 143), // location of level 1 (CJ)
        (69, 122),  // location of level 2 (CJ)
        (209, 102), // location of level 3 (CJ)
        (116, 89),  // location of level 4 (CJ)
        (166, 55),  // location of level 5 (CJ)
        (71, 56),   // location of level 6 (CJ)
        (135, 29),  // location of level 7 (CJ)
        (71, 24),   // location of level 8 (CJ)
    ],
    // Episode 1 World Map should go here
    [
        (254, 25),  // location of level 0 (CJ)
        (97, 50),   // location of level 1 (CJ)
        (188, 64),  // location of level 2 (CJ)
        (128, 78),  // location of level 3 (CJ)
        (214, 92),  // location of level 4 (CJ)
        (133, 130), // location of level 5 (CJ)
        (208, 136), // location of level 6 (CJ)
        (148, 140), // location of level 7 (CJ)
        (235, 158), // location of level 8 (CJ)
    ],
    // Episode 2 World Map should go here
    [
        (156, 168), // location of level 0 (CJ)
        (48, 154),  // location of level 1 (CJ)
        (174, 95),  // location of level 2 (CJ)
        (265, 75),  // location of level 3 (CJ)
        (130, 48),  // location of level 4 (CJ)
        (279, 23),  // location of level 5 (CJ)
        (198, 48),  // location of level 6 (CJ)
        (140, 25),  // location of level 7 (CJ)
        (281, 136), // location of level 8 (CJ)
    ],
];

//
// Animation locations for episode 0 (1).
// Using patches saves a lot of space,
//  as they replace 320x200 full screen frames.
//
static EPSD0ANIMINFO: [AnimInfo; 10] = [
    always(TICRATE / 3, 224, 104),
    always(TICRATE / 3, 184, 160),
    always(TICRATE / 3, 112, 136),
    always(TICRATE / 3, 72, 112),
    always(TICRATE / 3, 88, 96),
    always(TICRATE / 3, 64, 48),
    always(TICRATE / 3, 192, 40),
    always(TICRATE / 3, 136, 16),
    always(TICRATE / 3, 80, 16),
    always(TICRATE / 3, 64, 24),
];

static EPSD1ANIMINFO: [AnimInfo; 9] = [
    level(1, 128, 136, 1),
    level(1, 128, 136, 2),
    level(1, 128, 136, 3),
    level(1, 128, 136, 4),
    level(1, 128, 136, 5),
    level(1, 128, 136, 6),
    level(1, 128, 136, 7),
    level(3, 192, 144, 8),
    level(1, 128, 136, 8),
];

static EPSD2ANIMINFO: [AnimInfo; 6] = [
    always(TICRATE / 3, 104, 168),
    always(TICRATE / 3, 40, 136),
    always(TICRATE / 3, 160, 96),
    always(TICRATE / 3, 104, 80),
    always(TICRATE / 3, 120, 32),
    always(TICRATE / 4, 40, 0),
];

static ANIMS: [&[AnimInfo]; 3] = [&EPSD0ANIMINFO, &EPSD1ANIMINFO, &EPSD2ANIMINFO];

/// States for the intermission (`stateenum_t`).
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Stage {
    NoState,
    StatCount,
    ShowNextLoc,
}

/// The intermission. One is kept for the whole run of the program, as
/// a little of it lasts from one intermission to the next.
#[derive(Clone, Debug)]
pub struct Intermission {
    mode: GameMode,
    deathmatch: bool,
    netgame: bool,
    playeringame: [bool; MAXPLAYERS],

    /// used to accelerate or skip a stage
    acceleratestage: bool,
    /// wbs->pnum
    me: usize,
    /// specifies current state
    pub stage: Stage,
    /// contains information passed into intermission
    pub wbs: WbStart,
    /// used for general timing
    cnt: i32,
    /// used for timing of background animation
    bcnt: i32,

    cnt_kills: [i32; MAXPLAYERS],
    cnt_items: [i32; MAXPLAYERS],
    cnt_secret: [i32; MAXPLAYERS],
    cnt_time: i32,
    cnt_par: i32,
    cnt_pause: i32,

    snl_pointeron: bool,

    dm_state: i32,
    dm_frags: [[i32; MAXPLAYERS]; MAXPLAYERS],
    dm_totals: [i32; MAXPLAYERS],

    cnt_frags: [i32; MAXPLAYERS],
    dofrags: i32,
    ng_state: i32,

    sp_state: i32,

    anims: [[AnimState; 10]; 3],

    /// The background, as it was drawn when the intermission started
    /// (`screens[1]`).
    background: Vec<u8>,

    /// Sounds that were started, by their numbers in the sound table.
    pub sounds: Vec<usize>,
    /// The same sounds as they are to be played, when sounds are
    /// played at all.
    pub started: Vec<SoundEvent>,
    /// Maximum volume of a sound effect (`snd_SfxVolume`), or nothing
    /// when sounds are not played.
    pub snd_sfx_volume: Option<i32>,
    /// Music that was started.
    pub music: Option<&'static str>,
    /// The same, for whoever plays it to take away.
    pub music_change: Option<&'static str>,
}

impl Default for Intermission {
    fn default() -> Intermission {
        Intermission::new()
    }
}

impl Intermission {
    pub fn new() -> Intermission {
        Intermission {
            mode: GameMode::Shareware,
            deathmatch: false,
            netgame: false,
            playeringame: [false; MAXPLAYERS],
            acceleratestage: false,
            me: 0,
            stage: Stage::NoState,
            wbs: WbStart::default(),
            cnt: 0,
            bcnt: 0,
            cnt_kills: [0; MAXPLAYERS],
            cnt_items: [0; MAXPLAYERS],
            cnt_secret: [0; MAXPLAYERS],
            cnt_time: 0,
            cnt_par: 0,
            cnt_pause: 0,
            snl_pointeron: false,
            dm_state: 0,
            dm_frags: [[0; MAXPLAYERS]; MAXPLAYERS],
            dm_totals: [0; MAXPLAYERS],
            cnt_frags: [0; MAXPLAYERS],
            dofrags: 0,
            ng_state: 0,
            sp_state: 0,
            anims: [[AnimState::default(); 10]; 3],
            background: vec![0; SCREENWIDTH * SCREENHEIGHT],
            sounds: Vec::new(),
            started: Vec::new(),
            snd_sfx_volume: None,
            music: None,
            music_change: None,
        }
    }

    fn sound(&mut self, rng: &mut Random, sfx: usize) {
        self.sounds.push(sfx);
        if let Some(volume) = self.snd_sfx_volume {
            // The pitch is taken from the random numbers now: the
            // pictures in the background take from them as well.
            self.started.extend(start_plain(rng, sfx, volume));
        }
    }

    /// The animations of the episode, when it has any.
    fn anim_infos(&self) -> &'static [AnimInfo] {
        if self.mode == GameMode::Commercial || self.wbs.epsd > 2 {
            return &[];
        }
        ANIMS[self.wbs.epsd as usize]
    }

    //
    // CODE
    //

    /// `WI_slamBackground`: slam background
    fn slam_background(&self, screen: &mut [u8]) {
        screen.copy_from_slice(&self.background);
    }

    /// The name of the picture with the name of a level.
    fn lname(&self, level: i32) -> String {
        if self.mode == GameMode::Commercial {
            format!("CWILV{level:02}")
        } else {
            format!("WILV{}{}", self.wbs.epsd, level)
        }
    }

    /// `WI_drawLF`: draws "<Levelname> Finished!"
    fn draw_lf(&self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        let mut y = WI_TITLEY;
        let lname = Patch(wad.lump_by_name(&self.lname(self.wbs.last))?);
        let finished = Patch(wad.lump_by_name("WIF")?);

        // draw <LevelName>
        draw_patch(screen, (W - lname.width()) / 2, y, lname);

        // draw "Finished!"
        y += (5 * lname.height()) / 4;

        draw_patch(screen, (W - finished.width()) / 2, y, finished);
        Ok(())
    }

    /// `WI_drawEL`: draws "Entering <LevelName>"
    fn draw_el(&self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        let mut y = WI_TITLEY;
        let lname = Patch(wad.lump_by_name(&self.lname(self.wbs.next))?);
        let entering = Patch(wad.lump_by_name("WIENTER")?);

        // draw "Entering"
        draw_patch(screen, (W - entering.width()) / 2, y, entering);

        // draw level
        y += (5 * lname.height()) / 4;

        draw_patch(screen, (W - lname.width()) / 2, y, lname);
        Ok(())
    }

    /// `WI_drawOnLnode`: draws the first of the pictures that fits at
    /// the place of a level on the map.
    fn draw_on_lnode(
        &self,
        wad: &Wad,
        screen: &mut [u8],
        n: i32,
        c: &[&str],
    ) -> Result<(), WadError> {
        let (x, y) = LNODES[self.wbs.epsd as usize][n as usize];
        for name in c {
            let patch = Patch(wad.lump_by_name(name)?);
            let left = x - patch.leftoffset();
            let top = y - patch.topoffset();
            let right = left + patch.width();
            let bottom = top + patch.height();

            if left >= 0 && right < W && top >= 0 && bottom < SCREENHEIGHT as i32 {
                draw_patch(screen, x, y, patch);
                return Ok(());
            }
        }

        // DEBUG: could not place patch on the level.
        Ok(())
    }

    /// `WI_initAnimatedBack`
    fn init_animated_back(&mut self, rng: &mut Random) {
        let infos = self.anim_infos();
        let bcnt = self.bcnt;
        for (i, a) in infos.iter().enumerate() {
            let st = &mut self.anims[self.wbs.epsd as usize][i];

            // init variables
            st.ctr = -1;

            // specify the next time to draw it
            st.nexttic = match a.kind {
                AnimKind::Always => bcnt + 1 + (rng.m_random() % a.period),
                AnimKind::Random => bcnt + 1 + a.data2 + (rng.m_random() % a.data1),
                AnimKind::Level => bcnt + 1,
            };
        }
    }

    /// `WI_updateAnimatedBack`
    fn update_animated_back(&mut self, rng: &mut Random) {
        let infos = self.anim_infos();
        let bcnt = self.bcnt;
        for (i, a) in infos.iter().enumerate() {
            let st = &mut self.anims[self.wbs.epsd as usize][i];

            if bcnt == st.nexttic {
                match a.kind {
                    AnimKind::Always => {
                        st.ctr += 1;
                        if st.ctr >= a.nanims {
                            st.ctr = 0;
                        }
                        st.nexttic = bcnt + a.period;
                    }
                    AnimKind::Random => {
                        st.ctr += 1;
                        if st.ctr == a.nanims {
                            st.ctr = -1;
                            st.nexttic = bcnt + a.data2 + (rng.m_random() % a.data1);
                        } else {
                            st.nexttic = bcnt + a.period;
                        }
                    }
                    AnimKind::Level => {
                        // gawd-awful hack for level anims
                        if !(self.stage == Stage::StatCount && i == 7) && self.wbs.next == a.data1 {
                            st.ctr += 1;
                            if st.ctr == a.nanims {
                                st.ctr -= 1;
                            }
                            st.nexttic = bcnt + a.period;
                        }
                    }
                }
            }
        }
    }

    /// `WI_drawAnimatedBack`. The original starts with
    /// `if (commercial) return;`, which asks whether a name for a kind
    /// of game is not zero, and it is not: so this version of the game
    /// never draws the animations of the maps. They are drawn here
    /// when `animate` is set, which the game does not do.
    fn draw_animated_back(
        &self,
        wad: &Wad,
        screen: &mut [u8],
        animate: bool,
    ) -> Result<(), WadError> {
        if !animate {
            return Ok(());
        }

        let epsd = self.wbs.epsd;
        for (i, a) in self.anim_infos().iter().enumerate() {
            let ctr = self.anims[epsd as usize][i].ctr;
            if ctr >= 0 {
                // HACK ALERT! The last animation of the second episode
                // has the pictures of its fifth.
                let j = if epsd == 1 && i == 8 { 4 } else { i };
                let name = format!("WIA{epsd}{j:02}{ctr:02}");
                draw_patch(screen, a.loc.0, a.loc.1, Patch(wad.lump_by_name(&name)?));
            }
        }
        Ok(())
    }

    /// `WI_drawNum`: draws a number. If digits > 0, then use that many
    /// digits minimum, otherwise only use as many as necessary.
    /// Returns new x position.
    fn draw_num(
        &self,
        wad: &Wad,
        screen: &mut [u8],
        mut x: i32,
        y: i32,
        mut n: i32,
        mut digits: i32,
    ) -> Result<i32, WadError> {
        let fontwidth = Patch(wad.lump_by_name("WINUM0")?).width();

        if digits < 0 {
            if n == 0 {
                // make variable-length zeros 1 digit long
                digits = 1;
            } else {
                // figure out # of digits in #
                digits = 0;
                let mut temp = n;
                while temp != 0 {
                    temp /= 10;
                    digits += 1;
                }
            }
        }

        let neg = n < 0;
        if neg {
            n = -n;
        }

        // if non-number, do not draw it
        if n == 1994 {
            return Ok(0);
        }

        // draw the new number
        while digits > 0 {
            digits -= 1;
            x -= fontwidth;
            let name = format!("WINUM{}", n % 10);
            draw_patch(screen, x, y, Patch(wad.lump_by_name(&name)?));
            n /= 10;
        }

        // draw a minus sign if necessary
        if neg {
            x -= 8;
            draw_patch(screen, x, y, Patch(wad.lump_by_name("WIMINUS")?));
        }

        Ok(x)
    }

    /// `WI_drawPercent`
    fn draw_percent(
        &self,
        wad: &Wad,
        screen: &mut [u8],
        x: i32,
        y: i32,
        p: i32,
    ) -> Result<(), WadError> {
        if p < 0 {
            return Ok(());
        }

        draw_patch(screen, x, y, Patch(wad.lump_by_name("WIPCNT")?));
        self.draw_num(wad, screen, x, y, p, -1)?;
        Ok(())
    }

    /// `WI_drawTime`: display level completion time and par, or
    /// "sucks" message if overflow.
    fn draw_time(
        &self,
        wad: &Wad,
        screen: &mut [u8],
        mut x: i32,
        y: i32,
        t: i32,
    ) -> Result<(), WadError> {
        if t < 0 {
            return Ok(());
        }

        if t <= 61 * 59 {
            let colon = Patch(wad.lump_by_name("WICOLON")?);
            let mut div = 1;

            loop {
                let n = (t / div) % 60;
                x = self.draw_num(wad, screen, x, y, n, 2)? - colon.width();
                div *= 60;

                // draw
                if div == 60 || t / div != 0 {
                    draw_patch(screen, x, y, colon);
                }

                if t / div == 0 {
                    break;
                }
            }
        } else {
            // "sucks"
            let sucks = Patch(wad.lump_by_name("WISUCKS")?);
            draw_patch(screen, x - sucks.width(), y, sucks);
        }
        Ok(())
    }

    /// `WI_initNoState`
    fn init_no_state(&mut self) {
        self.stage = Stage::NoState;
        self.acceleratestage = false;
        self.cnt = 10;
    }

    /// `WI_updateNoState`: true when the intermission is over
    /// (`G_WorldDone`).
    fn update_no_state(&mut self, rng: &mut Random) -> bool {
        self.update_animated_back(rng);

        self.cnt -= 1;
        self.cnt == 0
    }

    /// `WI_initShowNextLoc`
    fn init_show_next_loc(&mut self, rng: &mut Random) {
        self.stage = Stage::ShowNextLoc;
        self.acceleratestage = false;
        self.cnt = SHOWNEXTLOCDELAY * TICRATE;

        self.init_animated_back(rng);
    }

    /// `WI_updateShowNextLoc`
    fn update_show_next_loc(&mut self, rng: &mut Random) {
        self.update_animated_back(rng);

        self.cnt -= 1;
        if self.cnt == 0 || self.acceleratestage {
            self.init_no_state();
        } else {
            self.snl_pointeron = (self.cnt & 31) < 20;
        }
    }

    /// `WI_drawShowNextLoc`
    fn draw_show_next_loc(
        &self,
        wad: &Wad,
        screen: &mut [u8],
        animate: bool,
    ) -> Result<(), WadError> {
        self.slam_background(screen);

        // draw animated background
        self.draw_animated_back(wad, screen, animate)?;

        if self.mode != GameMode::Commercial {
            if self.wbs.epsd > 2 {
                return self.draw_el(wad, screen);
            }

            let last = if self.wbs.last == 8 {
                self.wbs.next - 1
            } else {
                self.wbs.last
            };

            // draw a splat on taken cities.
            for i in 0..=last {
                self.draw_on_lnode(wad, screen, i, &["WISPLAT"])?;
            }

            // splat the secret level?
            if self.wbs.didsecret {
                self.draw_on_lnode(wad, screen, 8, &["WISPLAT"])?;
            }

            // draw flashing ptr
            if self.snl_pointeron {
                self.draw_on_lnode(wad, screen, self.wbs.next, &["WIURH0", "WIURH1"])?;
            }
        }

        // draws which level you are entering..
        if self.mode != GameMode::Commercial || self.wbs.next != 30 {
            self.draw_el(wad, screen)?;
        }
        Ok(())
    }

    /// `WI_fragSum`
    fn frag_sum(&self, playernum: usize) -> i32 {
        let mut frags = 0;

        for i in 0..MAXPLAYERS {
            if self.playeringame[i] && i != playernum {
                frags += self.wbs.plyr[playernum].frags[i];
            }
        }

        // JDC hack - negative frags.
        frags -= self.wbs.plyr[playernum].frags[playernum];

        frags
    }

    /// `WI_initDeathmatchStats`
    fn init_deathmatch_stats(&mut self, rng: &mut Random) {
        self.stage = Stage::StatCount;
        self.acceleratestage = false;
        self.dm_state = 1;

        self.cnt_pause = TICRATE;

        for i in 0..MAXPLAYERS {
            if self.playeringame[i] {
                for j in 0..MAXPLAYERS {
                    if self.playeringame[j] {
                        self.dm_frags[i][j] = 0;
                    }
                }

                self.dm_totals[i] = 0;
            }
        }

        self.init_animated_back(rng);
    }

    /// Goes on from the tally to the map, or in DOOM II to the end.
    fn after_stats(&mut self, rng: &mut Random) {
        if self.mode == GameMode::Commercial {
            self.init_no_state();
        } else {
            self.init_show_next_loc(rng);
        }
    }

    /// `WI_updateDeathmatchStats`
    fn update_deathmatch_stats(&mut self, rng: &mut Random) {
        self.update_animated_back(rng);

        if self.acceleratestage && self.dm_state != 4 {
            self.acceleratestage = false;

            for i in 0..MAXPLAYERS {
                if self.playeringame[i] {
                    for j in 0..MAXPLAYERS {
                        if self.playeringame[j] {
                            self.dm_frags[i][j] = self.wbs.plyr[i].frags[j];
                        }
                    }

                    self.dm_totals[i] = self.frag_sum(i);
                }
            }

            self.sound(rng, SFX_BAREXP);
            self.dm_state = 4;
        }

        if self.dm_state == 2 {
            if self.bcnt & 3 == 0 {
                self.sound(rng, SFX_PISTOL);
            }

            let mut stillticking = false;

            for i in 0..MAXPLAYERS {
                if self.playeringame[i] {
                    for j in 0..MAXPLAYERS {
                        if self.playeringame[j] && self.dm_frags[i][j] != self.wbs.plyr[i].frags[j]
                        {
                            if self.wbs.plyr[i].frags[j] < 0 {
                                self.dm_frags[i][j] -= 1;
                            } else {
                                self.dm_frags[i][j] += 1;
                            }

                            self.dm_frags[i][j] = self.dm_frags[i][j].clamp(-99, 99);

                            stillticking = true;
                        }
                    }
                    self.dm_totals[i] = self.frag_sum(i).clamp(-99, 99);
                }
            }
            if !stillticking {
                self.sound(rng, SFX_BAREXP);
                self.dm_state += 1;
            }
        } else if self.dm_state == 4 {
            if self.acceleratestage {
                self.sound(rng, SFX_SLOP);
                self.after_stats(rng);
            }
        } else if self.dm_state & 1 != 0 {
            self.cnt_pause -= 1;
            if self.cnt_pause == 0 {
                self.dm_state += 1;
                self.cnt_pause = TICRATE;
            }
        }
    }

    /// `WI_drawDeathmatchStats`
    fn draw_deathmatch_stats(
        &self,
        wad: &Wad,
        screen: &mut [u8],
        animate: bool,
    ) -> Result<(), WadError> {
        self.slam_background(screen);

        // draw animated background
        self.draw_animated_back(wad, screen, animate)?;
        self.draw_lf(wad, screen)?;

        // draw stat titles (top line)
        let total = Patch(wad.lump_by_name("WIMSTT")?);
        draw_patch(
            screen,
            DM_TOTALSX - total.width() / 2,
            DM_MATRIXY - WI_SPACINGY + 10,
            total,
        );

        draw_patch(
            screen,
            DM_KILLERSX,
            DM_KILLERSY,
            Patch(wad.lump_by_name("WIKILRS")?),
        );
        draw_patch(
            screen,
            DM_VICTIMSX,
            DM_VICTIMSY,
            Patch(wad.lump_by_name("WIVCTMS")?),
        );

        // draw P?
        let mut x = DM_MATRIXX + DM_SPACINGX;
        let mut y = DM_MATRIXY;

        for i in 0..MAXPLAYERS {
            if self.playeringame[i] {
                let p = Patch(wad.lump_by_name(&format!("STPB{i}"))?);
                draw_patch(screen, x - p.width() / 2, DM_MATRIXY - WI_SPACINGY, p);

                draw_patch(screen, DM_MATRIXX - p.width() / 2, y, p);

                if i == self.me {
                    let bstar = Patch(wad.lump_by_name("STFDEAD0")?);
                    draw_patch(screen, x - p.width() / 2, DM_MATRIXY - WI_SPACINGY, bstar);

                    let star = Patch(wad.lump_by_name("STFST01")?);
                    draw_patch(screen, DM_MATRIXX - p.width() / 2, y, star);
                }
            }
            x += DM_SPACINGX;
            y += WI_SPACINGY;
        }

        // draw stats
        y = DM_MATRIXY + 10;
        let w = Patch(wad.lump_by_name("WINUM0")?).width();

        for i in 0..MAXPLAYERS {
            x = DM_MATRIXX + DM_SPACINGX;

            if self.playeringame[i] {
                for j in 0..MAXPLAYERS {
                    if self.playeringame[j] {
                        self.draw_num(wad, screen, x + w, y, self.dm_frags[i][j], 2)?;
                    }

                    x += DM_SPACINGX;
                }
                self.draw_num(wad, screen, DM_TOTALSX + w, y, self.dm_totals[i], 2)?;
            }
            y += WI_SPACINGY;
        }
        Ok(())
    }

    /// `WI_initNetgameStats`
    fn init_netgame_stats(&mut self, rng: &mut Random) {
        self.stage = Stage::StatCount;
        self.acceleratestage = false;
        self.ng_state = 1;

        self.cnt_pause = TICRATE;

        for i in 0..MAXPLAYERS {
            if !self.playeringame[i] {
                continue;
            }

            self.cnt_kills[i] = 0;
            self.cnt_items[i] = 0;
            self.cnt_secret[i] = 0;
            self.cnt_frags[i] = 0;

            // (This is not set to zero first: it keeps what it had
            // after the intermission before.)
            self.dofrags += self.frag_sum(i);
        }

        self.dofrags = (self.dofrags != 0) as i32;

        self.init_animated_back(rng);
    }

    fn kills_of(&self, i: usize) -> i32 {
        (self.wbs.plyr[i].skills * 100) / self.wbs.maxkills
    }

    fn items_of(&self, i: usize) -> i32 {
        (self.wbs.plyr[i].sitems * 100) / self.wbs.maxitems
    }

    fn secret_of(&self, i: usize) -> i32 {
        (self.wbs.plyr[i].ssecret * 100) / self.wbs.maxsecret
    }

    /// `WI_updateNetgameStats`
    fn update_netgame_stats(&mut self, rng: &mut Random) {
        self.update_animated_back(rng);

        if self.acceleratestage && self.ng_state != 10 {
            self.acceleratestage = false;

            for i in 0..MAXPLAYERS {
                if !self.playeringame[i] {
                    continue;
                }

                self.cnt_kills[i] = self.kills_of(i);
                self.cnt_items[i] = self.items_of(i);
                self.cnt_secret[i] = self.secret_of(i);

                if self.dofrags != 0 {
                    self.cnt_frags[i] = self.frag_sum(i);
                }
            }
            self.sound(rng, SFX_BAREXP);
            self.ng_state = 10;
        }

        if self.ng_state == 2 {
            if self.bcnt & 3 == 0 {
                self.sound(rng, SFX_PISTOL);
            }

            let mut stillticking = false;

            for i in 0..MAXPLAYERS {
                if !self.playeringame[i] {
                    continue;
                }

                self.cnt_kills[i] += 2;

                if self.cnt_kills[i] >= self.kills_of(i) {
                    self.cnt_kills[i] = self.kills_of(i);
                } else {
                    stillticking = true;
                }
            }

            if !stillticking {
                self.sound(rng, SFX_BAREXP);
                self.ng_state += 1;
            }
        } else if self.ng_state == 4 {
            if self.bcnt & 3 == 0 {
                self.sound(rng, SFX_PISTOL);
            }

            let mut stillticking = false;

            for i in 0..MAXPLAYERS {
                if !self.playeringame[i] {
                    continue;
                }

                self.cnt_items[i] += 2;
                if self.cnt_items[i] >= self.items_of(i) {
                    self.cnt_items[i] = self.items_of(i);
                } else {
                    stillticking = true;
                }
            }
            if !stillticking {
                self.sound(rng, SFX_BAREXP);
                self.ng_state += 1;
            }
        } else if self.ng_state == 6 {
            if self.bcnt & 3 == 0 {
                self.sound(rng, SFX_PISTOL);
            }

            let mut stillticking = false;

            for i in 0..MAXPLAYERS {
                if !self.playeringame[i] {
                    continue;
                }

                self.cnt_secret[i] += 2;

                if self.cnt_secret[i] >= self.secret_of(i) {
                    self.cnt_secret[i] = self.secret_of(i);
                } else {
                    stillticking = true;
                }
            }

            if !stillticking {
                self.sound(rng, SFX_BAREXP);
                self.ng_state += 1 + 2 * (self.dofrags == 0) as i32;
            }
        } else if self.ng_state == 8 {
            if self.bcnt & 3 == 0 {
                self.sound(rng, SFX_PISTOL);
            }

            let mut stillticking = false;

            for i in 0..MAXPLAYERS {
                if !self.playeringame[i] {
                    continue;
                }

                self.cnt_frags[i] += 1;

                let fsum = self.frag_sum(i);
                if self.cnt_frags[i] >= fsum {
                    self.cnt_frags[i] = fsum;
                } else {
                    stillticking = true;
                }
            }

            if !stillticking {
                self.sound(rng, SFX_PLDETH);
                self.ng_state += 1;
            }
        } else if self.ng_state == 10 {
            if self.acceleratestage {
                self.sound(rng, SFX_SGCOCK);
                self.after_stats(rng);
            }
        } else if self.ng_state & 1 != 0 {
            self.cnt_pause -= 1;
            if self.cnt_pause == 0 {
                self.ng_state += 1;
                self.cnt_pause = TICRATE;
            }
        }
    }

    /// `WI_drawNetgameStats`
    fn draw_netgame_stats(
        &self,
        wad: &Wad,
        screen: &mut [u8],
        animate: bool,
    ) -> Result<(), WadError> {
        let pwidth = Patch(wad.lump_by_name("WIPCNT")?).width();
        let star = Patch(wad.lump_by_name("STFST01")?);
        let dofrags = self.dofrags != 0;
        let statsx = 32 + star.width() / 2 + 32 * (!dofrags) as i32;

        self.slam_background(screen);

        // draw animated background
        self.draw_animated_back(wad, screen, animate)?;

        self.draw_lf(wad, screen)?;

        // draw stat titles (top line)
        let kills = Patch(wad.lump_by_name("WIOSTK")?);
        draw_patch(
            screen,
            statsx + NG_SPACINGX - kills.width(),
            NG_STATSY,
            kills,
        );

        let items = Patch(wad.lump_by_name("WIOSTI")?);
        draw_patch(
            screen,
            statsx + 2 * NG_SPACINGX - items.width(),
            NG_STATSY,
            items,
        );

        let secret = Patch(wad.lump_by_name("WIOSTS")?);
        draw_patch(
            screen,
            statsx + 3 * NG_SPACINGX - secret.width(),
            NG_STATSY,
            secret,
        );

        if dofrags {
            let frags = Patch(wad.lump_by_name("WIFRGS")?);
            draw_patch(
                screen,
                statsx + 4 * NG_SPACINGX - frags.width(),
                NG_STATSY,
                frags,
            );
        }

        // draw stats
        let mut y = NG_STATSY + kills.height();

        for i in 0..MAXPLAYERS {
            if !self.playeringame[i] {
                continue;
            }

            let mut x = statsx;
            let p = Patch(wad.lump_by_name(&format!("STPB{i}"))?);
            draw_patch(screen, x - p.width(), y, p);

            if i == self.me {
                draw_patch(screen, x - p.width(), y, star);
            }

            x += NG_SPACINGX;
            self.draw_percent(wad, screen, x - pwidth, y + 10, self.cnt_kills[i])?;
            x += NG_SPACINGX;
            self.draw_percent(wad, screen, x - pwidth, y + 10, self.cnt_items[i])?;
            x += NG_SPACINGX;
            self.draw_percent(wad, screen, x - pwidth, y + 10, self.cnt_secret[i])?;
            x += NG_SPACINGX;

            if dofrags {
                self.draw_num(wad, screen, x, y + 10, self.cnt_frags[i], -1)?;
            }

            y += WI_SPACINGY;
        }
        Ok(())
    }

    /// `WI_initStats`
    fn init_stats(&mut self, rng: &mut Random) {
        self.stage = Stage::StatCount;
        self.acceleratestage = false;
        self.sp_state = 1;
        self.cnt_kills[0] = -1;
        self.cnt_items[0] = -1;
        self.cnt_secret[0] = -1;
        self.cnt_time = -1;
        self.cnt_par = -1;
        self.cnt_pause = TICRATE;

        self.init_animated_back(rng);
    }

    /// `WI_updateStats`
    fn update_stats(&mut self, rng: &mut Random) {
        self.update_animated_back(rng);

        let me = self.me;
        let time = self.wbs.plyr[me].stime / TICRATE;
        let par = self.wbs.partime / TICRATE;

        if self.acceleratestage && self.sp_state != 10 {
            self.acceleratestage = false;
            self.cnt_kills[0] = self.kills_of(me);
            self.cnt_items[0] = self.items_of(me);
            self.cnt_secret[0] = self.secret_of(me);
            self.cnt_time = time;
            self.cnt_par = par;
            self.sound(rng, SFX_BAREXP);
            self.sp_state = 10;
        }

        if self.sp_state == 2 {
            self.cnt_kills[0] += 2;

            if self.bcnt & 3 == 0 {
                self.sound(rng, SFX_PISTOL);
            }

            if self.cnt_kills[0] >= self.kills_of(me) {
                self.cnt_kills[0] = self.kills_of(me);
                self.sound(rng, SFX_BAREXP);
                self.sp_state += 1;
            }
        } else if self.sp_state == 4 {
            self.cnt_items[0] += 2;

            if self.bcnt & 3 == 0 {
                self.sound(rng, SFX_PISTOL);
            }

            if self.cnt_items[0] >= self.items_of(me) {
                self.cnt_items[0] = self.items_of(me);
                self.sound(rng, SFX_BAREXP);
                self.sp_state += 1;
            }
        } else if self.sp_state == 6 {
            self.cnt_secret[0] += 2;

            if self.bcnt & 3 == 0 {
                self.sound(rng, SFX_PISTOL);
            }

            if self.cnt_secret[0] >= self.secret_of(me) {
                self.cnt_secret[0] = self.secret_of(me);
                self.sound(rng, SFX_BAREXP);
                self.sp_state += 1;
            }
        } else if self.sp_state == 8 {
            if self.bcnt & 3 == 0 {
                self.sound(rng, SFX_PISTOL);
            }

            self.cnt_time += 3;

            if self.cnt_time >= time {
                self.cnt_time = time;
            }

            self.cnt_par += 3;

            if self.cnt_par >= par {
                self.cnt_par = par;

                if self.cnt_time >= time {
                    self.sound(rng, SFX_BAREXP);
                    self.sp_state += 1;
                }
            }
        } else if self.sp_state == 10 {
            if self.acceleratestage {
                self.sound(rng, SFX_SGCOCK);
                self.after_stats(rng);
            }
        } else if self.sp_state & 1 != 0 {
            self.cnt_pause -= 1;
            if self.cnt_pause == 0 {
                self.sp_state += 1;
                self.cnt_pause = TICRATE;
            }
        }
    }

    /// `WI_drawStats`
    fn draw_stats(&self, wad: &Wad, screen: &mut [u8], animate: bool) -> Result<(), WadError> {
        // line height
        let lh = (3 * Patch(wad.lump_by_name("WINUM0")?).height()) / 2;

        self.slam_background(screen);

        // draw animated background
        self.draw_animated_back(wad, screen, animate)?;

        self.draw_lf(wad, screen)?;

        draw_patch(
            screen,
            SP_STATSX,
            SP_STATSY,
            Patch(wad.lump_by_name("WIOSTK")?),
        );
        self.draw_percent(wad, screen, W - SP_STATSX, SP_STATSY, self.cnt_kills[0])?;

        draw_patch(
            screen,
            SP_STATSX,
            SP_STATSY + lh,
            Patch(wad.lump_by_name("WIOSTI")?),
        );
        self.draw_percent(
            wad,
            screen,
            W - SP_STATSX,
            SP_STATSY + lh,
            self.cnt_items[0],
        )?;

        draw_patch(
            screen,
            SP_STATSX,
            SP_STATSY + 2 * lh,
            Patch(wad.lump_by_name("WISCRT2")?),
        );
        self.draw_percent(
            wad,
            screen,
            W - SP_STATSX,
            SP_STATSY + 2 * lh,
            self.cnt_secret[0],
        )?;

        draw_patch(
            screen,
            SP_TIMEX,
            SP_TIMEY,
            Patch(wad.lump_by_name("WITIME")?),
        );
        self.draw_time(wad, screen, W / 2 - SP_TIMEX, SP_TIMEY, self.cnt_time)?;

        if self.wbs.epsd < 3 {
            draw_patch(
                screen,
                W / 2 + SP_TIMEX,
                SP_TIMEY,
                Patch(wad.lump_by_name("WIPAR")?),
            );
            self.draw_time(wad, screen, W - SP_TIMEX, SP_TIMEY, self.cnt_par)?;
        }
        Ok(())
    }

    /// `WI_checkForAccelerate`: check for button presses to skip
    /// delays
    fn check_for_accelerate(&mut self, players: &mut [Player; MAXPLAYERS]) {
        for (i, player) in players.iter_mut().enumerate() {
            if self.playeringame[i] {
                if player.cmd.buttons & BT_ATTACK != 0 {
                    if !player.attackdown {
                        self.acceleratestage = true;
                    }
                    player.attackdown = true;
                } else {
                    player.attackdown = false;
                }
                if player.cmd.buttons & BT_USE != 0 {
                    if !player.usedown {
                        self.acceleratestage = true;
                    }
                    player.usedown = true;
                } else {
                    player.usedown = false;
                }
            }
        }
    }

    /// `WI_Ticker`: updates stuff each tick. Returns true when the
    /// intermission is over and the game is to go on (`G_WorldDone`).
    pub fn ticker(&mut self, players: &mut [Player; MAXPLAYERS], rng: &mut Random) -> bool {
        // counter for general background animation
        self.bcnt += 1;

        if self.bcnt == 1 {
            // intermission music
            self.music = Some(if self.mode == GameMode::Commercial {
                "dm2int"
            } else {
                "inter"
            });
            self.music_change = self.music;
        }

        self.check_for_accelerate(players);

        match self.stage {
            Stage::StatCount => {
                if self.deathmatch {
                    self.update_deathmatch_stats(rng);
                } else if self.netgame {
                    self.update_netgame_stats(rng);
                } else {
                    self.update_stats(rng);
                }
                false
            }
            Stage::ShowNextLoc => {
                self.update_show_next_loc(rng);
                false
            }
            Stage::NoState => self.update_no_state(rng),
        }
    }

    /// `WI_Drawer`
    pub fn drawer(&mut self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        self.draw(wad, screen, false)
    }

    /// Draws the intermission, with the animations on the map that
    /// the original leaves out if `animate` is set.
    pub fn draw(&mut self, wad: &Wad, screen: &mut [u8], animate: bool) -> Result<(), WadError> {
        match self.stage {
            Stage::StatCount => {
                if self.deathmatch {
                    self.draw_deathmatch_stats(wad, screen, animate)
                } else if self.netgame {
                    self.draw_netgame_stats(wad, screen, animate)
                } else {
                    self.draw_stats(wad, screen, animate)
                }
            }
            Stage::ShowNextLoc => self.draw_show_next_loc(wad, screen, animate),
            Stage::NoState => {
                self.snl_pointeron = true;
                self.draw_show_next_loc(wad, screen, animate)
            }
        }
    }

    /// `WI_Start`: sets up the intermission from what the game hands
    /// over about the level that was finished.
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        &mut self,
        wbstartstruct: &WbStart,
        mode: GameMode,
        deathmatch: bool,
        netgame: bool,
        playeringame: [bool; MAXPLAYERS],
        wad: &Wad,
        rng: &mut Random,
    ) -> Result<(), WadError> {
        self.mode = mode;
        self.deathmatch = deathmatch;
        self.netgame = netgame;
        self.playeringame = playeringame;

        // WI_initVariables
        self.wbs = *wbstartstruct;

        self.acceleratestage = false;
        self.cnt = 0;
        self.bcnt = 0;
        self.me = self.wbs.pnum;

        if self.wbs.maxkills == 0 {
            self.wbs.maxkills = 1;
        }

        if self.wbs.maxitems == 0 {
            self.wbs.maxitems = 1;
        }

        if self.wbs.maxsecret == 0 {
            self.wbs.maxsecret = 1;
        }

        if mode != GameMode::Retail && self.wbs.epsd > 2 {
            self.wbs.epsd -= 3;
        }

        // WI_loadData: the pictures are looked up when they are
        // drawn; the background is drawn now.
        let name =
            if mode == GameMode::Commercial || (mode == GameMode::Retail && self.wbs.epsd == 3) {
                "INTERPIC".to_string()
            } else {
                format!("WIMAP{}", self.wbs.epsd)
            };

        // background stored in backbuffer
        draw_patch(&mut self.background, 0, 0, Patch(wad.lump_by_name(&name)?));

        if deathmatch {
            self.init_deathmatch_stats(rng);
        } else if netgame {
            self.init_netgame_stats(rng);
        } else {
            self.init_stats(rng);
        }
        Ok(())
    }
}
