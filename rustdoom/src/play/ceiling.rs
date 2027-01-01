//! Ceilings that lower, raise and crush, after `p_ceilng.c`.

use super::spec::MoveResult;
use super::thinker::{Think, ThinkerId};
use super::World;
use crate::fixed::{Fixed, FRACUNIT};
use crate::info::{SFX_PSTOP, SFX_STNMOV};

const CEILSPEED: Fixed = FRACUNIT;
pub const MAXCEILINGS: usize = 30;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum CeilingKind {
    LowerToFloor,
    RaiseToHighest,
    LowerAndCrush,
    CrushAndRaise,
    FastCrushAndRaise,
    SilentCrushAndRaise,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Ceiling {
    pub kind: CeilingKind,
    pub sector: usize,
    pub bottomheight: Fixed,
    pub topheight: Fixed,
    pub speed: Fixed,
    pub crush: bool,
    /// 1 = up, 0 = waiting, -1 = down
    pub direction: i32,
    /// ID
    pub tag: i16,
    pub olddirection: i32,
}

impl World {
    /// `T_MoveCeiling`
    pub(super) fn t_move_ceiling(&mut self, id: ThinkerId, mut ceiling: Ceiling) {
        match ceiling.direction {
            1 => {
                // UP
                let res = self.move_plane(
                    ceiling.sector,
                    ceiling.speed,
                    ceiling.topheight,
                    false,
                    1,
                    ceiling.direction,
                );

                if self.leveltime & 7 == 0 && ceiling.kind != CeilingKind::SilentCrushAndRaise {
                    self.sector_sound(ceiling.sector, SFX_STNMOV);
                }

                if res == MoveResult::PastDest {
                    match ceiling.kind {
                        CeilingKind::RaiseToHighest => self.remove_active_ceiling(id),
                        CeilingKind::SilentCrushAndRaise => {
                            self.sector_sound(ceiling.sector, SFX_PSTOP);
                            ceiling.direction = -1;
                        }
                        CeilingKind::FastCrushAndRaise | CeilingKind::CrushAndRaise => {
                            ceiling.direction = -1
                        }
                        _ => {}
                    }
                }
            }
            -1 => {
                // DOWN
                let res = self.move_plane(
                    ceiling.sector,
                    ceiling.speed,
                    ceiling.bottomheight,
                    ceiling.crush,
                    1,
                    ceiling.direction,
                );

                if self.leveltime & 7 == 0 && ceiling.kind != CeilingKind::SilentCrushAndRaise {
                    self.sector_sound(ceiling.sector, SFX_STNMOV);
                }

                if res == MoveResult::PastDest {
                    if ceiling.kind == CeilingKind::SilentCrushAndRaise {
                        self.sector_sound(ceiling.sector, SFX_PSTOP);
                    }
                    match ceiling.kind {
                        CeilingKind::SilentCrushAndRaise | CeilingKind::CrushAndRaise => {
                            ceiling.speed = CEILSPEED;
                            ceiling.direction = 1;
                        }
                        CeilingKind::FastCrushAndRaise => ceiling.direction = 1,
                        CeilingKind::LowerAndCrush | CeilingKind::LowerToFloor => {
                            self.remove_active_ceiling(id)
                        }
                        _ => {}
                    }
                } else if res == MoveResult::Crushed {
                    match ceiling.kind {
                        CeilingKind::SilentCrushAndRaise
                        | CeilingKind::CrushAndRaise
                        | CeilingKind::LowerAndCrush => ceiling.speed = Fixed(CEILSPEED.0 / 8),
                        _ => {}
                    }
                }
            }
            // IN STASIS
            _ => {}
        }
        self.thinkers.set(id, Think::Ceiling(ceiling));
    }

    /// `EV_DoCeiling`: move a ceiling up/down and all around!
    pub(super) fn ev_do_ceiling(&mut self, line: usize, kind: CeilingKind) -> bool {
        let mut secnum = -1;
        let mut rtn = false;

        //	Reactivate in-stasis ceilings...for certain types.
        if let CeilingKind::FastCrushAndRaise
        | CeilingKind::SilentCrushAndRaise
        | CeilingKind::CrushAndRaise = kind
        {
            self.activate_in_stasis_ceiling(line);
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

            // new door thinker
            rtn = true;
            let (floorheight, ceilingheight, tag) = {
                let s = &self.level.sectors[sec];
                (s.floorheight, s.ceilingheight, s.tag)
            };
            let mut ceiling = Ceiling {
                kind,
                sector: sec,
                bottomheight: Fixed::ZERO,
                topheight: Fixed::ZERO,
                speed: CEILSPEED,
                crush: false,
                direction: 0,
                tag,
                olddirection: 0,
            };

            match kind {
                CeilingKind::FastCrushAndRaise => {
                    ceiling.crush = true;
                    ceiling.topheight = ceilingheight;
                    ceiling.bottomheight = floorheight + Fixed::from_int(8);
                    ceiling.direction = -1;
                    ceiling.speed = Fixed(CEILSPEED.0 * 2);
                }
                CeilingKind::SilentCrushAndRaise
                | CeilingKind::CrushAndRaise
                | CeilingKind::LowerAndCrush
                | CeilingKind::LowerToFloor => {
                    if let CeilingKind::SilentCrushAndRaise | CeilingKind::CrushAndRaise = kind {
                        ceiling.crush = true;
                        ceiling.topheight = ceilingheight;
                    }
                    ceiling.bottomheight = floorheight;
                    if kind != CeilingKind::LowerToFloor {
                        ceiling.bottomheight += Fixed::from_int(8);
                    }
                    ceiling.direction = -1;
                    ceiling.speed = CEILSPEED;
                }
                CeilingKind::RaiseToHighest => {
                    ceiling.topheight = self.find_highest_ceiling_surrounding(sec);
                    ceiling.direction = 1;
                    ceiling.speed = CEILSPEED;
                }
            }

            let id = self.thinkers.add(Think::Ceiling(ceiling));
            self.level.sectors[sec].specialdata = Some(id);
            self.add_active_ceiling(id);
        }
        rtn
    }

    fn active_ceiling(&mut self, slot: usize) -> Option<&mut Ceiling> {
        match self.thinkers.get_mut(self.activeceilings[slot]?) {
            Some(Think::Ceiling(ceiling)) => Some(ceiling),
            _ => None,
        }
    }

    /// `P_AddActiveCeiling`: add an active ceiling. When the list is
    /// full it is not added, and no error is raised.
    pub(super) fn add_active_ceiling(&mut self, c: ThinkerId) {
        if let Some(slot) = self.activeceilings.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(c);
        }
    }

    /// `P_RemoveActiveCeiling`: remove a ceiling's thinker
    fn remove_active_ceiling(&mut self, c: ThinkerId) {
        if let Some(i) = self.activeceilings.iter().position(|&slot| slot == Some(c)) {
            if let Some(Think::Ceiling(ceiling)) = self.thinkers.get(c) {
                let sector = ceiling.sector;
                self.level.sectors[sector].specialdata = None;
            }
            self.thinkers.remove(c);
            self.activeceilings[i] = None;
        }
    }

    /// `P_ActivateInStasisCeiling`: restart a ceiling that's in-stasis
    fn activate_in_stasis_ceiling(&mut self, line: usize) {
        let tag = self.level.lines[line].tag;
        for i in 0..MAXCEILINGS {
            if let Some(ceiling) = self.active_ceiling(i) {
                if ceiling.tag == tag && ceiling.direction == 0 {
                    ceiling.direction = ceiling.olddirection;
                }
            }
        }
    }

    /// `EV_CeilingCrushStop`: stop a ceiling from crushing!
    pub(super) fn ev_ceiling_crush_stop(&mut self, line: usize) -> bool {
        let tag = self.level.lines[line].tag;
        let mut rtn = false;
        for i in 0..MAXCEILINGS {
            if let Some(ceiling) = self.active_ceiling(i) {
                if ceiling.tag == tag && ceiling.direction != 0 {
                    ceiling.olddirection = ceiling.direction;
                    // in-stasis
                    ceiling.direction = 0;
                    rtn = true;
                }
            }
        }
        rtn
    }
}
