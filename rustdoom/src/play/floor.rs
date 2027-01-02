//! Floors that move, stairs that build, and the moving of any floor or
//! ceiling, after `p_floor.c`.

use super::spec::MoveResult;
use super::thinker::{Think, ThinkerId};
use super::World;
use crate::fixed::{Fixed, FRACUNIT};
use crate::info::{SFX_PSTOP, SFX_STNMOV};
use crate::level::ML_TWOSIDED;

pub const FLOORSPEED: Fixed = FRACUNIT;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum FloorKind {
    /// lower floor to highest surrounding floor
    LowerFloor,
    /// lower floor to lowest surrounding floor
    LowerFloorToLowest,
    /// lower floor to highest surrounding floor VERY FAST
    TurboLower,
    /// raise floor to lowest surrounding CEILING
    RaiseFloor,
    /// raise floor to next highest surrounding floor
    RaiseFloorToNearest,
    /// raise floor to shortest height texture around it
    RaiseToTexture,
    /// lower floor to lowest surrounding floor and change floorpic
    LowerAndChange,
    RaiseFloor24,
    RaiseFloor24AndChange,
    RaiseFloorCrush,
    /// raise to next highest floor, turbo-speed
    RaiseFloorTurbo,
    DonutRaise,
    RaiseFloor512,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum StairKind {
    /// slowly build by 8
    Build8,
    /// quickly build by 16
    Turbo16,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct FloorMove {
    pub kind: FloorKind,
    pub crush: bool,
    pub sector: usize,
    pub direction: i32,
    pub newspecial: i16,
    pub texture: i16,
    pub floordestheight: Fixed,
    pub speed: Fixed,
}

impl World {
    /// `T_MovePlane`: move a plane (floor or ceiling) and check for
    /// crushing.
    pub(super) fn move_plane(
        &mut self,
        sector: usize,
        speed: Fixed,
        dest: Fixed,
        crush: bool,
        floor_or_ceiling: i32,
        direction: i32,
    ) -> MoveResult {
        match (floor_or_ceiling, direction) {
            // FLOOR, DOWN
            (0, -1) => {
                let lastpos = self.level.sectors[sector].floorheight;
                if lastpos - speed < dest {
                    self.level.sectors[sector].floorheight = dest;
                    if self.change_sector(sector, crush) {
                        self.level.sectors[sector].floorheight = lastpos;
                        self.change_sector(sector, crush);
                    }
                    return MoveResult::PastDest;
                }
                self.level.sectors[sector].floorheight -= speed;
                if self.change_sector(sector, crush) {
                    self.level.sectors[sector].floorheight = lastpos;
                    self.change_sector(sector, crush);
                    return MoveResult::Crushed;
                }
            }
            // FLOOR, UP
            (0, 1) => {
                let lastpos = self.level.sectors[sector].floorheight;
                if lastpos + speed > dest {
                    self.level.sectors[sector].floorheight = dest;
                    if self.change_sector(sector, crush) {
                        self.level.sectors[sector].floorheight = lastpos;
                        self.change_sector(sector, crush);
                    }
                    return MoveResult::PastDest;
                }
                // COULD GET CRUSHED
                self.level.sectors[sector].floorheight += speed;
                if self.change_sector(sector, crush) {
                    if crush {
                        return MoveResult::Crushed;
                    }
                    self.level.sectors[sector].floorheight = lastpos;
                    self.change_sector(sector, crush);
                    return MoveResult::Crushed;
                }
            }
            // CEILING, DOWN
            (1, -1) => {
                let lastpos = self.level.sectors[sector].ceilingheight;
                if lastpos - speed < dest {
                    self.level.sectors[sector].ceilingheight = dest;
                    if self.change_sector(sector, crush) {
                        self.level.sectors[sector].ceilingheight = lastpos;
                        self.change_sector(sector, crush);
                    }
                    return MoveResult::PastDest;
                }
                // COULD GET CRUSHED
                self.level.sectors[sector].ceilingheight -= speed;
                if self.change_sector(sector, crush) {
                    if crush {
                        return MoveResult::Crushed;
                    }
                    self.level.sectors[sector].ceilingheight = lastpos;
                    self.change_sector(sector, crush);
                    return MoveResult::Crushed;
                }
            }
            // CEILING, UP
            (1, 1) => {
                let lastpos = self.level.sectors[sector].ceilingheight;
                if lastpos + speed > dest {
                    self.level.sectors[sector].ceilingheight = dest;
                    if self.change_sector(sector, crush) {
                        self.level.sectors[sector].ceilingheight = lastpos;
                        self.change_sector(sector, crush);
                    }
                    return MoveResult::PastDest;
                }
                self.level.sectors[sector].ceilingheight += speed;
                self.change_sector(sector, crush);
            }
            _ => {}
        }
        MoveResult::Ok
    }

    /// `T_MoveFloor`: move a floor to it's destination (up or down)
    pub(super) fn t_move_floor(&mut self, id: ThinkerId, floor: FloorMove) {
        let res = self.move_plane(
            floor.sector,
            floor.speed,
            floor.floordestheight,
            floor.crush,
            0,
            floor.direction,
        );

        if self.leveltime & 7 == 0 {
            self.sector_sound(floor.sector, SFX_STNMOV);
        }

        if res == MoveResult::PastDest {
            let sector = &mut self.level.sectors[floor.sector];
            sector.specialdata = None;

            let change = match floor.direction {
                1 => floor.kind == FloorKind::DonutRaise,
                -1 => floor.kind == FloorKind::LowerAndChange,
                _ => false,
            };
            if change {
                sector.special = floor.newspecial;
                sector.floorpic = floor.texture;
            }
            self.thinkers.remove(id);
            self.sector_sound(floor.sector, SFX_PSTOP);
        }
    }

    /// Starts a floor moving: a thinker that is the sector's special
    /// data.
    pub(super) fn add_floor(&mut self, floor: FloorMove) {
        let id = self.thinkers.add(Think::Floor(floor));
        self.level.sectors[floor.sector].specialdata = Some(id);
    }

    /// `EV_DoFloor`: handle floor types
    pub(super) fn ev_do_floor(&mut self, line: usize, kind: FloorKind) -> bool {
        let mut secnum = -1;
        let mut rtn = false;

        loop {
            secnum = self.find_sector_from_line_tag(line, secnum);
            if secnum < 0 {
                break;
            }
            let sec = secnum as usize;

            // ALREADY MOVING?  IF SO, KEEP GOING...
            if self.level.sectors[sec].specialdata.is_some() {
                continue;
            }

            // new floor thinker
            rtn = true;
            let (floorheight, ceilingheight, floorpic) = {
                let s = &self.level.sectors[sec];
                (s.floorheight, s.ceilingheight, s.floorpic)
            };
            let mut floor = FloorMove {
                kind,
                crush: false,
                sector: sec,
                direction: 1,
                newspecial: 0,
                texture: 0,
                floordestheight: Fixed::ZERO,
                speed: FLOORSPEED,
            };

            match kind {
                FloorKind::LowerFloor => {
                    floor.direction = -1;
                    floor.floordestheight = self.find_highest_floor_surrounding(sec);
                }
                FloorKind::LowerFloorToLowest => {
                    floor.direction = -1;
                    floor.floordestheight = self.find_lowest_floor_surrounding(sec);
                }
                FloorKind::TurboLower => {
                    floor.direction = -1;
                    floor.speed = Fixed(FLOORSPEED.0 * 4);
                    floor.floordestheight = self.find_highest_floor_surrounding(sec);
                    if floor.floordestheight != floorheight {
                        floor.floordestheight += Fixed::from_int(8);
                    }
                }
                FloorKind::RaiseFloorCrush | FloorKind::RaiseFloor => {
                    floor.crush = kind == FloorKind::RaiseFloorCrush;
                    floor.floordestheight = self.find_lowest_ceiling_surrounding(sec);
                    if floor.floordestheight > ceilingheight {
                        floor.floordestheight = ceilingheight;
                    }
                    if kind == FloorKind::RaiseFloorCrush {
                        floor.floordestheight -= Fixed::from_int(8);
                    }
                }
                FloorKind::RaiseFloorTurbo => {
                    floor.speed = Fixed(FLOORSPEED.0 * 4);
                    floor.floordestheight = self.find_next_highest_floor(sec, floorheight);
                }
                FloorKind::RaiseFloorToNearest => {
                    floor.floordestheight = self.find_next_highest_floor(sec, floorheight);
                }
                FloorKind::RaiseFloor24 => {
                    floor.floordestheight = floorheight + Fixed::from_int(24);
                }
                FloorKind::RaiseFloor512 => {
                    floor.floordestheight = floorheight + Fixed::from_int(512);
                }
                FloorKind::RaiseFloor24AndChange => {
                    floor.floordestheight = floorheight + Fixed::from_int(24);
                    let front = self.level.lines[line]
                        .frontsector
                        .expect("a line has a front");
                    self.level.sectors[sec].floorpic = self.level.sectors[front].floorpic;
                    self.level.sectors[sec].special = self.level.sectors[front].special;
                }
                FloorKind::RaiseToTexture => {
                    let mut minsize = Fixed::MAX;
                    for i in 0..self.level.sectors[sec].lines.len() {
                        let l = &self.level.lines[self.level.sectors[sec].lines[i]];
                        if l.flags & ML_TWOSIDED == 0 {
                            continue;
                        }
                        for side in l.sidenum {
                            let texture = self.level.sides[side as usize].bottomtexture;
                            if texture >= 0 {
                                minsize = minsize.min(self.textureheight[texture as usize]);
                            }
                        }
                    }
                    floor.floordestheight = floorheight + minsize;
                }
                FloorKind::LowerAndChange => {
                    floor.direction = -1;
                    floor.floordestheight = self.find_lowest_floor_surrounding(sec);
                    floor.texture = floorpic;

                    // The original goes on to look at the lines of the
                    // sector it started with, but counts them by the
                    // sector it last looked into.
                    let mut count = self.level.sectors[sec].lines.len();
                    let mut i = 0;
                    while i < count && i < self.level.sectors[sec].lines.len() {
                        let l = &self.level.lines[self.level.sectors[sec].lines[i]];
                        i += 1;
                        if l.flags & ML_TWOSIDED == 0 {
                            continue;
                        }
                        let side = if self.level.sides[l.sidenum[0] as usize].sector == sec {
                            1
                        } else {
                            0
                        };
                        let other = self.level.sides[l.sidenum[side] as usize].sector;
                        let other_sector = &self.level.sectors[other];
                        count = other_sector.lines.len();

                        if other_sector.floorheight == floor.floordestheight {
                            floor.texture = other_sector.floorpic;
                            floor.newspecial = other_sector.special;
                            break;
                        }
                    }
                }
                FloorKind::DonutRaise => {}
            }

            self.add_floor(floor);
        }
        rtn
    }

    /// `EV_BuildStairs`: build a staircase!
    pub(super) fn ev_build_stairs(&mut self, line: usize, kind: StairKind) -> bool {
        let mut secnum = -1;
        let mut rtn = false;

        loop {
            secnum = self.find_sector_from_line_tag(line, secnum);
            if secnum < 0 {
                break;
            }
            let mut sec = secnum as usize;

            // ALREADY MOVING?  IF SO, KEEP GOING...
            if self.level.sectors[sec].specialdata.is_some() {
                continue;
            }

            // new floor thinker
            rtn = true;
            let (speed, stairsize) = match kind {
                StairKind::Build8 => (Fixed(FLOORSPEED.0 / 4), Fixed::from_int(8)),
                StairKind::Turbo16 => (Fixed(FLOORSPEED.0 * 4), Fixed::from_int(16)),
            };
            let mut height = self.level.sectors[sec].floorheight + stairsize;

            // The original leaves the kind and the crushing of these
            // floors unset; they are taken as nothing here.
            let step = |sector, floordestheight| FloorMove {
                kind: FloorKind::LowerFloor,
                crush: false,
                sector,
                direction: 1,
                newspecial: 0,
                texture: 0,
                floordestheight,
                speed,
            };
            self.add_floor(step(sec, height));

            let texture = self.level.sectors[sec].floorpic;

            // Find next sector to raise
            // 1.	Find 2-sided line with same sector side[0]
            // 2.	Other side is the next sector to raise
            loop {
                let mut ok = false;
                for i in 0..self.level.sectors[sec].lines.len() {
                    let l = &self.level.lines[self.level.sectors[sec].lines[i]];
                    if l.flags & ML_TWOSIDED == 0 {
                        continue;
                    }

                    if l.frontsector != Some(sec) {
                        continue;
                    }

                    let tsec = l.backsector.expect("a two sided line has a back");
                    if self.level.sectors[tsec].floorpic != texture {
                        continue;
                    }

                    height += stairsize;

                    if self.level.sectors[tsec].specialdata.is_some() {
                        continue;
                    }

                    sec = tsec;
                    self.add_floor(step(sec, height));
                    ok = true;
                    break;
                }
                if !ok {
                    break;
                }
            }

            // The search for the next tagged sector goes on from the
            // last step, as in the original.
            secnum = sec as i32;
        }
        rtn
    }

    /// `EV_DoDonut`: a ring of floor rises as the pillar inside it
    /// sinks.
    pub(super) fn ev_do_donut(&mut self, line: usize) -> bool {
        let mut secnum = -1;
        let mut rtn = false;

        loop {
            secnum = self.find_sector_from_line_tag(line, secnum);
            if secnum < 0 {
                break;
            }
            let s1 = secnum as usize;

            // ALREADY MOVING?  IF SO, KEEP GOING...
            if self.level.sectors[s1].specialdata.is_some() {
                continue;
            }

            rtn = true;
            let first = self.level.sectors[s1].lines[0];
            // (Without a ring around the pillar there is nothing to
            // move. The original reads from address zero on.)
            let Some(s2) = self.get_next_sector(first, s1) else {
                continue;
            };
            for i in 0..self.level.sectors[s2].lines.len() {
                let l = &self.level.lines[self.level.sectors[s2].lines[i]];
                // The original means to skip lines with one side too,
                // but its test for that never holds, and then it takes
                // what is at address zero for the sector behind.
                let s3 = match l.backsector {
                    Some(s3) if s3 != s1 => s3,
                    _ => continue,
                };
                let (floorpic, floorheight) = {
                    let s = &self.level.sectors[s3];
                    (s.floorpic, s.floorheight)
                };

                //	Spawn rising slime
                self.add_floor(FloorMove {
                    kind: FloorKind::DonutRaise,
                    crush: false,
                    sector: s2,
                    direction: 1,
                    newspecial: 0,
                    texture: floorpic,
                    floordestheight: floorheight,
                    speed: Fixed(FLOORSPEED.0 / 2),
                });

                //	Spawn lowering donut-hole
                self.add_floor(FloorMove {
                    kind: FloorKind::LowerFloor,
                    crush: false,
                    sector: s1,
                    direction: -1,
                    newspecial: 0,
                    texture: 0,
                    floordestheight: floorheight,
                    speed: Fixed(FLOORSPEED.0 / 2),
                });
                break;
            }
        }
        rtn
    }
}
