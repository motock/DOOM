//! Game completion, final screen animation, after `f_finale.c`: the
//! text at the end of an episode, the picture after it, and the cast
//! of DOOM II.
//!
//! Sounds and music are not played here: they are put in `sounds` and
//! `music` for whoever runs the game to take.

use crate::info::*;
use crate::play::player::{Player, MAXPLAYERS};
use crate::play::{GameMode, Speeds};
use crate::rdata::RenderData;
use crate::render::{Renderer, SCREENHEIGHT, SCREENWIDTH};
use crate::video::{draw_patch, draw_patch_flipped, Patch};
use crate::wad::{Wad, WadError};

/// The words, which the build takes from the C game's `d_englsh.h`.
mod text {
    include!(concat!(env!("OUT_DIR"), "/finale_text.rs"));
}
use text::*;

const TEXTSPEED: i32 = 3;
const TEXTWAIT: i32 = 250;

/// The first and the number of the letters there are pictures for
/// (`HU_FONTSTART`, `HU_FONTSIZE`).
const HU_FONTSTART: i32 = b'!' as i32;
const HU_FONTSIZE: i32 = (b'_' - b'!') as i32 + 1;

/// The picture of a letter, or `None` for one that is drawn as a gap.
fn letter<'a>(wad: &'a Wad, c: u8) -> Result<Option<Patch<'a>>, WadError> {
    let c = c.to_ascii_uppercase() as i32 - HU_FONTSTART;
    // (The original lets one letter too many through here, and would
    // read past its font for it.)
    if !(0..HU_FONTSIZE).contains(&c) {
        return Ok(None);
    }
    let name = format!("STCFN{:03}", c + HU_FONTSTART);
    Ok(Some(Patch(wad.lump_by_name(&name)?)))
}

/// Final DOOM 2 animation: the casting of this motion picture
/// (`castorder`).
static CASTORDER: [(&str, usize); 17] = [
    (CC_ZOMBIE, MT_POSSESSED),
    (CC_SHOTGUN, MT_SHOTGUY),
    (CC_HEAVY, MT_CHAINGUY),
    (CC_IMP, MT_TROOP),
    (CC_DEMON, MT_SERGEANT),
    (CC_LOST, MT_SKULL),
    (CC_CACO, MT_HEAD),
    (CC_HELL, MT_KNIGHT),
    (CC_BARON, MT_BRUISER),
    (CC_ARACH, MT_BABY),
    (CC_PAIN, MT_PAIN),
    (CC_REVEN, MT_UNDEAD),
    (CC_MANCU, MT_FATSO),
    (CC_ARCH, MT_VILE),
    (CC_SPIDER, MT_SPIDER),
    (CC_CYBER, MT_CYBORG),
    (CC_HERO, MT_PLAYER),
];

/// What the finale asks of the game.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum FinaleAction {
    Nothing,
    /// Go on to the next level (`ga_worlddone`).
    WorldDone,
}

/// The finale. One is kept for the whole run of the program.
#[derive(Clone, Debug)]
pub struct Finale {
    mode: GameMode,
    episode: i32,
    map: i32,
    speeds: Speeds,

    /// Stage of animation: 0 = text, 1 = art screen, 2 = character
    /// cast
    pub stage: i32,
    pub count: i32,

    text: &'static str,
    flat: &'static str,

    pub castnum: usize,
    pub casttics: i32,
    pub caststate: usize,
    castdeath: bool,
    pub castframes: i32,
    castonmelee: i32,
    castattacking: bool,

    /// How many shots the end picture has shown.
    laststage: i32,

    /// Sounds that were started, by their numbers in the sound table.
    pub sounds: Vec<usize>,
    /// Music that was started.
    pub music: Option<&'static str>,
    /// The same, for whoever plays it to take away.
    pub music_change: Option<&'static str>,
}

impl Default for Finale {
    fn default() -> Finale {
        Finale::new()
    }
}

impl Finale {
    pub fn new() -> Finale {
        Finale {
            mode: GameMode::Shareware,
            episode: 1,
            map: 1,
            speeds: Speeds::default(),
            stage: 0,
            count: 0,
            text: "",
            flat: "",
            castnum: 0,
            casttics: 0,
            caststate: S_NULL,
            castdeath: false,
            castframes: 0,
            castonmelee: 0,
            castattacking: false,
            laststage: 0,
            sounds: Vec::new(),
            music: None,
            music_change: None,
        }
    }

    /// How long a state lasts, which for the demon depends on the
    /// game.
    fn state_tics(&self, state: usize) -> i32 {
        if (S_SARG_RUN1..=S_SARG_PAIN2).contains(&state) {
            self.speeds.sarg_tics[state - S_SARG_RUN1]
        } else {
            STATES[state].tics
        }
    }

    /// `F_StartFinale`
    pub fn start(&mut self, mode: GameMode, episode: i32, map: i32, speeds: Speeds) {
        self.mode = mode;
        self.episode = episode;
        self.map = map;
        self.speeds = speeds;

        // Okay - IWAD dependend stuff.
        // This has been changed severly, and
        //  some stuff might have changed in the process.
        match mode {
            // DOOM 1 - E1, E3 or E4, but each nine missions
            GameMode::Shareware | GameMode::Registered | GameMode::Retail => {
                self.music = Some("victor");
                self.music_change = self.music;

                match episode {
                    1 => {
                        self.flat = "FLOOR4_8";
                        self.text = E1TEXT;
                    }
                    2 => {
                        self.flat = "SFLR6_1";
                        self.text = E2TEXT;
                    }
                    3 => {
                        self.flat = "MFLR8_4";
                        self.text = E3TEXT;
                    }
                    4 => {
                        self.flat = "MFLR8_3";
                        self.text = E4TEXT;
                    }
                    _ => {
                        // Ouch.
                    }
                }
            }

            // DOOM II and missions packs with E1, M34
            GameMode::Commercial => {
                self.music = Some("read_m");
                self.music_change = self.music;

                match map {
                    6 => {
                        self.flat = "SLIME16";
                        self.text = C1TEXT;
                    }
                    11 => {
                        self.flat = "RROCK14";
                        self.text = C2TEXT;
                    }
                    20 => {
                        self.flat = "RROCK07";
                        self.text = C3TEXT;
                    }
                    30 => {
                        self.flat = "RROCK17";
                        self.text = C4TEXT;
                    }
                    15 => {
                        self.flat = "RROCK13";
                        self.text = C5TEXT;
                    }
                    31 => {
                        self.flat = "RROCK19";
                        self.text = C6TEXT;
                    }
                    _ => {
                        // Ouch.
                    }
                }
            }
        }

        self.stage = 0;
        self.count = 0;
    }

    /// `F_Responder`
    pub fn responder(&mut self, keydown: bool) -> bool {
        if self.stage == 2 {
            return self.cast_responder(keydown);
        }

        false
    }

    /// `F_Ticker`
    pub fn ticker(&mut self, players: &[Player; MAXPLAYERS]) -> FinaleAction {
        let mut action = FinaleAction::Nothing;

        // check for skipping
        if self.mode == GameMode::Commercial && self.count > 50 {
            // go on to the next level
            if players.iter().any(|player| player.cmd.buttons != 0) {
                if self.map == 30 {
                    self.start_cast();
                } else {
                    action = FinaleAction::WorldDone;
                }
            }
        }

        // advance animation
        self.count += 1;

        if self.stage == 2 {
            self.cast_ticker();
            return action;
        }

        if self.mode == GameMode::Commercial {
            return action;
        }

        if self.stage == 0 && self.count > self.text.len() as i32 * TEXTSPEED + TEXTWAIT {
            self.count = 0;
            self.stage = 1;
            // (The screen is wiped here.)
            if self.episode == 3 {
                self.music = Some("bunny");
                self.music_change = self.music;
            }
        }

        action
    }

    /// `F_TextWrite`
    fn text_write(&self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        // erase the entire screen to a tiled background
        let src = wad.lump_by_name(self.flat)?;
        for (y, row) in screen.chunks_exact_mut(SCREENWIDTH).enumerate() {
            let line = &src[(y & 63) << 6..][..64];
            for part in row.chunks_mut(64) {
                part.copy_from_slice(&line[..part.len()]);
            }
        }

        // draw some of the text onto the screen
        let mut cx = 10;
        let mut cy = 10;

        let count = ((self.count - 10) / TEXTSPEED).max(0) as usize;
        for &c in self.text.as_bytes().iter().take(count) {
            if c == b'\n' {
                cx = 10;
                cy += 11;
                continue;
            }

            let Some(patch) = letter(wad, c)? else {
                cx += 4;
                continue;
            };

            let w = patch.width();
            if cx + w > SCREENWIDTH as i32 {
                break;
            }
            draw_patch(screen, cx, cy, patch);
            cx += w;
        }
        Ok(())
    }

    fn cast_info(&self) -> &'static MobjInfo {
        &MOBJINFO[CASTORDER[self.castnum].1]
    }

    /// `F_StartCast`
    pub fn start_cast(&mut self) {
        // (The screen is wiped here.)
        self.castnum = 0;
        self.caststate = self.cast_info().seestate;
        self.casttics = self.state_tics(self.caststate);
        self.castdeath = false;
        self.stage = 2;
        self.castframes = 0;
        self.castonmelee = 0;
        self.castattacking = false;
        self.music = Some("evil");
        self.music_change = self.music;
    }

    /// `F_CastTicker`
    fn cast_ticker(&mut self) {
        self.casttics -= 1;
        if self.casttics > 0 {
            // not time to change state yet
            return;
        }

        let mut stopattack = false;

        if self.state_tics(self.caststate) == -1 || STATES[self.caststate].nextstate == S_NULL {
            // switch from deathstate to next monster
            self.castnum += 1;
            self.castdeath = false;
            if self.castnum == CASTORDER.len() {
                self.castnum = 0;
            }
            if self.cast_info().seesound != 0 {
                self.sounds.push(self.cast_info().seesound);
            }
            self.caststate = self.cast_info().seestate;
            self.castframes = 0;
        } else if self.caststate == S_PLAY_ATK1 {
            // just advance to next state in animation
            // Oh, gross hack!
            stopattack = true;
        } else {
            let st = STATES[self.caststate].nextstate;
            self.caststate = st;
            self.castframes += 1;

            // sound hacks....
            let sfx = match st {
                S_PLAY_ATK1 => SFX_DSHTGN,
                S_POSS_ATK2 => SFX_PISTOL,
                S_SPOS_ATK2 => SFX_SHOTGN,
                S_VILE_ATK2 => SFX_VILATK,
                S_SKEL_FIST2 => SFX_SKESWG,
                S_SKEL_FIST4 => SFX_SKEPCH,
                S_SKEL_MISS2 => SFX_SKEATK,
                S_FATT_ATK8 | S_FATT_ATK5 | S_FATT_ATK2 => SFX_FIRSHT,
                S_CPOS_ATK2 | S_CPOS_ATK3 | S_CPOS_ATK4 => SFX_SHOTGN,
                S_TROO_ATK3 => SFX_CLAW,
                S_SARG_ATK2 => SFX_SGTATK,
                S_BOSS_ATK2 | S_BOS2_ATK2 | S_HEAD_ATK2 => SFX_FIRSHT,
                S_SKULL_ATK2 => SFX_SKLATK,
                S_SPID_ATK2 | S_SPID_ATK3 => SFX_SHOTGN,
                S_BSPI_ATK2 => SFX_PLASMA,
                S_CYBER_ATK2 | S_CYBER_ATK4 | S_CYBER_ATK6 => SFX_RLAUNC,
                S_PAIN_ATK3 => SFX_SKLATK,
                _ => 0,
            };

            if sfx != 0 {
                self.sounds.push(sfx);
            }
        }

        if !stopattack && self.castframes == 12 {
            // go into attack frame
            self.castattacking = true;
            let info = self.cast_info();
            self.caststate = if self.castonmelee != 0 {
                info.meleestate
            } else {
                info.missilestate
            };
            self.castonmelee ^= 1;
            if self.caststate == S_NULL {
                self.caststate = if self.castonmelee != 0 {
                    info.meleestate
                } else {
                    info.missilestate
                };
            }
        }

        if stopattack
            || (self.castattacking
                && (self.castframes == 24 || self.caststate == self.cast_info().seestate))
        {
            self.castattacking = false;
            self.castframes = 0;
            self.caststate = self.cast_info().seestate;
        }

        self.casttics = self.state_tics(self.caststate);
        if self.casttics == -1 {
            self.casttics = 15;
        }
    }

    /// `F_CastResponder`
    fn cast_responder(&mut self, keydown: bool) -> bool {
        if !keydown {
            return false;
        }

        if self.castdeath {
            // already in dying frames
            return true;
        }

        // go into death frame
        self.castdeath = true;
        self.caststate = self.cast_info().deathstate;
        self.casttics = self.state_tics(self.caststate);
        self.castframes = 0;
        self.castattacking = false;
        if self.cast_info().deathsound != 0 {
            self.sounds.push(self.cast_info().deathsound);
        }

        true
    }

    /// `F_CastPrint`
    fn cast_print(&self, wad: &Wad, screen: &mut [u8], text: &str) -> Result<(), WadError> {
        // find width
        let mut width = 0;
        for &c in text.as_bytes() {
            width += match letter(wad, c)? {
                Some(patch) => patch.width(),
                None => 4,
            };
        }

        // draw it
        let mut cx = 160 - width / 2;
        for &c in text.as_bytes() {
            let Some(patch) = letter(wad, c)? else {
                cx += 4;
                continue;
            };

            draw_patch(screen, cx, 180, patch);
            cx += patch.width();
        }
        Ok(())
    }

    /// `F_CastDrawer`
    fn cast_drawer(
        &self,
        wad: &Wad,
        data: &RenderData,
        renderer: &Renderer,
        screen: &mut [u8],
    ) -> Result<(), WadError> {
        // erase the entire screen to a background
        draw_patch(screen, 0, 0, Patch(wad.lump_by_name("BOSSBACK")?));

        self.cast_print(wad, screen, CASTORDER[self.castnum].0)?;

        // draw the current frame in the middle of the screen
        let state = &STATES[self.caststate];
        let Some((lump, flip)) = renderer.sprite_lump(state.sprite, state.frame) else {
            return Ok(());
        };

        let patch = Patch(wad.lump((lump + data.firstspritelump) as usize));
        if flip {
            draw_patch_flipped(screen, 160, 170, patch);
        } else {
            draw_patch(screen, 160, 170, patch);
        }
        Ok(())
    }

    /// `F_BunnyScroll`
    fn bunny_scroll(&mut self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        let p1 = Patch(wad.lump_by_name("PFUB2")?);
        let p2 = Patch(wad.lump_by_name("PFUB1")?);

        let scrolled = (320 - (self.count - 230) / 2).clamp(0, 320) as usize;

        for x in 0..SCREENWIDTH {
            // F_DrawPatchCol
            if x + scrolled < 320 {
                p1.draw_column(screen, x, x + scrolled);
            } else {
                p2.draw_column(screen, x, x + scrolled - 320);
            }
        }

        if self.count < 1130 {
            return Ok(());
        }

        let x = (SCREENWIDTH as i32 - 13 * 8) / 2;
        let y = (SCREENHEIGHT as i32 - 8 * 8) / 2;
        if self.count < 1180 {
            draw_patch(screen, x, y, Patch(wad.lump_by_name("END0")?));
            self.laststage = 0;
            return Ok(());
        }

        let stage = ((self.count - 1180) / 5).min(6);
        if stage > self.laststage {
            self.sounds.push(SFX_PISTOL);
            self.laststage = stage;
        }

        let name = format!("END{stage}");
        draw_patch(screen, x, y, Patch(wad.lump_by_name(&name)?));
        Ok(())
    }

    /// `F_Drawer`
    pub fn drawer(
        &mut self,
        wad: &Wad,
        data: &RenderData,
        renderer: &Renderer,
        screen: &mut [u8],
    ) -> Result<(), WadError> {
        if self.stage == 2 {
            return self.cast_drawer(wad, data, renderer, screen);
        }

        if self.stage == 0 {
            return self.text_write(wad, screen);
        }

        let name = match self.episode {
            1 => {
                if self.mode == GameMode::Retail {
                    "CREDIT"
                } else {
                    "HELP2"
                }
            }
            2 => "VICTORY2",
            3 => return self.bunny_scroll(wad, screen),
            4 => "ENDPIC",
            _ => return Ok(()),
        };
        draw_patch(screen, 0, 0, Patch(wad.lump_by_name(name)?));
        Ok(())
    }
}
