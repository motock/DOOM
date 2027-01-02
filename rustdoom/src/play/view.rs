//! What the renderer is given to draw a player's view.

use super::World;
use crate::info::STATES;
use crate::render::{Scene, ThingView, View, WeaponView};

impl World {
    /// Where a player looks from: what `R_SetupFrame` takes from the
    /// player.
    pub fn view(&self, player: usize) -> View {
        let p = &self.players[player];
        let mo = self.thinkers.mobj(p.mo.expect("a player has a body"));
        View {
            x: mo.x,
            y: mo.y,
            z: p.viewz,
            angle: mo.angle,
            extralight: p.extralight,
            fixedcolormap: p.fixedcolormap,
        }
    }

    /// The things of the map and the weapon of a player.
    pub fn scene(&self, player: usize) -> Scene {
        let things = self
            .thinglists
            .iter()
            .map(|&first| {
                let mut list = Vec::new();
                let mut next = first;
                while let Some(id) = next {
                    let mo = self.thinkers.mobj(id);
                    list.push(ThingView {
                        x: mo.x,
                        y: mo.y,
                        z: mo.z,
                        angle: mo.angle,
                        sprite: mo.sprite,
                        frame: mo.frame,
                        flags: mo.flags,
                    });
                    next = mo.snext;
                }
                list
            })
            .collect();

        let p = &self.players[player];
        let mo = self.thinkers.mobj(p.mo.expect("a player has a body"));
        let sector = self.level.subsectors[mo.subsector].sector;
        let invisibility = p.powers[super::player::PW_INVISIBILITY];

        Scene {
            things,
            weapon: p
                .psprites
                .iter()
                .filter_map(|psp| {
                    let state = &STATES[psp.state?];
                    Some(WeaponView {
                        sprite: state.sprite,
                        frame: state.frame,
                        sx: psp.sx,
                        sy: psp.sy,
                    })
                })
                .collect(),
            weapon_light: self.level.sectors[sector].lightlevel as i32,
            weapon_shadow: invisibility > 4 * 32 || invisibility & 8 != 0,
            heights: Vec::new(),
            offsets: Vec::new(),
        }
    }
}
