//! Where everything that moves was before a tic, for frames that are
//! drawn between that tic and the next. The original has no such
//! frames.
//!
//! A frame between two tics shows a level on its way from what it was
//! to what it is. What it was is kept in a [`Before`], beside the
//! [`World`] and not in it, so that nothing of it can get into the
//! play: the world is only looked at here.

use super::mobj::Mobj;
use super::player::{MAXPLAYERS, NUMPSPRITES};
use super::thinker::ThinkerId;
use super::World;
use crate::angle::Angle;
use crate::fixed::{Fixed, FRACUNIT};
use crate::render::{Scene, View};

/// The place of a thing.
#[derive(Copy, Clone)]
pub(super) struct Place {
    pub(super) x: Fixed,
    pub(super) y: Fixed,
    pub(super) z: Fixed,
    pub(super) angle: Angle,
}

impl Place {
    pub(super) fn of(mo: &Mobj) -> Place {
        Place {
            x: mo.x,
            y: mo.y,
            z: mo.z,
            angle: mo.angle,
        }
    }

    fn toward(self, to: Place, fraction: Fixed) -> Place {
        Place {
            x: self.x.toward(to.x, fraction),
            y: self.y.toward(to.y, fraction),
            z: self.z.toward(to.z, fraction),
            angle: self.angle.toward(to.angle, fraction),
        }
    }
}

/// The eyes of a player and the weapon in front of them.
#[derive(Copy, Clone)]
struct Eyes {
    body: ThinkerId,
    viewz: Fixed,
    weapon: [(Fixed, Fixed); NUMPSPRITES],
}

/// Where everything that moves was before a tic.
#[derive(Clone, Default)]
pub struct Before {
    /// By the id of the thing.
    bodies: Vec<Option<Place>>,
    eyes: [Option<Eyes>; MAXPLAYERS],
    heights: Vec<(Fixed, Fixed)>,
    offsets: Vec<Fixed>,
}

impl Before {
    /// Notes where everything is, in place of what was noted last.
    pub fn note(&mut self, world: &World) {
        self.bodies.clear();
        for (id, mo) in world.thinkers.mobjs() {
            if self.bodies.len() <= id {
                self.bodies.resize(id + 1, None);
            }
            self.bodies[id] = Some(Place::of(mo));
        }

        for (eyes, player) in self.eyes.iter_mut().zip(&world.players) {
            *eyes = player.mo.map(|body| Eyes {
                body,
                viewz: player.viewz,
                weapon: player.psprites.map(|psp| (psp.sx, psp.sy)),
            });
        }

        let sectors = world.level.sectors.iter();
        self.heights.clear();
        self.heights
            .extend(sectors.map(|s| (s.floorheight, s.ceilingheight)));
        let sides = world.level.sides.iter();
        self.offsets.clear();
        self.offsets.extend(sides.map(|side| side.textureoffset));
    }

    /// Where a thing was. `None` if it is new, or was put where it is
    /// without a way in between. The slot of a thing that is gone is
    /// not given away before the next tic, so the id is not another's.
    fn body(&self, world: &World, id: ThinkerId) -> Option<Place> {
        if world.teleported.contains(&id) {
            return None;
        }
        self.bodies.get(id).copied().flatten()
    }

    /// The eyes of a player, if he still has the body he had.
    fn eyes(&self, world: &World, player: usize) -> Option<Eyes> {
        self.eyes[player].filter(|eyes| world.players[player].mo == Some(eyes.body))
    }
}

impl World {
    /// Where a player looks from between two tics: [`World::view`] when
    /// `fraction` is 1, and what that was before the last tic when it is
    /// 0. What the player has `turned` in the last tic by himself is
    /// seen at once.
    pub fn view_between(
        &self,
        before: &Before,
        player: usize,
        fraction: Fixed,
        turned: Angle,
    ) -> View {
        let now = self.view(player);
        let Some(eyes) = before.eyes(self, player) else {
            return now;
        };
        let Some(was) = before.body(self, eyes.body) else {
            return now;
        };
        View {
            x: was.x.toward(now.x, fraction),
            y: was.y.toward(now.y, fraction),
            z: eyes.viewz.toward(now.z, fraction),
            angle: (was.angle + turned).toward(now.angle, fraction),
            ..now
        }
    }

    /// The same for what a player sees. `scene` is filled anew, so that
    /// one can be kept from frame to frame.
    pub fn scene_between(
        &self,
        before: &Before,
        player: usize,
        fraction: Fixed,
        scene: &mut Scene,
    ) {
        let eyes = before.eyes(self, player);
        self.fill_scene(
            player,
            scene,
            |id, mo| {
                let now = Place::of(mo);
                let was = before.body(self, id);
                was.map_or(now, |was| was.toward(now, fraction))
            },
            |position, (sx, sy)| match eyes {
                Some(eyes) => {
                    let (x, y) = eyes.weapon[position];
                    (x.toward(sx, fraction), y.toward(sy, fraction))
                }
                None => (sx, sy),
            },
        );

        scene.heights.clear();
        scene.offsets.clear();
        // The level has them where they are to be.
        if fraction == FRACUNIT {
            return;
        }
        let sectors = before.heights.iter().zip(&self.level.sectors);
        scene
            .heights
            .extend(sectors.map(|(&(floor, ceiling), now)| {
                (
                    floor.toward(now.floorheight, fraction),
                    ceiling.toward(now.ceilingheight, fraction),
                )
            }));
        let sides = before.offsets.iter().zip(&self.level.sides);
        scene
            .offsets
            .extend(sides.map(|(was, now)| was.toward(now.textureoffset, fraction)));
    }
}
