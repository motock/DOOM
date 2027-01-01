//! Switches and using lines, after `p_switch.c`.

use super::ceiling::CeilingKind;
use super::doors::DoorKind;
use super::floor::{FloorKind, StairKind};
use super::plats::PlatKind;
use super::sound::Origin;
use super::spec::Exit;
use super::thinker::ThinkerId;
use super::{GameMode, World};
use crate::info::{SFX_SWTCHN, SFX_SWTCHX};
use crate::level::ML_SECRET;
use crate::rdata::PictureLookup;
use crate::wad::{lump_name, WadError};

/// 4 players, 4 buttons each at once, max.
pub const MAXBUTTONS: usize = 16;

/// 1 second, in ticks.
const BUTTONTIME: i32 = 35;

/// The pairs of textures of a switch, off and on, and the first
/// version of the game that has them: shareware, registered, or DOOM
/// II.
const ALPH_SWITCH_LIST: [(&str, &str, i32); 40] = [
    // Doom shareware episode 1 switches
    ("SW1BRCOM", "SW2BRCOM", 1),
    ("SW1BRN1", "SW2BRN1", 1),
    ("SW1BRN2", "SW2BRN2", 1),
    ("SW1BRNGN", "SW2BRNGN", 1),
    ("SW1BROWN", "SW2BROWN", 1),
    ("SW1COMM", "SW2COMM", 1),
    ("SW1COMP", "SW2COMP", 1),
    ("SW1DIRT", "SW2DIRT", 1),
    ("SW1EXIT", "SW2EXIT", 1),
    ("SW1GRAY", "SW2GRAY", 1),
    ("SW1GRAY1", "SW2GRAY1", 1),
    ("SW1METAL", "SW2METAL", 1),
    ("SW1PIPE", "SW2PIPE", 1),
    ("SW1SLAD", "SW2SLAD", 1),
    ("SW1STARG", "SW2STARG", 1),
    ("SW1STON1", "SW2STON1", 1),
    ("SW1STON2", "SW2STON2", 1),
    ("SW1STONE", "SW2STONE", 1),
    ("SW1STRTN", "SW2STRTN", 1),
    // Doom registered episodes 2&3 switches
    ("SW1BLUE", "SW2BLUE", 2),
    ("SW1CMT", "SW2CMT", 2),
    ("SW1GARG", "SW2GARG", 2),
    ("SW1GSTON", "SW2GSTON", 2),
    ("SW1HOT", "SW2HOT", 2),
    ("SW1LION", "SW2LION", 2),
    ("SW1SATYR", "SW2SATYR", 2),
    ("SW1SKIN", "SW2SKIN", 2),
    ("SW1VINE", "SW2VINE", 2),
    ("SW1WOOD", "SW2WOOD", 2),
    // Doom II switches
    ("SW1PANEL", "SW2PANEL", 3),
    ("SW1ROCK", "SW2ROCK", 3),
    ("SW1MET2", "SW2MET2", 3),
    ("SW1WDMET", "SW2WDMET", 3),
    ("SW1BRIK", "SW2BRIK", 3),
    ("SW1MOD1", "SW2MOD1", 3),
    ("SW1ZIM", "SW2ZIM", 3),
    ("SW1STON6", "SW2STON6", 3),
    ("SW1TEK", "SW2TEK", 3),
    ("SW1MARB", "SW2MARB", 3),
    ("SW1SKULL", "SW2SKULL", 3),
];

/// Which texture of a side a switch is on.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum ButtonWhere {
    #[default]
    Top,
    Middle,
    Bottom,
}

/// A switch that will pop back out.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub struct Button {
    pub line: usize,
    pub place: ButtonWhere,
    pub btexture: i16,
    pub btimer: i32,
    /// The sector whose middle the button's sound comes from
    /// (`soundorg`).
    pub soundorg: Option<usize>,
}

/// `P_InitSwitchList`: only called at game initialization. Gives the
/// texture numbers of the switches of this version of the game, off
/// and on in turn.
pub fn init_switch_list(
    pictures: &impl PictureLookup,
    mode: GameMode,
) -> Result<Vec<i16>, WadError> {
    // The original counts the retail game with the shareware one
    // here, and so leaves out the switches of its later episodes.
    let episode = match mode {
        GameMode::Registered => 2,
        GameMode::Commercial => 3,
        _ => 1,
    };

    let mut list = Vec::new();
    for (name1, name2, first) in ALPH_SWITCH_LIST {
        if first <= episode {
            list.push(pictures.texture_num_for_name(&lump_name(name1))? as i16);
            list.push(pictures.texture_num_for_name(&lump_name(name2))? as i16);
        }
    }
    Ok(list)
}

impl World {
    /// `P_StartButton`: start a button counting down till it turns
    /// off.
    fn start_button(&mut self, line: usize, place: ButtonWhere, texture: i16, time: i32) {
        // See if button is already pressed
        if self
            .buttonlist
            .iter()
            .any(|button| button.btimer != 0 && button.line == line)
        {
            return;
        }

        let soundorg = self.level.lines[line].frontsector;
        match self.buttonlist.iter_mut().find(|button| button.btimer == 0) {
            Some(button) => {
                *button = Button {
                    line,
                    place,
                    btexture: texture,
                    btimer: time,
                    soundorg,
                }
            }
            None => panic!("P_StartButton: no button slots left!"),
        }
    }

    /// `P_ChangeSwitchTexture`: function that changes wall texture.
    /// Tell it if switch is ok to use again (1=yes, it's a button).
    pub(super) fn change_switch_texture(&mut self, line: usize, use_again: bool) {
        if !use_again {
            self.level.lines[line].special = 0;
        }

        let side = self.level.lines[line].sidenum[0] as usize;
        let (top, mid, bot) = {
            let s = &self.level.sides[side];
            (s.toptexture, s.midtexture, s.bottomtexture)
        };

        let mut sound = SFX_SWTCHN;

        // EXIT SWITCH?
        if self.level.lines[line].special == 11 {
            sound = SFX_SWTCHX;
        }

        // The sound comes from wherever the first button in the list
        // is, or from nowhere when that one is not pressed: the
        // original names the list where it means the line.
        let origin = match self.buttonlist[0].soundorg {
            Some(sector) => Origin::Sector(sector),
            None => Origin::None,
        };

        for i in 0..self.switchlist.len() {
            let texture = self.switchlist[i];
            let other = self.switchlist[i ^ 1];

            let place = if texture == top {
                self.level.sides[side].toptexture = other;
                ButtonWhere::Top
            } else if texture == mid {
                self.level.sides[side].midtexture = other;
                ButtonWhere::Middle
            } else if texture == bot {
                self.level.sides[side].bottomtexture = other;
                ButtonWhere::Bottom
            } else {
                continue;
            };
            self.start_sound(origin, sound);

            if use_again {
                self.start_button(line, place, texture, BUTTONTIME);
            }
            return;
        }
    }

    /// `P_UseSpecialLine`: called when a thing uses a special line.
    /// Only the front sides of lines are usable.
    pub(super) fn use_special_line(&mut self, thing: ThinkerId, line: usize, side: i32) -> bool {
        let special = self.level.lines[line].special;

        // Err...
        // Use the back sides of VERY SPECIAL lines...
        // 124: Sliding door open&close, UNUSED?
        if side != 0 && special != 124 {
            return false;
        }

        // Switches that other things can activate.
        if self.thinkers.mobj(thing).player.is_none() {
            // never open secret doors
            if self.level.lines[line].flags & ML_SECRET != 0 {
                return false;
            }

            match special {
                // MANUAL DOOR RAISE, MANUAL BLUE, MANUAL RED, MANUAL
                // YELLOW
                1 | 32 | 33 | 34 => {}
                _ => return false,
            }
        }

        // do something
        let (done, again) = match special {
            // MANUALS
            // Vertical Door, Blue/Yellow/Red Door/Locked, Manual door
            // open, Blue/Red/Yellow locked door open, Blazing door
            // raise, Blazing door open
            1 | 26 | 27 | 28 | 31 | 32 | 33 | 34 | 117 | 118 => {
                self.ev_vertical_door(line, thing);
                (false, false)
            }

            // SWITCHES
            // Build Stairs
            7 => (self.ev_build_stairs(line, StairKind::Build8), false),
            // Change Donut
            9 => (self.ev_do_donut(line), false),
            11 => {
                // Exit level
                self.change_switch_texture(line, false);
                self.exit_level(Exit::Normal);
                (false, false)
            }
            // Raise Floor 32 and change texture
            14 => (self.ev_do_plat(line, PlatKind::RaiseAndChange, 32), false),
            // Raise Floor 24 and change texture
            15 => (self.ev_do_plat(line, PlatKind::RaiseAndChange, 24), false),
            // Raise Floor to next highest floor
            18 => (
                self.ev_do_floor(line, FloorKind::RaiseFloorToNearest),
                false,
            ),
            // Raise Plat next highest floor and change texture
            20 => (
                self.ev_do_plat(line, PlatKind::RaiseToNearestAndChange, 0),
                false,
            ),
            // PlatDownWaitUpStay
            21 => (self.ev_do_plat(line, PlatKind::DownWaitUpStay, 0), false),
            // Lower Floor to Lowest
            23 => (self.ev_do_floor(line, FloorKind::LowerFloorToLowest), false),
            // Raise Door
            29 => (self.ev_do_door(line, DoorKind::Normal), false),
            // Lower Ceiling to Floor
            41 => (self.ev_do_ceiling(line, CeilingKind::LowerToFloor), false),
            // Turbo Lower Floor
            71 => (self.ev_do_floor(line, FloorKind::TurboLower), false),
            // Ceiling Crush And Raise
            49 => (self.ev_do_ceiling(line, CeilingKind::CrushAndRaise), false),
            // Close Door
            50 => (self.ev_do_door(line, DoorKind::Close), false),
            51 => {
                // Secret EXIT
                self.change_switch_texture(line, false);
                self.exit_level(Exit::Secret);
                (false, false)
            }
            // Raise Floor Crush
            55 => (self.ev_do_floor(line, FloorKind::RaiseFloorCrush), false),
            // Raise Floor
            101 => (self.ev_do_floor(line, FloorKind::RaiseFloor), false),
            // Lower Floor to Surrounding floor height
            102 => (self.ev_do_floor(line, FloorKind::LowerFloor), false),
            // Open Door
            103 => (self.ev_do_door(line, DoorKind::Open), false),
            // Blazing Door Raise (faster than TURBO!)
            111 => (self.ev_do_door(line, DoorKind::BlazeRaise), false),
            // Blazing Door Open (faster than TURBO!)
            112 => (self.ev_do_door(line, DoorKind::BlazeOpen), false),
            // Blazing Door Close (faster than TURBO!)
            113 => (self.ev_do_door(line, DoorKind::BlazeClose), false),
            // Blazing PlatDownWaitUpStay
            122 => (self.ev_do_plat(line, PlatKind::BlazeDWUS, 0), false),
            // BuildStairs Turbo 16
            127 => (self.ev_build_stairs(line, StairKind::Turbo16), false),
            // Raise Floor Turbo
            131 => (self.ev_do_floor(line, FloorKind::RaiseFloorTurbo), false),
            // BlzOpenDoor BLUE, RED, YELLOW
            133 | 135 | 137 => (
                self.ev_do_locked_door(line, DoorKind::BlazeOpen, thing),
                false,
            ),
            // Raise Floor 512
            140 => (self.ev_do_floor(line, FloorKind::RaiseFloor512), false),

            // BUTTONS
            // Close Door
            42 => (self.ev_do_door(line, DoorKind::Close), true),
            // Lower Ceiling to Floor
            43 => (self.ev_do_ceiling(line, CeilingKind::LowerToFloor), true),
            // Lower Floor to Surrounding floor height
            45 => (self.ev_do_floor(line, FloorKind::LowerFloor), true),
            // Lower Floor to Lowest
            60 => (self.ev_do_floor(line, FloorKind::LowerFloorToLowest), true),
            // Open Door
            61 => (self.ev_do_door(line, DoorKind::Open), true),
            // PlatDownWaitUpStay
            62 => (self.ev_do_plat(line, PlatKind::DownWaitUpStay, 1), true),
            // Raise Door
            63 => (self.ev_do_door(line, DoorKind::Normal), true),
            // Raise Floor to ceiling
            64 => (self.ev_do_floor(line, FloorKind::RaiseFloor), true),
            // Raise Floor 24 and change texture
            66 => (self.ev_do_plat(line, PlatKind::RaiseAndChange, 24), true),
            // Raise Floor 32 and change texture
            67 => (self.ev_do_plat(line, PlatKind::RaiseAndChange, 32), true),
            // Raise Floor Crush
            65 => (self.ev_do_floor(line, FloorKind::RaiseFloorCrush), true),
            // Raise Plat to next highest floor and change texture
            68 => (
                self.ev_do_plat(line, PlatKind::RaiseToNearestAndChange, 0),
                true,
            ),
            // Raise Floor to next highest floor
            69 => (self.ev_do_floor(line, FloorKind::RaiseFloorToNearest), true),
            // Turbo Lower Floor
            70 => (self.ev_do_floor(line, FloorKind::TurboLower), true),
            // Blazing Door Raise (faster than TURBO!)
            114 => (self.ev_do_door(line, DoorKind::BlazeRaise), true),
            // Blazing Door Open (faster than TURBO!)
            115 => (self.ev_do_door(line, DoorKind::BlazeOpen), true),
            // Blazing Door Close (faster than TURBO!)
            116 => (self.ev_do_door(line, DoorKind::BlazeClose), true),
            // Blazing PlatDownWaitUpStay
            123 => (self.ev_do_plat(line, PlatKind::BlazeDWUS, 0), true),
            // Raise Floor Turbo
            132 => (self.ev_do_floor(line, FloorKind::RaiseFloorTurbo), true),
            // BlzOpenDoor BLUE, RED, YELLOW
            99 | 134 | 136 => (
                self.ev_do_locked_door(line, DoorKind::BlazeOpen, thing),
                true,
            ),
            138 => {
                // Light Turn On
                self.ev_light_turn_on(line, 255);
                (true, true)
            }
            139 => {
                // Light Turn Off
                self.ev_light_turn_on(line, 35);
                (true, true)
            }
            _ => (false, false),
        };

        if done {
            self.change_switch_texture(line, again);
        }

        true
    }
}
