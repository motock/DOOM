//! Status bar code, after `st_stuff.c`, `st_lib.c` and `m_cheat.c`.
//! Does the face/direction indicator animatin, the palette indicators
//! (red for pain, and so on), and the cheat codes.
//!
//! The original's widgets point at the numbers they show. Here each
//! one looks its number up in the player when it is drawn.

use crate::angle::{Angle, ANG180, ANG45};
use crate::game::{Event, Game};
use crate::play::player::{
    Player, AM_NOAMMO, CF_GODMODE, CF_NOCLIP, MAXPLAYERS, NUMAMMO, NUMWEAPONS, PW_INVULNERABILITY,
    PW_IRONFEET, PW_STRENGTH, WEAPONINFO, WP_CHAINSAW,
};
use crate::play::{GameMode, World};
use crate::render::{point_to_angle2, SCREENHEIGHT, SCREENWIDTH};
use crate::video::{draw_patch, Patch};
use crate::wad::{Wad, WadError};

/// The words, which the build takes from the C game's `d_englsh.h`.
mod text {
    include!(concat!(env!("OUT_DIR"), "/st_text.rs"));
}
use text::*;

const TICRATE: i32 = 35;

/// Size of statusbar.
pub const ST_HEIGHT: usize = 32;
pub const ST_WIDTH: usize = SCREENWIDTH;
pub const ST_Y: i32 = (SCREENHEIGHT - ST_HEIGHT) as i32;

//
// STATUS BAR DATA
//

// Palette indices. For damage/bonus red-/gold-shifts
const STARTREDPALS: i32 = 1;
const STARTBONUSPALS: i32 = 9;
const NUMREDPALS: i32 = 8;
const NUMBONUSPALS: i32 = 4;
// Radiation suit, green shift.
const RADIATIONPAL: i32 = 13;

// Location of status bar
const ST_X: i32 = 0;

const ST_FX: i32 = 143;

// Number of status faces.
const ST_NUMPAINFACES: i32 = 5;
const ST_NUMSTRAIGHTFACES: i32 = 3;
const ST_NUMTURNFACES: i32 = 2;
const ST_NUMSPECIALFACES: i32 = 3;

const ST_FACESTRIDE: i32 = ST_NUMSTRAIGHTFACES + ST_NUMTURNFACES + ST_NUMSPECIALFACES;

const ST_TURNOFFSET: i32 = ST_NUMSTRAIGHTFACES;
const ST_OUCHOFFSET: i32 = ST_TURNOFFSET + ST_NUMTURNFACES;
const ST_EVILGRINOFFSET: i32 = ST_OUCHOFFSET + 1;
const ST_RAMPAGEOFFSET: i32 = ST_EVILGRINOFFSET + 1;
const ST_GODFACE: i32 = ST_NUMPAINFACES * ST_FACESTRIDE;
const ST_DEADFACE: i32 = ST_GODFACE + 1;

const ST_FACESX: i32 = 143;
const ST_FACESY: i32 = 168;

const ST_EVILGRINCOUNT: i32 = 2 * TICRATE;
const ST_STRAIGHTFACECOUNT: i32 = TICRATE / 2;
const ST_TURNCOUNT: i32 = TICRATE;
const ST_RAMPAGEDELAY: i32 = 2 * TICRATE;

const ST_MUCHPAIN: i32 = 20;

// Location and size of statistics, justified according to widget type.

// AMMO number pos.
const ST_AMMOWIDTH: i32 = 3;
const ST_AMMOX: i32 = 44;
const ST_AMMOY: i32 = 171;

// HEALTH number pos.
const ST_HEALTHX: i32 = 90;
const ST_HEALTHY: i32 = 171;

// Weapon pos.
const ST_ARMSX: i32 = 111;
const ST_ARMSY: i32 = 172;
const ST_ARMSBGX: i32 = 104;
const ST_ARMSBGY: i32 = 168;
const ST_ARMSXSPACE: i32 = 12;
const ST_ARMSYSPACE: i32 = 10;

// Frags pos.
const ST_FRAGSX: i32 = 138;
const ST_FRAGSY: i32 = 171;
const ST_FRAGSWIDTH: i32 = 2;

// ARMOR number pos.
const ST_ARMORX: i32 = 221;
const ST_ARMORY: i32 = 171;

// Key icon positions.
const ST_KEYX: i32 = 239;
const ST_KEYY: [i32; 3] = [171, 181, 191];

// Ammunition counter, and the most of each that can be carried.
const ST_AMMO0X: i32 = 288;
const ST_MAXAMMO0X: i32 = 314;
const ST_AMMO0Y: [i32; 4] = [173, 179, 191, 185];

/// The number shown for a weapon that uses no ammunition: it is not
/// drawn.
const LARGEAMMO: i32 = 1994;

/// `SCRAMBLE`: the cheat codes are kept with their bits mixed up.
const fn scramble(a: u8) -> u8 {
    ((a & 1) << 7)
        + ((a & 2) << 5)
        + (a & 4)
        + ((a & 8) << 1)
        + ((a & 16) >> 1)
        + (a & 32)
        + ((a & 64) >> 5)
        + ((a & 128) >> 7)
}

/// A cheat code being typed (`cheatseq_t`).
#[derive(Clone, Debug)]
pub(crate) struct CheatSeq {
    sequence: Vec<u8>,
    p: usize,
}

impl CheatSeq {
    pub(crate) fn new(sequence: &[u8]) -> CheatSeq {
        CheatSeq {
            sequence: sequence.to_vec(),
            p: 0,
        }
    }

    /// `cht_CheckCheat`: called in st_stuff module, which handles the
    /// input. Returns true if the cheat was successful.
    pub(crate) fn check(&mut self, key: u8) -> bool {
        let mut rc = false;

        if self.sequence[self.p] == 0 {
            self.sequence[self.p] = key;
            self.p += 1;
        } else if scramble(key) == self.sequence[self.p] {
            self.p += 1;
        } else {
            self.p = 0;
        }

        if self.sequence[self.p] == 1 {
            self.p += 1;
        } else if self.sequence[self.p] == 0xff {
            // end of sequence character
            self.p = 0;
            rc = true;
        }

        rc
    }

    /// `cht_GetParam`: the keys that were typed after the code.
    fn param(&mut self) -> Vec<u8> {
        let mut buffer = Vec::new();
        let mut p = self
            .sequence
            .iter()
            .position(|&c| c == 1)
            .expect("the code takes keys")
            + 1;

        loop {
            let c = self.sequence[p];
            buffer.push(c);
            self.sequence[p] = 0;
            p += 1;
            if c == 0 || self.sequence[p] == 0xff {
                break;
            }
        }

        buffer
    }
}

/// Where the number of the weapon in hand comes from.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Ready {
    /// A weapon without ammunition.
    Large,
    /// An index into the player's ammunition.
    Ammo(usize),
}

/// What a cheat code asks for beyond the player.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Music {
    /// DOOM: the music of the nth map, counted through the episodes
    /// from zero.
    Map(i32),
    /// DOOM II: the nth piece, from one.
    Piece(i32),
}

/// The status bar. One is kept for the whole run of the program.
#[derive(Clone, Debug)]
pub struct StatusBar {
    mode: GameMode,
    deathmatch: bool,
    netgame: bool,
    /// The player it shows (`plyr`).
    consoleplayer: usize,

    /// ST_Start() has just been called
    firsttime: bool,
    /// used for timing
    clock: u32,
    /// whether left-side main status bar is active
    statusbaron: bool,
    /// !deathmatch
    notdeathmatch: bool,
    /// !deathmatch && st_statusbaron
    armson: bool,
    /// !deathmatch
    fragson: bool,

    /// number of frags so far in deathmatch
    fragscount: i32,
    /// used to use appopriately pained face
    oldhealth: i32,
    /// used for evil grin
    oldweaponsowned: [bool; NUMWEAPONS],
    /// count until face changes
    facecount: i32,
    /// current face index, used by w_faces
    faceindex: i32,
    /// holds key-type for each key box on bar
    keyboxes: [i32; 3],
    /// a random number per tick
    randomnumber: i32,

    /// The palette that was asked for last (`st_palette`).
    st_palette: i32,
    /// The palette to show now: 0 is the plain one.
    pub palette: i32,
    /// A palette the bar has asked for since this was last taken
    /// (`I_SetPalette`).
    pub set_palette: Option<i32>,
    stopped: bool,

    // What the original keeps in its functions.
    lastcalc: i32,
    calc_oldhealth: i32,
    lastattackdown: i32,
    priority: i32,

    // The widgets: what they showed last.
    ready: Ready,
    arms_old: [i32; 6],
    faces_old: i32,
    keyboxes_old: [i32; 3],
    armsbg_old: bool,

    /// The bar without its numbers (`screens[4]`).
    background: Vec<u8>,

    cheat_mus: CheatSeq,
    cheat_god: CheatSeq,
    cheat_ammo: CheatSeq,
    cheat_ammonokey: CheatSeq,
    cheat_noclip: CheatSeq,
    cheat_commercial_noclip: CheatSeq,
    cheat_powerup: [CheatSeq; 7],
    cheat_choppers: CheatSeq,
    cheat_clev: CheatSeq,
    cheat_mypos: CheatSeq,

    /// Music a cheat code asked for.
    pub music: Option<Music>,
    /// The same, for whoever plays it to take away.
    pub music_change: Option<Music>,
}

fn named<'a>(wad: &'a Wad, name: &str) -> Result<Patch<'a>, WadError> {
    Ok(Patch(wad.lump_by_name(name)?))
}

/// The name of the picture of a face.
fn face_name(index: i32) -> String {
    if index == ST_GODFACE {
        return "STFGOD0".to_string();
    }
    if index == ST_DEADFACE {
        return "STFDEAD0".to_string();
    }
    let pain = index / ST_FACESTRIDE;
    match index % ST_FACESTRIDE {
        j @ 0..=2 => format!("STFST{pain}{j}"),
        // turn right
        3 => format!("STFTR{pain}0"),
        // turn left
        4 => format!("STFTL{pain}0"),
        // ouch!
        5 => format!("STFOUCH{pain}"),
        // evil grin ;)
        6 => format!("STFEVL{pain}"),
        // pissed off
        _ => format!("STFKILL{pain}"),
    }
}

impl Default for StatusBar {
    fn default() -> StatusBar {
        StatusBar::new(GameMode::Shareware)
    }
}

impl StatusBar {
    /// `ST_Init`
    pub fn new(mode: GameMode) -> StatusBar {
        let powerup = |last: &[u8]| {
            let mut sequence = vec![0xb2, 0x26, 0x62, 0xa6, 0x32, 0xf6, 0x36, 0x26];
            sequence.extend_from_slice(last);
            sequence.push(0xff);
            CheatSeq::new(&sequence)
        };

        StatusBar {
            mode,
            deathmatch: false,
            netgame: false,
            consoleplayer: 0,
            firsttime: false,
            clock: 0,
            statusbaron: false,
            notdeathmatch: false,
            armson: false,
            fragson: false,
            fragscount: 0,
            oldhealth: -1,
            oldweaponsowned: [false; NUMWEAPONS],
            facecount: 0,
            faceindex: 0,
            keyboxes: [0; 3],
            randomnumber: 0,
            st_palette: 0,
            palette: 0,
            set_palette: None,
            stopped: true,
            lastcalc: 0,
            calc_oldhealth: -1,
            lastattackdown: -1,
            priority: 0,
            ready: Ready::Ammo(0),
            arms_old: [-1; 6],
            faces_old: -1,
            keyboxes_old: [-1; 3],
            armsbg_old: false,
            background: vec![0; ST_WIDTH * ST_HEIGHT],

            // Massive bunches of cheat shit
            //  to keep it from being easy to figure them out.
            // Yeah, right...
            cheat_mus: CheatSeq::new(&[0xb2, 0x26, 0xb6, 0xae, 0xea, 1, 0, 0, 0xff]),
            cheat_choppers: CheatSeq::new(&[
                0xb2, 0x26, 0xe2, 0x32, 0xf6, 0x2a, 0x2a, 0xa6, 0x6a, 0xea, 0xff,
            ]),
            cheat_god: CheatSeq::new(&[0xb2, 0x26, 0x26, 0xaa, 0x26, 0xff]),
            cheat_ammo: CheatSeq::new(&[0xb2, 0x26, 0xf2, 0x66, 0xa2, 0xff]),
            cheat_ammonokey: CheatSeq::new(&[0xb2, 0x26, 0x66, 0xa2, 0xff]),
            // Smashing Pumpkins Into Samml Piles Of Putried Debris.
            cheat_noclip: CheatSeq::new(&[
                0xb2, 0x26, 0xea, 0x2a, 0xb2, 0xea, 0x2a, 0xf6, 0x2a, 0x26, 0xff,
            ]),
            cheat_commercial_noclip: CheatSeq::new(&[0xb2, 0x26, 0xe2, 0x36, 0xb2, 0x2a, 0xff]),
            cheat_powerup: [
                powerup(&[0x6e]),
                powerup(&[0xea]),
                powerup(&[0xb2]),
                powerup(&[0x6a]),
                powerup(&[0xa2]),
                powerup(&[0x36]),
                powerup(&[]),
            ],
            cheat_clev: CheatSeq::new(&[0xb2, 0x26, 0xe2, 0x36, 0xa6, 0x6e, 1, 0, 0, 0xff]),
            cheat_mypos: CheatSeq::new(&[0xb2, 0x26, 0xb6, 0xba, 0x2a, 0xf6, 0xea, 0xff]),

            music: None,
            music_change: None,
        }
    }

    //
    // STATUS BAR CODE
    //

    /// `ST_refreshBackground`
    fn refresh_background(&mut self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        if self.statusbaron {
            draw_patch(&mut self.background, ST_X, 0, named(wad, "STBAR")?);

            if self.netgame {
                let faceback = format!("STFB{}", self.consoleplayer);
                draw_patch(&mut self.background, ST_FX, 0, named(wad, &faceback)?);
            }

            let at = ST_Y as usize * SCREENWIDTH;
            screen[at..at + ST_WIDTH * ST_HEIGHT].copy_from_slice(&self.background);
        }
        Ok(())
    }

    /// The automap has come up (`AM_MSGENTERED`).
    pub fn automap_entered(&mut self) {
        self.firsttime = true;
    }

    /// `ST_Responder`: respond to keyboard input events, intercept
    /// cheats. Never keeps the event to itself.
    pub fn responder(&mut self, game: &mut Game, ev: Event) -> bool {
        // if a user keypress...
        let Event::KeyDown(key) = ev else {
            return false;
        };
        let key = key as u8;
        let skill = game.skill;
        let Some(world) = game.world.as_mut() else {
            return false;
        };
        let me = self.consoleplayer;

        if !self.netgame {
            // b. - enabled for more debug fun.
            // if (gameskill != sk_nightmare) {

            // 'dqd' cheat for toggleable god mode
            if self.cheat_god.check(key) {
                let plyr = &mut world.players[me];
                plyr.cheats ^= CF_GODMODE;
                if plyr.cheats & CF_GODMODE != 0 {
                    plyr.health = 100;
                    plyr.message = Some(STSTR_DQDON);
                    if let Some(mo) = plyr.mo {
                        world.thinkers.mobj_mut(mo).health = 100;
                    }
                } else {
                    plyr.message = Some(STSTR_DQDOFF);
                }
            }
            // 'fa' cheat for killer fucking arsenal
            else if self.cheat_ammonokey.check(key) {
                let plyr = &mut world.players[me];
                plyr.armorpoints = 200;
                plyr.armortype = 2;

                plyr.weaponowned = [true; NUMWEAPONS];
                plyr.ammo = plyr.maxammo;

                plyr.message = Some(STSTR_FAADDED);
            }
            // 'kfa' cheat for key full ammo
            else if self.cheat_ammo.check(key) {
                let plyr = &mut world.players[me];
                plyr.armorpoints = 200;
                plyr.armortype = 2;

                plyr.weaponowned = [true; NUMWEAPONS];
                plyr.ammo = plyr.maxammo;
                plyr.cards = [true; 6];

                plyr.message = Some(STSTR_KFAADDED);
            }
            // 'mus' cheat for changing music
            else if self.cheat_mus.check(key) {
                let plyr = &mut world.players[me];
                plyr.message = Some(STSTR_MUS);
                let buf = self.cheat_mus.param();
                let (a, b) = (buf[0] as i32, buf[1] as i32);

                if self.mode == GameMode::Commercial {
                    let number = (a - '0' as i32) * 10 + b - '0' as i32;
                    if number > 35 {
                        plyr.message = Some(STSTR_NOMUS);
                    } else {
                        self.music = Some(Music::Piece(number));
                        self.music_change = self.music;
                    }
                } else {
                    let number = (a - '1' as i32) * 9 + (b - '1' as i32);
                    if number > 31 {
                        plyr.message = Some(STSTR_NOMUS);
                    } else {
                        self.music = Some(Music::Map(number));
                        self.music_change = self.music;
                    }
                }
            }
            // Simplified, accepting both "noclip" and "idspispopd".
            // no clipping mode cheat
            else if self.cheat_noclip.check(key) || self.cheat_commercial_noclip.check(key) {
                let plyr = &mut world.players[me];
                plyr.cheats ^= CF_NOCLIP;

                if plyr.cheats & CF_NOCLIP != 0 {
                    plyr.message = Some(STSTR_NCON);
                } else {
                    plyr.message = Some(STSTR_NCOFF);
                }
            }
            // 'behold?' power-up cheats
            for i in 0..6 {
                if self.cheat_powerup[i].check(key) {
                    if world.players[me].powers[i] == 0 {
                        world.give_power(me, i);
                    } else if i != PW_STRENGTH {
                        world.players[me].powers[i] = 1;
                    } else {
                        world.players[me].powers[i] = 0;
                    }

                    world.players[me].message = Some(STSTR_BEHOLDX);
                }
            }

            // 'behold' power-up menu
            if self.cheat_powerup[6].check(key) {
                world.players[me].message = Some(STSTR_BEHOLD);
            }
            // 'choppers' invulnerability & chainsaw
            else if self.cheat_choppers.check(key) {
                let plyr = &mut world.players[me];
                plyr.weaponowned[WP_CHAINSAW] = true;
                plyr.powers[PW_INVULNERABILITY] = 1;
                plyr.message = Some(STSTR_CHOPPERS);
            }
            // 'mypos' for player position
            else if self.cheat_mypos.check(key) {
                if let Some(mo) = world.players[me].mo {
                    let mo = world.thinkers.mobj(mo);
                    let buf = format!("ang=0x{:x};x,y=(0x{:x},0x{:x})", mo.angle.0, mo.x.0, mo.y.0);
                    // The message must last as long as the program:
                    // each use of the code keeps a few bytes for good.
                    world.players[me].message = Some(Box::leak(buf.into_boxed_str()));
                }
            }
        }

        // 'clev' change-level cheat
        if self.cheat_clev.check(key) {
            let buf = self.cheat_clev.param();
            let (a, b) = (buf[0] as i32, buf[1] as i32);

            let (epsd, map) = if self.mode == GameMode::Commercial {
                (0, (a - '0' as i32) * 10 + b - '0' as i32)
            } else {
                (a - '0' as i32, b - '0' as i32)
            };

            // Catch invalid maps.
            if epsd < 1 {
                return false;
            }

            if map < 1 {
                return false;
            }

            // Ohmygod - this is not going to work.
            let (episodes, maps) = match self.mode {
                GameMode::Retail => (4, 9),
                GameMode::Registered => (3, 9),
                GameMode::Shareware => (1, 9),
                GameMode::Commercial => (1, 34),
            };
            if epsd > episodes || map > maps {
                return false;
            }

            // So be it.
            world.players[me].message = Some(STSTR_CLEV);
            game.defered_init_new(skill, epsd, map);
        }

        false
    }

    /// The number of the face that is shown (`st_faceindex`).
    pub fn face(&self) -> i32 {
        self.faceindex
    }

    /// `ST_calcPainOffset`
    fn calc_pain_offset(&mut self, plyr: &Player) -> i32 {
        let health = plyr.health.min(100);

        if health != self.calc_oldhealth {
            self.lastcalc = ST_FACESTRIDE * (((100 - health) * ST_NUMPAINFACES) / 101);
            self.calc_oldhealth = health;
        }
        self.lastcalc
    }

    /// `ST_updateFaceWidget`: this is a not-very-pretty routine which
    /// handles the face states and their timing. The precedence of
    /// expressions is: dead > evil grin > turned head > straight ahead
    fn update_face_widget(&mut self, world: &World) {
        let plyr = &world.players[self.consoleplayer];

        if self.priority < 10 {
            // dead
            if plyr.health == 0 {
                self.priority = 9;
                self.faceindex = ST_DEADFACE;
                self.facecount = 1;
            }
        }

        if self.priority < 9 && plyr.bonuscount != 0 {
            // picking up bonus
            let mut doevilgrin = false;

            for i in 0..NUMWEAPONS {
                if self.oldweaponsowned[i] != plyr.weaponowned[i] {
                    doevilgrin = true;
                    self.oldweaponsowned[i] = plyr.weaponowned[i];
                }
            }
            if doevilgrin {
                // evil grin if just picked up weapon
                self.priority = 8;
                self.facecount = ST_EVILGRINCOUNT;
                self.faceindex = self.calc_pain_offset(plyr) + ST_EVILGRINOFFSET;
            }
        }

        if self.priority < 8 {
            // An attacker that was removed since is still looked at
            // where it last was.
            let attacker = plyr
                .attacker
                .filter(|&attacker| Some(attacker) != plyr.mo)
                .and_then(|attacker| world.thinkers.get_mobj(attacker));
            let mo = plyr.mo.and_then(|mo| world.thinkers.get_mobj(mo));
            if let (true, Some(attacker), Some(mo)) = (plyr.damagecount != 0, attacker, mo) {
                // being attacked
                self.priority = 7;

                if plyr.health - self.oldhealth > ST_MUCHPAIN {
                    self.facecount = ST_TURNCOUNT;
                    self.faceindex = self.calc_pain_offset(plyr) + ST_OUCHOFFSET;
                } else {
                    let badguyangle = point_to_angle2(mo.x, mo.y, attacker.x, attacker.y);
                    let (diffang, right) = if badguyangle.0 > mo.angle.0 {
                        // whether right or left
                        let diffang = Angle(badguyangle.0.wrapping_sub(mo.angle.0));
                        (diffang, diffang.0 > ANG180.0)
                    } else {
                        // whether left or right
                        let diffang = Angle(mo.angle.0.wrapping_sub(badguyangle.0));
                        (diffang, diffang.0 <= ANG180.0)
                    }; // confusing, aint it?

                    self.facecount = ST_TURNCOUNT;
                    self.faceindex = self.calc_pain_offset(plyr);

                    if diffang.0 < ANG45.0 {
                        // head-on
                        self.faceindex += ST_RAMPAGEOFFSET;
                    } else if right {
                        // turn face right
                        self.faceindex += ST_TURNOFFSET;
                    } else {
                        // turn face left
                        self.faceindex += ST_TURNOFFSET + 1;
                    }
                }
            }
        }

        if self.priority < 7 {
            // getting hurt because of your own damn stupidity
            if plyr.damagecount != 0 {
                if plyr.health - self.oldhealth > ST_MUCHPAIN {
                    self.priority = 7;
                    self.facecount = ST_TURNCOUNT;
                    self.faceindex = self.calc_pain_offset(plyr) + ST_OUCHOFFSET;
                } else {
                    self.priority = 6;
                    self.facecount = ST_TURNCOUNT;
                    self.faceindex = self.calc_pain_offset(plyr) + ST_RAMPAGEOFFSET;
                }
            }
        }

        if self.priority < 6 {
            // rapid firing
            if plyr.attackdown {
                if self.lastattackdown == -1 {
                    self.lastattackdown = ST_RAMPAGEDELAY;
                } else {
                    self.lastattackdown -= 1;
                    if self.lastattackdown == 0 {
                        self.priority = 5;
                        self.faceindex = self.calc_pain_offset(plyr) + ST_RAMPAGEOFFSET;
                        self.facecount = 1;
                        self.lastattackdown = 1;
                    }
                }
            } else {
                self.lastattackdown = -1;
            }
        }

        if self.priority < 5 {
            // invulnerability
            if plyr.cheats & CF_GODMODE != 0 || plyr.powers[PW_INVULNERABILITY] != 0 {
                self.priority = 4;

                self.faceindex = ST_GODFACE;
                self.facecount = 1;
            }
        }

        // look left or look right if the facecount has timed out
        if self.facecount == 0 {
            self.faceindex = self.calc_pain_offset(plyr) + (self.randomnumber % 3);
            self.facecount = ST_STRAIGHTFACECOUNT;
            self.priority = 0;
        }

        self.facecount -= 1;
    }

    /// `ST_updateWidgets`
    fn update_widgets(&mut self, world: &World) {
        let plyr = &world.players[self.consoleplayer];

        // must redirect the pointer if the ready weapon has changed.
        let ammo = WEAPONINFO[plyr.readyweapon].ammo;
        self.ready = if ammo == AM_NOAMMO {
            Ready::Large
        } else {
            Ready::Ammo(ammo)
        };

        // update keycard multiple widgets
        for i in 0..3 {
            self.keyboxes[i] = if plyr.cards[i] { i as i32 } else { -1 };

            if plyr.cards[i + 3] {
                self.keyboxes[i] = i as i32 + 3;
            }
        }

        // refresh everything if this is him coming back to life
        self.update_face_widget(world);

        // used by the w_armsbg widget
        self.notdeathmatch = !self.deathmatch;

        // used by w_arms[] widgets
        self.armson = self.statusbaron && !self.deathmatch;

        // used by w_frags widget
        self.fragson = self.deathmatch && self.statusbaron;
        self.fragscount = 0;

        for i in 0..MAXPLAYERS {
            if i != self.consoleplayer {
                self.fragscount += plyr.frags[i];
            } else {
                self.fragscount -= plyr.frags[i];
            }
        }
    }

    /// `ST_Ticker`
    pub fn ticker(&mut self, world: &mut World) {
        self.clock = self.clock.wrapping_add(1);
        self.randomnumber = world.rng.m_random();
        self.update_widgets(world);
        self.oldhealth = world.players[self.consoleplayer].health;
    }

    /// `ST_doPaletteStuff`
    fn do_palette_stuff(&mut self, plyr: &Player) {
        let mut cnt = plyr.damagecount;

        if plyr.powers[PW_STRENGTH] != 0 {
            // slowly fade the berzerk out
            let bzc = 12 - (plyr.powers[PW_STRENGTH] >> 6);

            if bzc > cnt {
                cnt = bzc;
            }
        }

        let palette = if cnt != 0 {
            ((cnt + 7) >> 3).min(NUMREDPALS - 1) + STARTREDPALS
        } else if plyr.bonuscount != 0 {
            ((plyr.bonuscount + 7) >> 3).min(NUMBONUSPALS - 1) + STARTBONUSPALS
        } else if plyr.powers[PW_IRONFEET] > 4 * 32 || plyr.powers[PW_IRONFEET] & 8 != 0 {
            RADIATIONPAL
        } else {
            0
        };

        if palette != self.st_palette {
            self.st_palette = palette;
            // I_SetPalette
            self.palette = palette;
            self.set_palette = Some(palette);
        }
    }

    /// Copies a piece of the bar's background onto the screen
    /// (`V_CopyRect` from the bar's own screen). The piece is as big as
    /// some picture of the WAD, and as the original this gives up when
    /// it does not fit on the bar.
    fn restore(&self, screen: &mut [u8], x: i32, y: i32, w: i32, h: i32) -> Result<(), WadError> {
        let across = x >= 0 && w >= 0 && x + w <= ST_WIDTH as i32;
        let down = y >= ST_Y && h >= 0 && y + h <= SCREENHEIGHT as i32;
        if !across || !down {
            return Err(WadError::BadLump("Bad V_CopyRect".to_string()));
        }
        for row in 0..h as usize {
            let from = (y - ST_Y) as usize * ST_WIDTH + row * ST_WIDTH + x as usize;
            let to = (y as usize + row) * SCREENWIDTH + x as usize;
            screen[to..to + w as usize].copy_from_slice(&self.background[from..from + w as usize]);
        }
        Ok(())
    }

    /// `STlib_drawNum`: a fairly efficient way to draw a number based
    /// on differences from the old number. Note: worth the trouble?
    #[allow(clippy::too_many_arguments)]
    fn draw_num(
        &self,
        wad: &Wad,
        screen: &mut [u8],
        font: &str,
        x: i32,
        y: i32,
        width: i32,
        mut num: i32,
    ) -> Result<(), WadError> {
        let mut numdigits = width;

        let zero = named(wad, &format!("{font}0"))?;
        let w = zero.width();
        let h = zero.height();

        let neg = num < 0;

        if neg {
            if numdigits == 2 && num < -9 {
                num = -9;
            } else if numdigits == 3 && num < -99 {
                num = -99;
            }

            num = -num;
        }

        // clear the area
        self.restore(screen, x - numdigits * w, y, w * numdigits, h)?;

        // if non-number, do not draw it
        if num == LARGEAMMO {
            return Ok(());
        }

        let mut x = x;

        // in the special case of 0, you draw 0
        if num == 0 {
            draw_patch(screen, x - w, y, zero);
        }

        // draw the new number
        while num != 0 && numdigits != 0 {
            numdigits -= 1;
            x -= w;
            draw_patch(screen, x, y, named(wad, &format!("{font}{}", num % 10))?);
            num /= 10;
        }

        // draw a minus sign if necessary
        if neg {
            draw_patch(screen, x - 8, y, named(wad, "STTMINUS")?);
        }
        Ok(())
    }

    /// `STlib_updatePercent`
    fn update_percent(
        &self,
        wad: &Wad,
        screen: &mut [u8],
        x: i32,
        y: i32,
        num: i32,
        refresh: bool,
    ) -> Result<(), WadError> {
        if !self.statusbaron {
            return Ok(());
        }
        if refresh {
            draw_patch(screen, x, y, named(wad, "STTPRCNT")?);
        }
        self.draw_num(wad, screen, "STTNUM", x, y, 3, num)
    }

    /// `STlib_updateMultIcon`: draws one of several pictures, over
    /// the place of the one it drew before. `old` is the number of
    /// that one, or -1.
    #[allow(clippy::too_many_arguments)]
    fn update_mult_icon(
        &self,
        wad: &Wad,
        screen: &mut [u8],
        x: i32,
        y: i32,
        names: &dyn Fn(i32) -> String,
        old: &mut i32,
        inum: i32,
        on: bool,
        refresh: bool,
    ) -> Result<(), WadError> {
        if on && (*old != inum || refresh) && inum != -1 {
            if *old != -1 {
                let patch = named(wad, &names(*old))?;
                let px = x - patch.leftoffset();
                let py = y - patch.topoffset();
                self.restore(screen, px, py, patch.width(), patch.height())?;
            }
            draw_patch(screen, x, y, named(wad, &names(inum))?);
            *old = inum;
        }
        Ok(())
    }

    /// `ST_drawWidgets`
    fn draw_widgets(
        &mut self,
        wad: &Wad,
        plyr: &Player,
        screen: &mut [u8],
        refresh: bool,
    ) -> Result<(), WadError> {
        // used by w_arms[] widgets
        self.armson = self.statusbaron && !self.deathmatch;

        // used by w_frags widget
        self.fragson = self.deathmatch && self.statusbaron;

        // The ammunition past the four kinds there are is, in the
        // original's memory, the most of the first kinds that can be
        // carried: a fist in hand at the start shows that.
        let ammo = |i: usize| {
            if i < NUMAMMO {
                plyr.ammo[i]
            } else {
                plyr.maxammo[(i - NUMAMMO) % NUMAMMO]
            }
        };

        if self.statusbaron {
            let ready = match self.ready {
                Ready::Large => LARGEAMMO,
                Ready::Ammo(i) => ammo(i),
            };
            self.draw_num(
                wad,
                screen,
                "STTNUM",
                ST_AMMOX,
                ST_AMMOY,
                ST_AMMOWIDTH,
                ready,
            )?;

            for i in 0..4 {
                let y = ST_AMMO0Y[i];
                self.draw_num(wad, screen, "STYSNUM", ST_AMMO0X, y, 3, plyr.ammo[i])?;
                self.draw_num(wad, screen, "STYSNUM", ST_MAXAMMO0X, y, 3, plyr.maxammo[i])?;
            }
        }

        self.update_percent(wad, screen, ST_HEALTHX, ST_HEALTHY, plyr.health, refresh)?;
        self.update_percent(wad, screen, ST_ARMORX, ST_ARMORY, plyr.armorpoints, refresh)?;

        // STlib_updateBinIcon
        if self.statusbaron && (self.armsbg_old != self.notdeathmatch || refresh) {
            let armsbg = named(wad, "STARMS")?;
            if self.notdeathmatch {
                draw_patch(screen, ST_ARMSBGX, ST_ARMSBGY, armsbg);
            } else {
                let x = ST_ARMSBGX - armsbg.leftoffset();
                let y = ST_ARMSBGY - armsbg.topoffset();
                self.restore(screen, x, y, armsbg.width(), armsbg.height())?;
            }
            self.armsbg_old = self.notdeathmatch;
        }

        for i in 0..6 {
            // gray numbers for the weapons not owned, yellow for those
            // that are
            let names = |owned: i32| {
                if owned == 0 {
                    format!("STGNUM{}", i + 2)
                } else {
                    format!("STYSNUM{}", i + 2)
                }
            };
            let x = ST_ARMSX + (i as i32 % 3) * ST_ARMSXSPACE;
            let y = ST_ARMSY + (i as i32 / 3) * ST_ARMSYSPACE;
            let mut old = self.arms_old[i];
            let owned = plyr.weaponowned[i + 1] as i32;
            self.update_mult_icon(
                wad,
                screen,
                x,
                y,
                &names,
                &mut old,
                owned,
                self.armson,
                refresh,
            )?;
            self.arms_old[i] = old;
        }

        let mut old = self.faces_old;
        let on = self.statusbaron;
        let index = self.faceindex;
        self.update_mult_icon(
            wad, screen, ST_FACESX, ST_FACESY, &face_name, &mut old, index, on, refresh,
        )?;
        self.faces_old = old;

        for i in 0..3 {
            let names = |key: i32| format!("STKEYS{key}");
            let mut old = self.keyboxes_old[i];
            let key = self.keyboxes[i];
            self.update_mult_icon(
                wad, screen, ST_KEYX, ST_KEYY[i], &names, &mut old, key, on, refresh,
            )?;
            self.keyboxes_old[i] = old;
        }

        if self.fragson {
            let frags = self.fragscount;
            self.draw_num(
                wad,
                screen,
                "STTNUM",
                ST_FRAGSX,
                ST_FRAGSY,
                ST_FRAGSWIDTH,
                frags,
            )?;
        }
        Ok(())
    }

    /// `ST_Drawer`: draws the bar over the bottom of the screen.
    /// `fullscreen` says that the view fills the screen, `refresh`
    /// that all of the bar is to be drawn, not only what changed.
    pub fn drawer(
        &mut self,
        wad: &Wad,
        plyr: &Player,
        screen: &mut [u8],
        fullscreen: bool,
        refresh: bool,
        automapactive: bool,
    ) -> Result<(), WadError> {
        self.statusbaron = !fullscreen || automapactive;
        self.firsttime = self.firsttime || refresh;

        // Do red-/gold-shifts from damage/items
        self.do_palette_stuff(plyr);

        if self.firsttime {
            // If just after ST_Start(), refresh all
            self.firsttime = false;

            // draw status bar background to off-screen buff
            self.refresh_background(wad, screen)?;

            // and refresh all widgets
            self.draw_widgets(wad, plyr, screen, true)
        } else {
            // Otherwise, update as little as possible
            self.draw_widgets(wad, plyr, screen, false)
        }
    }

    /// `ST_Start`: called when the player it shows is put in a level.
    pub fn start(&mut self, world: &World) {
        if !self.stopped {
            // ST_Stop
            self.palette = 0;
            self.set_palette = Some(0);
        }

        self.mode = world.settings.mode;
        self.deathmatch = world.settings.deathmatch != 0;
        self.netgame = world.settings.netgame;
        self.consoleplayer = world.settings.consoleplayer;
        let plyr = &world.players[self.consoleplayer];

        // ST_initData
        self.firsttime = true;

        self.clock = 0;

        self.statusbaron = true;

        self.faceindex = 0;
        self.st_palette = -1;

        self.oldhealth = -1;

        self.oldweaponsowned = plyr.weaponowned;

        self.keyboxes = [-1; 3];

        // ST_createWidgets
        self.ready = Ready::Ammo(WEAPONINFO[plyr.readyweapon].ammo);
        self.arms_old = [-1; 6];
        self.faces_old = -1;
        self.keyboxes_old = [-1; 3];
        self.armsbg_old = false;

        self.stopped = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn type_code(seq: &mut CheatSeq, keys: &str) -> Vec<bool> {
        keys.bytes().map(|key| seq.check(key)).collect()
    }

    #[test]
    fn a_cheat_code_is_known_when_its_last_key_comes() {
        let bar = StatusBar::new(GameMode::Shareware);
        let mut god = bar.cheat_god.clone();
        assert_eq!(
            type_code(&mut god, "iddqd"),
            [false, false, false, false, true]
        );
        // A wrong key starts it over, and that key is lost.
        assert_eq!(
            type_code(&mut god, "idiiddqd"),
            [false, false, false, false, false, false, false, true]
        );
    }

    #[test]
    fn a_cheat_code_keeps_the_keys_after_it() {
        let bar = StatusBar::new(GameMode::Shareware);
        let mut clev = bar.cheat_clev.clone();
        let hits = type_code(&mut clev, "idclev17");
        assert_eq!(hits.iter().filter(|&&hit| hit).count(), 1);
        assert!(hits[7]);
        assert_eq!(clev.param(), b"17");
        // The keys are wiped for the next time.
        assert!(type_code(&mut clev, "idclev23")[7]);
        assert_eq!(clev.param(), b"23");
    }

    #[test]
    fn a_key_that_breaks_off_a_code_does_not_start_the_next() {
        let bar = StatusBar::new(GameMode::Shareware);
        let mut mus = bar.cheat_mus.clone();
        // The "i" left over from before swallows the first of these.
        assert!(!type_code(&mut mus, "iidmus13").contains(&true));
        assert!(type_code(&mut mus, "idmus13")[6]);
        assert_eq!(mus.param(), b"13");
    }

    #[test]
    fn faces_have_their_pictures() {
        assert_eq!(face_name(0), "STFST00");
        assert_eq!(face_name(ST_FACESTRIDE + 2), "STFST12");
        assert_eq!(face_name(2 * ST_FACESTRIDE + ST_TURNOFFSET), "STFTR20");
        assert_eq!(face_name(4 * ST_FACESTRIDE + ST_RAMPAGEOFFSET), "STFKILL4");
        assert_eq!(face_name(ST_GODFACE), "STFGOD0");
        assert_eq!(face_name(ST_DEADFACE), "STFDEAD0");
    }
}
