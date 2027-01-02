//! Frames between two tics. The original draws one for each tic; a
//! display that shows more than 35 a second can have more, in which
//! everything that moves is on its way.
//!
//! What was before a tic is kept here and is only drawn from, never
//! played from: the tics are the same whatever is drawn between them.

use super::Doom;
use crate::angle::Angle;
use crate::fixed::{Fixed, FRACUNIT};
use crate::game::{Game, GameState};
use crate::play::motion::Before;
use crate::play::World;
use crate::render::{Renderer, Scene, View};
use crate::wad::WadError;

/// What the frames after a tic are drawn with.
#[derive(Default)]
pub(super) struct Motion {
    before: Before,
    /// The level as it was noted: when it began and how old it was.
    noted: Option<(i32, i32)>,
    /// Whether the last tic was the next one of that level.
    moved: bool,
    /// Where the pattern of shadows began in the first frame after the
    /// last tic, if there has been one.
    fuzzpos: Option<usize>,
    /// Kept, so that not every frame needs new memory.
    pub(super) scene: Scene,
}

/// The level that is being played: when it began and how old it is.
/// None that has not had its first tic, for the eyes of the players are
/// set there.
fn level(game: &Game) -> Option<(i32, i32)> {
    let world = game.world.as_ref()?;
    let played = game.state == GameState::Level && world.leveltime > 0;
    played.then_some((game.levelstarttic, world.leveltime))
}

impl Motion {
    /// Before a tic.
    pub(super) fn note(&mut self, game: &Game) {
        self.noted = level(game);
        if let (Some(_), Some(world)) = (self.noted, &game.world) {
            self.before.note(world);
        }
    }

    /// After it. Of a level that began in this tic, was loaded, or stood
    /// still, nothing is on its way.
    pub(super) fn ran(&mut self, game: &Game) {
        let next = self.noted.map(|(start, time)| (start, time + 1));
        self.moved = next.is_some() && next == level(game);
        self.fuzzpos = None;
    }

    /// Another game is there than before.
    pub(super) fn forget(&mut self) {
        self.moved = false;
        self.fuzzpos = None;
    }

    /// Where a player looks from, with what he sees in `scene`.
    /// Without a fraction, it is a frame as the original draws it.
    pub(super) fn look(
        &mut self,
        world: &World,
        player: usize,
        fraction: Option<Fixed>,
        renderer: &mut Renderer,
    ) -> View {
        let way = match fraction {
            Some(fraction) if self.moved => fraction,
            _ => FRACUNIT,
        };
        world.scene_between(&self.before, player, way, &mut self.scene);
        if fraction.is_none() {
            return world.view(player);
        }
        // The shadows flicker with the tics, not with the frames.
        renderer.fuzzpos = *self.fuzzpos.get_or_insert(renderer.fuzzpos);
        world.view_between(&self.before, player, way, Angle(0))
    }
}

impl Doom<'_> {
    /// Draws a frame between the last tic and the next one, as
    /// [`Doom::display`] draws one after a tic: `fraction`, from 0 to 1,
    /// says how much of the way from the tic before the last is done.
    /// With 1 everything is where the last tic has put it.
    pub fn display_at(&mut self, fraction: Fixed) -> Result<(), WadError> {
        let fraction = Fixed(fraction.0.clamp(0, FRACUNIT.0));
        self.draw(Some(fraction))
    }

    /// Whether frames between the last tic and the next one would show
    /// anything else than the first. They do not while the game stands
    /// still, when a level has just begun or was loaded, and on all
    /// screens but the view.
    pub fn moves_between_tics(&self) -> bool {
        self.motion.moved && !self.game.automap.active && !self.wiping()
    }
}
