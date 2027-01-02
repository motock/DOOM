//! Doors that go up and down, after `p_doors.c`.

use super::inter::{PD_BLUEK, PD_BLUEO, PD_REDK, PD_REDO, PD_YELLOWK, PD_YELLOWO};
use super::player::*;
use super::sound::Origin;
use super::spec::MoveResult;
use super::thinker::{Think, ThinkerId};
use super::World;
use crate::fixed::{Fixed, FRACUNIT};
use crate::info::{SFX_BDCLS, SFX_BDOPN, SFX_DORCLS, SFX_DOROPN, SFX_OOF};

pub const VDOORSPEED: Fixed = Fixed(FRACUNIT.0 * 2);
pub const VDOORWAIT: i32 = 150;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum DoorKind {
    Normal,
    Close30ThenOpen,
    Close,
    Open,
    RaiseIn5Mins,
    BlazeRaise,
    BlazeOpen,
    BlazeClose,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Door {
    pub kind: DoorKind,
    pub sector: usize,
    pub topheight: Fixed,
    pub speed: Fixed,
    /// 1 = up, 0 = waiting at top, -1 = down, 2 = waiting to go up
    pub direction: i32,
    /// tics to wait at the top
    pub topwait: i32,
    /// (keep in case a door going down is reset)
    /// when it reaches 0, start going down
    pub topcountdown: i32,
}

impl World {
    /// `T_VerticalDoor`
    pub(super) fn t_vertical_door(&mut self, id: ThinkerId, mut door: Door) {
        match door.direction {
            0 => {
                // WAITING
                door.topcountdown -= 1;
                if door.topcountdown == 0 {
                    match door.kind {
                        DoorKind::BlazeRaise => {
                            door.direction = -1; // time to go back down
                            self.sector_sound(door.sector, SFX_BDCLS);
                        }
                        DoorKind::Normal => {
                            door.direction = -1; // time to go back down
                            self.sector_sound(door.sector, SFX_DORCLS);
                        }
                        DoorKind::Close30ThenOpen => {
                            door.direction = 1;
                            self.sector_sound(door.sector, SFX_DOROPN);
                        }
                        _ => {}
                    }
                }
            }
            2 => {
                //  INITIAL WAIT
                door.topcountdown -= 1;
                if door.topcountdown == 0 && door.kind == DoorKind::RaiseIn5Mins {
                    door.direction = 1;
                    door.kind = DoorKind::Normal;
                    self.sector_sound(door.sector, SFX_DOROPN);
                }
            }
            -1 => {
                // DOWN
                let floor = self.level.sectors[door.sector].floorheight;
                let res = self.move_plane(door.sector, door.speed, floor, false, 1, door.direction);
                if res == MoveResult::PastDest {
                    match door.kind {
                        DoorKind::BlazeRaise | DoorKind::BlazeClose => {
                            self.level.sectors[door.sector].specialdata = None;
                            // unlink and free
                            self.thinkers.remove(id);
                            self.sector_sound(door.sector, SFX_BDCLS);
                        }
                        DoorKind::Normal | DoorKind::Close => {
                            self.level.sectors[door.sector].specialdata = None;
                            // unlink and free
                            self.thinkers.remove(id);
                        }
                        DoorKind::Close30ThenOpen => {
                            door.direction = 0;
                            door.topcountdown = 35 * 30;
                        }
                        _ => {}
                    }
                } else if res == MoveResult::Crushed {
                    match door.kind {
                        // DO NOT GO BACK UP!
                        DoorKind::BlazeClose | DoorKind::Close => {}
                        _ => {
                            door.direction = 1;
                            self.sector_sound(door.sector, SFX_DOROPN);
                        }
                    }
                }
            }
            1 => {
                // UP
                let res = self.move_plane(
                    door.sector,
                    door.speed,
                    door.topheight,
                    false,
                    1,
                    door.direction,
                );

                if res == MoveResult::PastDest {
                    match door.kind {
                        DoorKind::BlazeRaise | DoorKind::Normal => {
                            // wait at top
                            door.direction = 0;
                            door.topcountdown = door.topwait;
                        }
                        DoorKind::Close30ThenOpen | DoorKind::BlazeOpen | DoorKind::Open => {
                            self.level.sectors[door.sector].specialdata = None;
                            // unlink and free
                            self.thinkers.remove(id);
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        self.thinkers.set(id, Think::Door(door));
    }

    /// Whether the player has one of two keys.
    /// Whether the thing is a player with the card or the skull. A
    /// player without is told what is missing.
    fn has_key(
        &mut self,
        thing: ThinkerId,
        card: usize,
        skull: usize,
        message: &'static str,
    ) -> bool {
        match self.thinkers.mobj(thing).player {
            Some(p) => {
                let has = self.players[p].cards[card] || self.players[p].cards[skull];
                if !has {
                    self.players[p].message = Some(message);
                    self.start_sound(Origin::None, SFX_OOF);
                }
                has
            }
            None => false,
        }
    }

    /// `EV_DoLockedDoor`: move a locked door up/down
    pub(super) fn ev_do_locked_door(
        &mut self,
        line: usize,
        kind: DoorKind,
        thing: ThinkerId,
    ) -> bool {
        if self.thinkers.mobj(thing).player.is_none() {
            return false;
        }

        let open = match self.level.lines[line].special {
            // Blue Lock
            99 | 133 => self.has_key(thing, IT_BLUECARD, IT_BLUESKULL, PD_BLUEO),
            // Red Lock
            134 | 135 => self.has_key(thing, IT_REDCARD, IT_REDSKULL, PD_REDO),
            // Yellow Lock
            136 | 137 => self.has_key(thing, IT_YELLOWCARD, IT_YELLOWSKULL, PD_YELLOWO),
            _ => true,
        };
        if !open {
            return false;
        }

        self.ev_do_door(line, kind)
    }

    /// `EV_DoDoor`
    pub(super) fn ev_do_door(&mut self, line: usize, kind: DoorKind) -> bool {
        let mut secnum = -1;
        let mut rtn = false;

        loop {
            secnum = self.find_sector_from_line_tag(line, secnum);
            if secnum < 0 {
                break;
            }
            let sec = secnum as usize;
            if self.level.sectors[sec].specialdata.is_some() {
                continue;
            }

            // new door thinker
            rtn = true;
            let mut door = Door {
                kind,
                sector: sec,
                topheight: Fixed::ZERO,
                speed: VDOORSPEED,
                direction: 0,
                topwait: VDOORWAIT,
                topcountdown: 0,
            };

            let below_neighbours = self.find_lowest_ceiling_surrounding(sec) - Fixed::from_int(4);

            match kind {
                DoorKind::BlazeClose => {
                    door.topheight = below_neighbours;
                    door.direction = -1;
                    door.speed = Fixed(VDOORSPEED.0 * 4);
                    self.sector_sound(sec, SFX_BDCLS);
                }
                DoorKind::Close => {
                    door.topheight = below_neighbours;
                    door.direction = -1;
                    self.sector_sound(sec, SFX_DORCLS);
                }
                DoorKind::Close30ThenOpen => {
                    door.topheight = self.level.sectors[sec].ceilingheight;
                    door.direction = -1;
                    self.sector_sound(sec, SFX_DORCLS);
                }
                DoorKind::BlazeRaise | DoorKind::BlazeOpen => {
                    door.direction = 1;
                    door.topheight = below_neighbours;
                    door.speed = Fixed(VDOORSPEED.0 * 4);
                    if door.topheight != self.level.sectors[sec].ceilingheight {
                        self.sector_sound(sec, SFX_BDOPN);
                    }
                }
                DoorKind::Normal | DoorKind::Open => {
                    door.direction = 1;
                    door.topheight = below_neighbours;
                    if door.topheight != self.level.sectors[sec].ceilingheight {
                        self.sector_sound(sec, SFX_DOROPN);
                    }
                }
                DoorKind::RaiseIn5Mins => {}
            }

            let id = self.thinkers.add(Think::Door(door));
            self.level.sectors[sec].specialdata = Some(id);
        }
        rtn
    }

    /// `EV_VerticalDoor`: open a door manually, no tag value
    pub(super) fn ev_vertical_door(&mut self, line: usize, thing: ThinkerId) {
        let special = self.level.lines[line].special;
        let is_player = self.thinkers.mobj(thing).player.is_some();

        //	Check for locks
        let open = match special {
            // Blue Lock
            26 | 32 => self.has_key(thing, IT_BLUECARD, IT_BLUESKULL, PD_BLUEK),
            // Yellow Lock
            27 | 34 => self.has_key(thing, IT_YELLOWCARD, IT_YELLOWSKULL, PD_YELLOWK),
            // Red Lock
            28 | 33 => self.has_key(thing, IT_REDCARD, IT_REDSKULL, PD_REDK),
            _ => true,
        };
        if !open {
            return;
        }

        // if the sector has an active thinker, use it
        // (Behind a line with one side there is nothing to open. The
        // original takes what lies before its list of sides for one.)
        let Some(sec) = self.level.lines[line].backsector else {
            return;
        };

        if let Some(id) = self.level.sectors[sec].specialdata {
            if let 1 | 26 | 27 | 28 | 117 = special {
                // ONLY FOR "RAISE" DOORS, NOT "OPEN"s
                // The original takes whatever moves the sector for a
                // door; here anything else is left alone.
                if let Some(Think::Door(door)) = self.thinkers.get_mut(id) {
                    if door.direction == -1 {
                        // go back up
                        door.direction = 1;
                    } else {
                        if !is_player {
                            // JDC: bad guys never close doors
                            return;
                        }

                        // start going down immediately
                        door.direction = -1;
                    }
                }
                return;
            }
        }

        // for proper sound
        match special {
            // BLAZING DOOR RAISE, BLAZING DOOR OPEN
            117 | 118 => self.sector_sound(sec, SFX_BDOPN),
            // NORMAL DOOR SOUND, LOCKED DOOR SOUND
            _ => self.sector_sound(sec, SFX_DOROPN),
        }

        // new door thinker
        let mut door = Door {
            kind: DoorKind::Normal,
            sector: sec,
            topheight: Fixed::ZERO,
            speed: VDOORSPEED,
            direction: 1,
            topwait: VDOORWAIT,
            topcountdown: 0,
        };

        match special {
            1 | 26 | 27 | 28 => door.kind = DoorKind::Normal,
            31..=34 => {
                door.kind = DoorKind::Open;
                self.level.lines[line].special = 0;
            }
            117 => {
                // blazing door raise
                door.kind = DoorKind::BlazeRaise;
                door.speed = Fixed(VDOORSPEED.0 * 4);
            }
            118 => {
                // blazing door open
                door.kind = DoorKind::BlazeOpen;
                self.level.lines[line].special = 0;
                door.speed = Fixed(VDOORSPEED.0 * 4);
            }
            _ => {}
        }

        // find the top and bottom of the movement range
        door.topheight = self.find_lowest_ceiling_surrounding(sec) - Fixed::from_int(4);

        let id = self.thinkers.add(Think::Door(door));
        self.level.sectors[sec].specialdata = Some(id);
    }

    /// `P_SpawnDoorCloseIn30`: spawn a door that closes after 30
    /// seconds
    pub(super) fn spawn_door_close_in_30(&mut self, sec: usize) {
        self.level.sectors[sec].special = 0;

        let id = self.thinkers.add(Think::Door(Door {
            kind: DoorKind::Normal,
            sector: sec,
            topheight: Fixed::ZERO,
            speed: VDOORSPEED,
            direction: 0,
            topwait: 0,
            topcountdown: 30 * 35,
        }));
        self.level.sectors[sec].specialdata = Some(id);
    }

    /// `P_SpawnDoorRaiseIn5Mins`: spawn a door that opens after 5
    /// minutes
    pub(super) fn spawn_door_raise_in_5_mins(&mut self, sec: usize) {
        self.level.sectors[sec].special = 0;

        let id = self.thinkers.add(Think::Door(Door {
            kind: DoorKind::RaiseIn5Mins,
            sector: sec,
            topheight: self.find_lowest_ceiling_surrounding(sec) - Fixed::from_int(4),
            speed: VDOORSPEED,
            direction: 2,
            topwait: VDOORWAIT,
            topcountdown: 5 * 60 * 35,
        }));
        self.level.sectors[sec].specialdata = Some(id);
    }
}
