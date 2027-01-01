//! Lights that flicker, flash, strobe and glow, after `p_lights.c`.

use super::thinker::{Think, ThinkerId};
use super::World;

const GLOWSPEED: i32 = 8;
const STROBEBRIGHT: i32 = 5;
pub const FASTDARK: i32 = 15;
pub const SLOWDARK: i32 = 35;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct FireFlicker {
    pub sector: usize,
    pub count: i32,
    pub maxlight: i32,
    pub minlight: i32,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct LightFlash {
    pub sector: usize,
    pub count: i32,
    pub maxlight: i32,
    pub minlight: i32,
    pub maxtime: i32,
    pub mintime: i32,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Strobe {
    pub sector: usize,
    pub count: i32,
    pub minlight: i32,
    pub maxlight: i32,
    pub darktime: i32,
    pub brighttime: i32,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Glow {
    pub sector: usize,
    pub minlight: i32,
    pub maxlight: i32,
    pub direction: i32,
}

impl World {
    fn light(&self, sector: usize) -> i32 {
        self.level.sectors[sector].lightlevel as i32
    }

    fn set_light(&mut self, sector: usize, light: i32) {
        self.level.sectors[sector].lightlevel = light as i16;
    }

    /// `T_FireFlicker`
    pub(super) fn t_fire_flicker(&mut self, id: ThinkerId, mut flick: FireFlicker) {
        flick.count -= 1;
        if flick.count == 0 {
            let amount = (self.rng.p_random() & 3) * 16;

            if self.light(flick.sector) - amount < flick.minlight {
                self.set_light(flick.sector, flick.minlight);
            } else {
                self.set_light(flick.sector, flick.maxlight - amount);
            }

            flick.count = 4;
        }
        self.thinkers.set(id, Think::FireFlicker(flick));
    }

    /// `P_SpawnFireFlicker`
    pub(super) fn spawn_fire_flicker(&mut self, sector: usize) {
        // Note that we are resetting sector attributes.
        // Nothing special about it during gameplay.
        self.level.sectors[sector].special = 0;

        let maxlight = self.light(sector);
        self.thinkers.add(Think::FireFlicker(FireFlicker {
            sector,
            maxlight,
            minlight: self.find_min_surrounding_light(sector, maxlight) + 16,
            count: 4,
        }));
    }

    /// `T_LightFlash`: do flashing lights.
    pub(super) fn t_light_flash(&mut self, id: ThinkerId, mut flash: LightFlash) {
        flash.count -= 1;
        if flash.count == 0 {
            if self.light(flash.sector) == flash.maxlight {
                self.set_light(flash.sector, flash.minlight);
                flash.count = (self.rng.p_random() & flash.mintime) + 1;
            } else {
                self.set_light(flash.sector, flash.maxlight);
                flash.count = (self.rng.p_random() & flash.maxtime) + 1;
            }
        }
        self.thinkers.set(id, Think::LightFlash(flash));
    }

    /// `P_SpawnLightFlash`: after the map has been loaded, scan each
    /// sector for specials that spawn thinkers.
    pub(super) fn spawn_light_flash(&mut self, sector: usize) {
        // nothing special about it during gameplay
        self.level.sectors[sector].special = 0;

        let maxlight = self.light(sector);
        let maxtime = 64;
        let flash = LightFlash {
            sector,
            maxlight,
            minlight: self.find_min_surrounding_light(sector, maxlight),
            maxtime,
            mintime: 7,
            count: (self.rng.p_random() & maxtime) + 1,
        };
        self.thinkers.add(Think::LightFlash(flash));
    }

    /// `T_StrobeFlash`
    pub(super) fn t_strobe_flash(&mut self, id: ThinkerId, mut flash: Strobe) {
        flash.count -= 1;
        if flash.count == 0 {
            if self.light(flash.sector) == flash.minlight {
                self.set_light(flash.sector, flash.maxlight);
                flash.count = flash.brighttime;
            } else {
                self.set_light(flash.sector, flash.minlight);
                flash.count = flash.darktime;
            }
        }
        self.thinkers.set(id, Think::Strobe(flash));
    }

    /// `P_SpawnStrobeFlash`: after the map has been loaded, scan each
    /// sector for specials that spawn thinkers.
    pub(super) fn spawn_strobe_flash(&mut self, sector: usize, fast_or_slow: i32, in_sync: bool) {
        let maxlight = self.light(sector);
        let mut minlight = self.find_min_surrounding_light(sector, maxlight);

        if minlight == maxlight {
            minlight = 0;
        }

        // nothing special about it during gameplay
        self.level.sectors[sector].special = 0;

        let count = if in_sync {
            1
        } else {
            (self.rng.p_random() & 7) + 1
        };

        self.thinkers.add(Think::Strobe(Strobe {
            sector,
            darktime: fast_or_slow,
            brighttime: STROBEBRIGHT,
            maxlight,
            minlight,
            count,
        }));
    }

    /// `EV_StartLightStrobing`: start strobing lights (usually from a
    /// trigger).
    pub(super) fn ev_start_light_strobing(&mut self, line: usize) {
        let mut secnum = -1;
        loop {
            secnum = self.find_sector_from_line_tag(line, secnum);
            if secnum < 0 {
                break;
            }
            if self.level.sectors[secnum as usize].specialdata.is_some() {
                continue;
            }

            self.spawn_strobe_flash(secnum as usize, SLOWDARK, false);
        }
    }

    /// `EV_TurnTagLightsOff`: turn line's tag lights off.
    pub(super) fn ev_turn_tag_lights_off(&mut self, line: usize) {
        let tag = self.level.lines[line].tag;

        for j in 0..self.level.sectors.len() {
            if self.level.sectors[j].tag != tag {
                continue;
            }

            let mut min = self.light(j);
            for i in 0..self.level.sectors[j].lines.len() {
                let templine = self.level.sectors[j].lines[i];
                if let Some(tsec) = self.get_next_sector(templine, j) {
                    min = min.min(self.light(tsec));
                }
            }
            self.set_light(j, min);
        }
    }

    /// `EV_LightTurnOn`: turn line's tag lights on.
    pub(super) fn ev_light_turn_on(&mut self, line: usize, mut bright: i32) {
        let tag = self.level.lines[line].tag;

        for i in 0..self.level.sectors.len() {
            if self.level.sectors[i].tag != tag {
                continue;
            }

            // bright = 0 means to search
            // for highest light level
            // surrounding sector
            if bright == 0 {
                for j in 0..self.level.sectors[i].lines.len() {
                    let templine = self.level.sectors[i].lines[j];
                    if let Some(temp) = self.get_next_sector(templine, i) {
                        bright = bright.max(self.light(temp));
                    }
                }
            }
            self.set_light(i, bright);
        }
    }

    /// `T_Glow`
    pub(super) fn t_glow(&mut self, id: ThinkerId, mut g: Glow) {
        match g.direction {
            -1 => {
                // DOWN
                let light = self.light(g.sector) - GLOWSPEED;
                self.set_light(g.sector, light);
                if self.light(g.sector) <= g.minlight {
                    let light = self.light(g.sector) + GLOWSPEED;
                    self.set_light(g.sector, light);
                    g.direction = 1;
                }
            }
            1 => {
                // UP
                let light = self.light(g.sector) + GLOWSPEED;
                self.set_light(g.sector, light);
                if self.light(g.sector) >= g.maxlight {
                    let light = self.light(g.sector) - GLOWSPEED;
                    self.set_light(g.sector, light);
                    g.direction = -1;
                }
            }
            _ => {}
        }
        self.thinkers.set(id, Think::Glow(g));
    }

    /// `P_SpawnGlowingLight`: spawn glowing light
    pub(super) fn spawn_glowing_light(&mut self, sector: usize) {
        let maxlight = self.light(sector);
        self.thinkers.add(Think::Glow(Glow {
            sector,
            minlight: self.find_min_surrounding_light(sector, maxlight),
            maxlight,
            direction: -1,
        }));

        self.level.sectors[sector].special = 0;
    }
}
