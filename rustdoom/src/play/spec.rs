//! What sectors and lines do, after `p_spec.c`: the helpers that look
//! at the sectors around one, the specials a level starts with,
//! walking over a trigger, floors that hurt.

use super::ceiling::CeilingKind;
use super::doors::DoorKind;
use super::floor::{FloorKind, StairKind};
use super::lights::{FASTDARK, SLOWDARK};
use super::plats::PlatKind;
use super::player::{CF_GODMODE, PW_IRONFEET};
use super::sound::Origin;
use super::switch::{ButtonWhere, MAXBUTTONS};
use super::thinker::ThinkerId;
use super::World;
use crate::fixed::{Fixed, FRACUNIT};
use crate::info::*;
use crate::level::ML_TWOSIDED;
use crate::wad::WadError;

/// What came of moving a floor or a ceiling.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum MoveResult {
    Ok,
    Crushed,
    PastDest,
}

/// How a level was left.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Exit {
    Normal,
    Secret,
}

const MAX_ADJOINING_SECTORS: usize = 20;

impl World {
    //
    // UTILITIES
    //

    /// `getNextSector`: return sector_t * of sector next to current.
    /// NULL if not two-sided line
    pub(super) fn get_next_sector(&self, line: usize, sec: usize) -> Option<usize> {
        let line = &self.level.lines[line];
        if line.flags & ML_TWOSIDED == 0 {
            return None;
        }

        if line.frontsector == Some(sec) {
            return line.backsector;
        }

        line.frontsector
    }

    /// The sectors on the other side of each two sided line of a
    /// sector, in the order of its lines.
    fn neighbours(&self, sec: usize) -> impl Iterator<Item = &crate::level::Sector> + '_ {
        self.level.sectors[sec]
            .lines
            .iter()
            .filter_map(move |&line| self.get_next_sector(line, sec))
            .map(|other| &self.level.sectors[other])
    }

    /// `P_FindLowestFloorSurrounding`: FIND LOWEST FLOOR HEIGHT IN
    /// SURROUNDING SECTORS
    pub(super) fn find_lowest_floor_surrounding(&self, sec: usize) -> Fixed {
        self.neighbours(sec)
            .fold(self.level.sectors[sec].floorheight, |floor, other| {
                floor.min(other.floorheight)
            })
    }

    /// `P_FindHighestFloorSurrounding`: FIND HIGHEST FLOOR HEIGHT IN
    /// SURROUNDING SECTORS
    pub(super) fn find_highest_floor_surrounding(&self, sec: usize) -> Fixed {
        self.neighbours(sec)
            .fold(Fixed::from_int(-500), |floor, other| {
                floor.max(other.floorheight)
            })
    }

    /// `P_FindNextHighestFloor`: FIND NEXT HIGHEST FLOOR IN
    /// SURROUNDING SECTORS. Note: this should be doable w/o a fixed
    /// array.
    pub(super) fn find_next_highest_floor(&self, sec: usize, currentheight: Fixed) -> Fixed {
        // 20 adjoining sectors max!
        self.neighbours(sec)
            .map(|other| other.floorheight)
            .filter(|&height| height > currentheight)
            .take(MAX_ADJOINING_SECTORS)
            .min()
            .unwrap_or(currentheight)
    }

    /// `P_FindLowestCeilingSurrounding`: FIND LOWEST CEILING IN THE
    /// SURROUNDING SECTORS
    pub(super) fn find_lowest_ceiling_surrounding(&self, sec: usize) -> Fixed {
        self.neighbours(sec)
            .fold(Fixed::MAX, |height, other| height.min(other.ceilingheight))
    }

    /// `P_FindHighestCeilingSurrounding`: FIND HIGHEST CEILING IN THE
    /// SURROUNDING SECTORS
    pub(super) fn find_highest_ceiling_surrounding(&self, sec: usize) -> Fixed {
        self.neighbours(sec)
            .fold(Fixed::ZERO, |height, other| height.max(other.ceilingheight))
    }

    /// `P_FindSectorFromLineTag`: RETURN NEXT SECTOR # THAT LINE TAG
    /// REFERS TO
    pub(super) fn find_sector_from_line_tag(&self, line: usize, start: i32) -> i32 {
        let tag = self.level.lines[line].tag;
        for i in (start + 1).max(0) as usize..self.level.sectors.len() {
            if self.level.sectors[i].tag == tag {
                return i as i32;
            }
        }
        -1
    }

    /// `P_FindMinSurroundingLight`: find minimum light from an
    /// adjacent sector
    pub(super) fn find_min_surrounding_light(&self, sector: usize, max: i32) -> i32 {
        self.neighbours(sector)
            .fold(max, |min, check| min.min(check.lightlevel as i32))
    }

    /// `G_ExitLevel` and `G_SecretExitLevel`: the level is over when
    /// this tic is.
    pub fn exit_level(&mut self, exit: Exit) {
        self.exit = Some(exit);
    }

    //
    // EVENTS
    // Events are operations triggered by using, crossing,
    // or shooting special lines, or by timed thinkers.
    //

    /// `P_CrossSpecialLine` - TRIGGER: called every time a thing
    /// origin is about to cross a line with a non 0 special.
    pub(super) fn cross_special_line(&mut self, line: usize, side: i32, thing: ThinkerId) {
        let special = self.level.lines[line].special;
        let (kind, is_player) = {
            let t = self.thinkers.mobj(thing);
            (t.kind, t.player.is_some())
        };

        //	Triggers that other things can activate
        if !is_player {
            // Things that should NOT trigger specials...
            if let MT_ROCKET | MT_PLASMA | MT_BFG | MT_TROOPSHOT | MT_HEADSHOT | MT_BRUISERSHOT =
                kind
            {
                return;
            }

            match special {
                // TELEPORT TRIGGER, TELEPORT RETRIGGER, TELEPORT
                // MONSTERONLY TRIGGER, TELEPORT MONSTERONLY RETRIGGER,
                // RAISE DOOR, PLAT DOWN-WAIT-UP-STAY TRIGGER, PLAT
                // DOWN-WAIT-UP-STAY RETRIGGER
                39 | 97 | 125 | 126 | 4 | 10 | 88 => {}
                _ => return,
            }
        }

        // Note: could use some const's here.
        // TRIGGERS. All from here to RETRIGGERS clear the special.
        let mut clear = true;
        match special {
            // Open Door
            2 => _ = self.ev_do_door(line, DoorKind::Open),
            // Close Door
            3 => _ = self.ev_do_door(line, DoorKind::Close),
            // Raise Door
            4 => _ = self.ev_do_door(line, DoorKind::Normal),
            // Raise Floor
            5 => _ = self.ev_do_floor(line, FloorKind::RaiseFloor),
            // Fast Ceiling Crush & Raise
            6 => _ = self.ev_do_ceiling(line, CeilingKind::FastCrushAndRaise),
            // Build Stairs
            8 => _ = self.ev_build_stairs(line, StairKind::Build8),
            // PlatDownWaitUp
            10 => _ = self.ev_do_plat(line, PlatKind::DownWaitUpStay, 0),
            // Light Turn On - brightest near
            12 => self.ev_light_turn_on(line, 0),
            // Light Turn On 255
            13 => self.ev_light_turn_on(line, 255),
            // Close Door 30
            16 => _ = self.ev_do_door(line, DoorKind::Close30ThenOpen),
            // Start Light Strobing
            17 => self.ev_start_light_strobing(line),
            // Lower Floor
            19 => _ = self.ev_do_floor(line, FloorKind::LowerFloor),
            // Raise floor to nearest height and change texture
            22 => _ = self.ev_do_plat(line, PlatKind::RaiseToNearestAndChange, 0),
            // Ceiling Crush and Raise
            25 => _ = self.ev_do_ceiling(line, CeilingKind::CrushAndRaise),
            // Raise floor to shortest texture height on either side of
            // lines.
            30 => _ = self.ev_do_floor(line, FloorKind::RaiseToTexture),
            // Lights Very Dark
            35 => self.ev_light_turn_on(line, 35),
            // Lower Floor (TURBO)
            36 => _ = self.ev_do_floor(line, FloorKind::TurboLower),
            // LowerAndChange
            37 => _ = self.ev_do_floor(line, FloorKind::LowerAndChange),
            // Lower Floor To Lowest
            38 => _ = self.ev_do_floor(line, FloorKind::LowerFloorToLowest),
            // TELEPORT!
            39 => _ = self.ev_teleport(line, side, thing),
            // RaiseCeilingLowerFloor
            40 => {
                self.ev_do_ceiling(line, CeilingKind::RaiseToHighest);
                self.ev_do_floor(line, FloorKind::LowerFloorToLowest);
            }
            // Ceiling Crush
            44 => _ = self.ev_do_ceiling(line, CeilingKind::LowerAndCrush),
            // EXIT!
            52 => {
                self.exit_level(Exit::Normal);
                clear = false;
            }
            // Perpetual Platform Raise
            53 => _ = self.ev_do_plat(line, PlatKind::PerpetualRaise, 0),
            // Platform Stop
            54 => self.ev_stop_plat(line),
            // Raise Floor Crush
            56 => _ = self.ev_do_floor(line, FloorKind::RaiseFloorCrush),
            // Ceiling Crush Stop
            57 => _ = self.ev_ceiling_crush_stop(line),
            // Raise Floor 24
            58 => _ = self.ev_do_floor(line, FloorKind::RaiseFloor24),
            // Raise Floor 24 And Change
            59 => _ = self.ev_do_floor(line, FloorKind::RaiseFloor24AndChange),
            // Turn lights off in sector(tag)
            104 => self.ev_turn_tag_lights_off(line),
            // Blazing Door Raise (faster than TURBO!)
            108 => _ = self.ev_do_door(line, DoorKind::BlazeRaise),
            // Blazing Door Open (faster than TURBO!)
            109 => _ = self.ev_do_door(line, DoorKind::BlazeOpen),
            // Build Stairs Turbo 16
            100 => _ = self.ev_build_stairs(line, StairKind::Turbo16),
            // Blazing Door Close (faster than TURBO!)
            110 => _ = self.ev_do_door(line, DoorKind::BlazeClose),
            // Raise floor to nearest surr. floor
            119 => _ = self.ev_do_floor(line, FloorKind::RaiseFloorToNearest),
            // Blazing PlatDownWaitUpStay
            121 => _ = self.ev_do_plat(line, PlatKind::BlazeDWUS, 0),
            // Secret EXIT
            124 => {
                self.exit_level(Exit::Secret);
                clear = false;
            }
            // TELEPORT MonsterONLY
            125 => {
                if is_player {
                    clear = false;
                } else {
                    self.ev_teleport(line, side, thing);
                }
            }
            // Raise Floor Turbo
            130 => _ = self.ev_do_floor(line, FloorKind::RaiseFloorTurbo),
            // Silent Ceiling Crush & Raise
            141 => _ = self.ev_do_ceiling(line, CeilingKind::SilentCrushAndRaise),

            // RETRIGGERS.  All from here till end.
            _ => {
                clear = false;
                match special {
                    // Ceiling Crush
                    72 => _ = self.ev_do_ceiling(line, CeilingKind::LowerAndCrush),
                    // Ceiling Crush and Raise
                    73 => _ = self.ev_do_ceiling(line, CeilingKind::CrushAndRaise),
                    // Ceiling Crush Stop
                    74 => _ = self.ev_ceiling_crush_stop(line),
                    // Close Door
                    75 => _ = self.ev_do_door(line, DoorKind::Close),
                    // Close Door 30
                    76 => _ = self.ev_do_door(line, DoorKind::Close30ThenOpen),
                    // Fast Ceiling Crush & Raise
                    77 => _ = self.ev_do_ceiling(line, CeilingKind::FastCrushAndRaise),
                    // Lights Very Dark
                    79 => self.ev_light_turn_on(line, 35),
                    // Light Turn On - brightest near
                    80 => self.ev_light_turn_on(line, 0),
                    // Light Turn On 255
                    81 => self.ev_light_turn_on(line, 255),
                    // Lower Floor To Lowest
                    82 => _ = self.ev_do_floor(line, FloorKind::LowerFloorToLowest),
                    // Lower Floor
                    83 => _ = self.ev_do_floor(line, FloorKind::LowerFloor),
                    // LowerAndChange
                    84 => _ = self.ev_do_floor(line, FloorKind::LowerAndChange),
                    // Open Door
                    86 => _ = self.ev_do_door(line, DoorKind::Open),
                    // Perpetual Platform Raise
                    87 => _ = self.ev_do_plat(line, PlatKind::PerpetualRaise, 0),
                    // PlatDownWaitUp
                    88 => _ = self.ev_do_plat(line, PlatKind::DownWaitUpStay, 0),
                    // Platform Stop
                    89 => self.ev_stop_plat(line),
                    // Raise Door
                    90 => _ = self.ev_do_door(line, DoorKind::Normal),
                    // Raise Floor
                    91 => _ = self.ev_do_floor(line, FloorKind::RaiseFloor),
                    // Raise Floor 24
                    92 => _ = self.ev_do_floor(line, FloorKind::RaiseFloor24),
                    // Raise Floor 24 And Change
                    93 => _ = self.ev_do_floor(line, FloorKind::RaiseFloor24AndChange),
                    // Raise Floor Crush
                    94 => _ = self.ev_do_floor(line, FloorKind::RaiseFloorCrush),
                    // Raise floor to nearest height and change texture.
                    95 => _ = self.ev_do_plat(line, PlatKind::RaiseToNearestAndChange, 0),
                    // Raise floor to shortest texture height on either
                    // side of lines.
                    96 => _ = self.ev_do_floor(line, FloorKind::RaiseToTexture),
                    // TELEPORT!
                    97 => _ = self.ev_teleport(line, side, thing),
                    // Lower Floor (TURBO)
                    98 => _ = self.ev_do_floor(line, FloorKind::TurboLower),
                    // Blazing Door Raise (faster than TURBO!)
                    105 => _ = self.ev_do_door(line, DoorKind::BlazeRaise),
                    // Blazing Door Open (faster than TURBO!)
                    106 => _ = self.ev_do_door(line, DoorKind::BlazeOpen),
                    // Blazing Door Close (faster than TURBO!)
                    107 => _ = self.ev_do_door(line, DoorKind::BlazeClose),
                    // Blazing PlatDownWaitUpStay.
                    120 => _ = self.ev_do_plat(line, PlatKind::BlazeDWUS, 0),
                    // TELEPORT MonsterONLY.
                    126 => {
                        if !is_player {
                            self.ev_teleport(line, side, thing);
                        }
                    }
                    // Raise To Nearest Floor
                    128 => _ = self.ev_do_floor(line, FloorKind::RaiseFloorToNearest),
                    // Raise Floor Turbo
                    129 => _ = self.ev_do_floor(line, FloorKind::RaiseFloorTurbo),
                    _ => {}
                }
            }
        }

        if clear {
            self.level.lines[line].special = 0;
        }
    }

    /// `P_ShootSpecialLine` - IMPACT SPECIALS: called when a thing
    /// shoots a special line.
    pub(super) fn shoot_special_line(&mut self, thing: ThinkerId, line: usize) {
        let special = self.level.lines[line].special;

        //	Impacts that other things can activate.
        // 46: OPEN DOOR IMPACT
        if self.thinkers.mobj(thing).player.is_none() && special != 46 {
            return;
        }

        match special {
            24 => {
                // RAISE FLOOR
                self.ev_do_floor(line, FloorKind::RaiseFloor);
                self.change_switch_texture(line, false);
            }
            46 => {
                // OPEN DOOR
                self.ev_do_door(line, DoorKind::Open);
                self.change_switch_texture(line, true);
            }
            47 => {
                // RAISE FLOOR NEAR AND CHANGE
                self.ev_do_plat(line, PlatKind::RaiseToNearestAndChange, 0);
                self.change_switch_texture(line, false);
            }
            _ => {}
        }
    }

    /// `P_PlayerInSpecialSector`: called every tic frame that the
    /// player origin is in a special sector
    pub(super) fn player_in_special_sector(&mut self, player: usize) {
        let mo = self.players[player].mo.expect("a player has a body");
        let (z, sector) = {
            let m = self.thinkers.mobj(mo);
            (m.z, self.level.subsectors[m.subsector].sector)
        };

        // Falling, not all the way down yet?
        if z != self.level.sectors[sector].floorheight {
            return;
        }

        let suit = self.players[player].powers[PW_IRONFEET] != 0;
        let due = self.leveltime & 0x1f == 0;

        // Has hitten ground.
        match self.level.sectors[sector].special {
            5 => {
                // HELLSLIME DAMAGE
                if !suit && due {
                    self.damage_mobj(mo, None, None, 10);
                }
            }
            7 => {
                // NUKAGE DAMAGE
                if !suit && due {
                    self.damage_mobj(mo, None, None, 5);
                }
            }
            // SUPER HELLSLIME DAMAGE, STROBE HURT
            16 | 4 => {
                if (!suit || self.rng.p_random() < 5) && due {
                    self.damage_mobj(mo, None, None, 20);
                }
            }
            9 => {
                // SECRET SECTOR
                self.players[player].secretcount += 1;
                self.level.sectors[sector].special = 0;
            }
            11 => {
                // EXIT SUPER DAMAGE! (for E1M8 finale)
                self.players[player].cheats &= !CF_GODMODE;

                if due {
                    self.damage_mobj(mo, None, None, 20);
                }

                if self.players[player].health <= 10 {
                    self.exit_level(Exit::Normal);
                }
            }
            special => panic!("P_PlayerInSpecialSector: unknown special {special}"),
        }
    }

    /// `P_UpdateSpecials`: animate planes, scroll walls, etc.
    ///
    /// The animated pictures of walls and floors are left to the
    /// renderer, which they alone concern.
    pub(super) fn update_specials(&mut self) {
        //	ANIMATE LINE SPECIALS
        for i in 0..self.linespeciallist.len() {
            let line = &self.level.lines[self.linespeciallist[i]];
            if line.special == 48 {
                // EFFECT FIRSTCOL SCROLL +
                let side = line.sidenum[0] as usize;
                self.level.sides[side].textureoffset += FRACUNIT;
            }
        }

        //	DO BUTTONS
        for i in 0..MAXBUTTONS {
            let button = &mut self.buttonlist[i];
            if button.btimer == 0 {
                continue;
            }
            button.btimer -= 1;
            if button.btimer == 0 {
                let side = &mut self.level.sides[self.level.lines[button.line].sidenum[0] as usize];
                match button.place {
                    ButtonWhere::Top => side.toptexture = button.btexture,
                    ButtonWhere::Middle => side.midtexture = button.btexture,
                    ButtonWhere::Bottom => side.bottomtexture = button.btexture,
                }
                self.start_sound(Origin::Button(i), SFX_SWTCHN);
                let button = &mut self.buttonlist[i];
                *button = Default::default();
            }
        }
    }

    /// `P_SpawnSpecials`: after the map has been loaded, scan for
    /// specials that spawn thinkers
    ///
    /// A special that the game does not know is an error. The original
    /// says so when a player first stands in such a sector
    /// (`P_PlayerInSpecialSector`).
    pub(super) fn spawn_specials(&mut self) -> Result<(), WadError> {
        //	Init special SECTORs.
        for i in 0..self.level.sectors.len() {
            match self.level.sectors[i].special {
                // FLICKERING LIGHTS
                1 => self.spawn_light_flash(i),
                // STROBE FAST
                2 => self.spawn_strobe_flash(i, FASTDARK, false),
                // STROBE SLOW
                3 => self.spawn_strobe_flash(i, SLOWDARK, false),
                4 => {
                    // STROBE FAST/DEATH SLIME
                    self.spawn_strobe_flash(i, FASTDARK, false);
                    self.level.sectors[i].special = 4;
                }
                // GLOWING LIGHT
                8 => self.spawn_glowing_light(i),
                // SECRET SECTOR
                9 => self.totalsecret += 1,
                // DOOR CLOSE IN 30 SECONDS
                10 => self.spawn_door_close_in_30(i),
                // SYNC STROBE SLOW
                12 => self.spawn_strobe_flash(i, SLOWDARK, true),
                // SYNC STROBE FAST
                13 => self.spawn_strobe_flash(i, FASTDARK, true),
                // DOOR RAISE IN 5 MINUTES
                14 => self.spawn_door_raise_in_5_mins(i),
                17 => self.spawn_fire_flicker(i),
                // What the others do, they do to a player who stands
                // in the sector.
                0 | 5 | 7 | 11 | 16 => {}
                special => {
                    return Err(WadError::BadLump(format!(
                        "sector {i} has an unknown special {special}"
                    )))
                }
            }
        }

        //	Init line EFFECTs
        self.linespeciallist = (0..self.level.lines.len())
            .filter(|&i| self.level.lines[i].special == 48)
            .collect();
        Ok(())
    }
}
