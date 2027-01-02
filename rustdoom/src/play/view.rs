//! What the renderer is given to draw a player's view.

use super::mobj::Mobj;
use super::motion::Place;
use super::thinker::ThinkerId;
use super::World;
use crate::fixed::Fixed;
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
        let mut scene = Scene::default();
        self.fill_scene(player, &mut scene, |_, mo| Place::of(mo), |_, at| at);
        scene
    }

    /// Puts the things and the weapon into `scene`. `place` says where a
    /// thing is drawn, and `weapon` where a part of the weapon is, which
    /// is given with its place.
    pub(super) fn fill_scene(
        &self,
        player: usize,
        scene: &mut Scene,
        place: impl Fn(ThinkerId, &Mobj) -> Place,
        weapon: impl Fn(usize, (Fixed, Fixed)) -> (Fixed, Fixed),
    ) {
        scene.things.resize_with(self.thinglists.len(), Vec::new);
        for (list, &first) in scene.things.iter_mut().zip(&self.thinglists) {
            list.clear();
            let mut next = first;
            while let Some(id) = next {
                let mo = self.thinkers.mobj(id);
                let Place { x, y, z, angle } = place(id, mo);
                list.push(ThingView {
                    x,
                    y,
                    z,
                    angle,
                    sprite: mo.sprite,
                    frame: mo.frame,
                    flags: mo.flags,
                });
                next = mo.snext;
            }
        }

        let p = &self.players[player];
        let psprites = p.psprites.iter().enumerate();
        scene.weapon.clear();
        scene.weapon.extend(psprites.filter_map(|(position, psp)| {
            let state = &STATES[psp.state?];
            let (sx, sy) = weapon(position, (psp.sx, psp.sy));
            Some(WeaponView {
                sprite: state.sprite,
                frame: state.frame,
                sx,
                sy,
            })
        }));

        let mo = self.thinkers.mobj(p.mo.expect("a player has a body"));
        let sector = self.level.subsectors[mo.subsector].sector;
        let invisibility = p.powers[super::player::PW_INVISIBILITY];
        scene.weapon_light = self.level.sectors[sector].lightlevel as i32;
        scene.weapon_shadow = invisibility > 4 * 32 || invisibility & 8 != 0;
    }
}
