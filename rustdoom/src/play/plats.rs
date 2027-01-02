//! Lifts, after `p_plats.c`.

use super::spec::MoveResult;
use super::thinker::{Think, ThinkerId};
use super::World;
use crate::fixed::{Fixed, FRACUNIT};
use crate::info::{SFX_PSTART, SFX_PSTOP, SFX_STNMOV};

const PLATWAIT: i32 = 3;
const PLATSPEED: Fixed = FRACUNIT;
/// Where the original ends with an error. Here a level can have more.
pub const MAXPLATS: usize = 30;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum PlatStatus {
    Up,
    Down,
    Waiting,
    InStasis,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum PlatKind {
    PerpetualRaise,
    DownWaitUpStay,
    RaiseAndChange,
    RaiseToNearestAndChange,
    BlazeDWUS,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Plat {
    pub sector: usize,
    pub speed: Fixed,
    pub low: Fixed,
    pub high: Fixed,
    pub wait: i32,
    pub count: i32,
    pub status: PlatStatus,
    pub oldstatus: PlatStatus,
    pub crush: bool,
    pub tag: i16,
    pub kind: PlatKind,
}

impl World {
    /// `T_PlatRaise`: move a plat up and down
    pub(super) fn t_plat_raise(&mut self, id: ThinkerId, mut plat: Plat) {
        match plat.status {
            PlatStatus::Up => {
                let res = self.move_plane(plat.sector, plat.speed, plat.high, plat.crush, 0, 1);

                if matches!(
                    plat.kind,
                    PlatKind::RaiseAndChange | PlatKind::RaiseToNearestAndChange
                ) && self.leveltime & 7 == 0
                {
                    self.sector_sound(plat.sector, SFX_STNMOV);
                }

                if res == MoveResult::Crushed && !plat.crush {
                    plat.count = plat.wait;
                    plat.status = PlatStatus::Down;
                    self.sector_sound(plat.sector, SFX_PSTART);
                } else if res == MoveResult::PastDest {
                    plat.count = plat.wait;
                    plat.status = PlatStatus::Waiting;
                    self.sector_sound(plat.sector, SFX_PSTOP);

                    match plat.kind {
                        PlatKind::BlazeDWUS
                        | PlatKind::DownWaitUpStay
                        | PlatKind::RaiseAndChange
                        | PlatKind::RaiseToNearestAndChange => self.remove_active_plat(id),
                        PlatKind::PerpetualRaise => {}
                    }
                }
            }
            PlatStatus::Down => {
                let res = self.move_plane(plat.sector, plat.speed, plat.low, false, 0, -1);

                if res == MoveResult::PastDest {
                    plat.count = plat.wait;
                    plat.status = PlatStatus::Waiting;
                    self.sector_sound(plat.sector, SFX_PSTOP);
                }
            }
            PlatStatus::Waiting => {
                plat.count -= 1;
                if plat.count == 0 {
                    if self.level.sectors[plat.sector].floorheight == plat.low {
                        plat.status = PlatStatus::Up;
                    } else {
                        plat.status = PlatStatus::Down;
                    }
                    self.sector_sound(plat.sector, SFX_PSTART);
                }
            }
            PlatStatus::InStasis => {}
        }
        self.thinkers.set(id, Think::Plat(plat));
    }

    /// `EV_DoPlat`: do platforms. "amount" is only used for SOME
    /// platforms.
    pub(super) fn ev_do_plat(&mut self, line: usize, kind: PlatKind, amount: i32) -> bool {
        let mut secnum = -1;
        let mut rtn = false;
        let tag = self.level.lines[line].tag;

        //	Activate all <type> plats that are in_stasis
        if kind == PlatKind::PerpetualRaise {
            self.activate_in_stasis(tag);
        }

        loop {
            secnum = self.find_sector_from_line_tag(line, secnum);
            if secnum < 0 {
                break;
            }
            let sec = secnum as usize;
            if self.level.sectors[sec].specialdata.is_some() {
                continue;
            }

            // Find lowest & highest floors around sector
            rtn = true;
            let floorheight = self.level.sectors[sec].floorheight;
            let mut plat = Plat {
                sector: sec,
                speed: Fixed::ZERO,
                low: Fixed::ZERO,
                high: Fixed::ZERO,
                wait: 0,
                count: 0,
                status: PlatStatus::Up,
                oldstatus: PlatStatus::Up,
                crush: false,
                tag,
                kind,
            };

            let front = self.level.sides[self.level.lines[line].sidenum[0] as usize].sector;

            match kind {
                PlatKind::RaiseToNearestAndChange => {
                    plat.speed = Fixed(PLATSPEED.0 / 2);
                    self.level.sectors[sec].floorpic = self.level.sectors[front].floorpic;
                    plat.high = self.find_next_highest_floor(sec, floorheight);
                    plat.wait = 0;
                    plat.status = PlatStatus::Up;
                    // NO MORE DAMAGE, IF APPLICABLE
                    self.level.sectors[sec].special = 0;
                    self.sector_sound(sec, SFX_STNMOV);
                }
                PlatKind::RaiseAndChange => {
                    plat.speed = Fixed(PLATSPEED.0 / 2);
                    self.level.sectors[sec].floorpic = self.level.sectors[front].floorpic;
                    plat.high = floorheight + Fixed(amount.wrapping_mul(FRACUNIT.0));
                    plat.wait = 0;
                    plat.status = PlatStatus::Up;
                    self.sector_sound(sec, SFX_STNMOV);
                }
                PlatKind::DownWaitUpStay | PlatKind::BlazeDWUS => {
                    plat.speed =
                        Fixed(PLATSPEED.0 * if kind == PlatKind::BlazeDWUS { 8 } else { 4 });
                    plat.low = self.find_lowest_floor_surrounding(sec);

                    if plat.low > floorheight {
                        plat.low = floorheight;
                    }

                    plat.high = floorheight;
                    plat.wait = 35 * PLATWAIT;
                    plat.status = PlatStatus::Down;
                    self.sector_sound(sec, SFX_PSTART);
                }
                PlatKind::PerpetualRaise => {
                    plat.speed = PLATSPEED;
                    plat.low = self.find_lowest_floor_surrounding(sec);

                    if plat.low > floorheight {
                        plat.low = floorheight;
                    }

                    plat.high = self.find_highest_floor_surrounding(sec);

                    if plat.high < floorheight {
                        plat.high = floorheight;
                    }

                    plat.wait = 35 * PLATWAIT;
                    plat.status = if self.rng.p_random() & 1 == 0 {
                        PlatStatus::Up
                    } else {
                        PlatStatus::Down
                    };
                    self.sector_sound(sec, SFX_PSTART);
                }
            }

            let id = self.thinkers.add(Think::Plat(plat));
            self.level.sectors[sec].specialdata = Some(id);
            self.add_active_plat(id);
        }
        rtn
    }

    fn active_plat(&mut self, slot: usize) -> Option<&mut Plat> {
        match self.thinkers.get_mut(self.activeplats[slot]?) {
            Some(Think::Plat(plat)) => Some(plat),
            _ => None,
        }
    }

    /// `P_ActivateInStasis`
    fn activate_in_stasis(&mut self, tag: i16) {
        for i in 0..self.activeplats.len() {
            if let Some(plat) = self.active_plat(i) {
                if plat.tag == tag && plat.status == PlatStatus::InStasis {
                    plat.status = plat.oldstatus;
                }
            }
        }
    }

    /// `EV_StopPlat`
    pub(super) fn ev_stop_plat(&mut self, line: usize) {
        let tag = self.level.lines[line].tag;
        for j in 0..self.activeplats.len() {
            if let Some(plat) = self.active_plat(j) {
                if plat.status != PlatStatus::InStasis && plat.tag == tag {
                    plat.oldstatus = plat.status;
                    plat.status = PlatStatus::InStasis;
                }
            }
        }
    }

    /// `P_AddActivePlat`
    pub(super) fn add_active_plat(&mut self, plat: ThinkerId) {
        match self.activeplats.iter_mut().find(|slot| slot.is_none()) {
            Some(slot) => *slot = Some(plat),
            None => self.activeplats.push(Some(plat)),
        }
    }

    /// `P_RemoveActivePlat`
    fn remove_active_plat(&mut self, plat: ThinkerId) {
        let Some(i) = self.activeplats.iter().position(|&slot| slot == Some(plat)) else {
            panic!("P_RemoveActivePlat: can't find plat!");
        };

        if let Some(Think::Plat(p)) = self.thinkers.get(plat) {
            let sector = p.sector;
            self.level.sectors[sector].specialdata = None;
        }
        self.thinkers.remove(plat);
        self.activeplats[i] = None;
    }
}
