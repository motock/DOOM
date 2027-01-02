//! Frames between two tics. The original draws one for each tic; a
//! display that shows more than 35 a second can have more, in which
//! everything that moves is on its way.
//!
//! What was before a tic is kept here and is only drawn from, never
//! played from: the tics are the same whatever is drawn between them.
//!
//! The frames are behind the game by the part of the way that is not
//! done. For what the player does with the mouse that would be felt, so
//! his view does not wait for it: a turn is seen with the next frame,
//! before the command that it goes into is made and run. When it is
//! run, the view is there already, and is not turned again.

use std::collections::VecDeque;

use super::Doom;
use crate::angle::Angle;
use crate::fixed::{Fixed, FRACUNIT};
use crate::game::{Event, Game, GameState};
use crate::info::MF_JUSTATTACKED;
use crate::net::game::MAXAHEAD;
use crate::play::motion::Before;
use crate::play::player::PlayerState;
use crate::render::{Scene, View};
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
    /// The turns by the mouse in the commands that were made and are
    /// still to be run, each with the number of tics it is for. Over a
    /// network there can be some.
    turns: VecDeque<(Angle, i32)>,
    /// The turn by the mouse in the last tic.
    turned: Angle,
    /// What the mouse has done since the last command was made: the
    /// buttons held, and how far it has moved.
    mouse: Option<(i32, i32, i32)>,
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

/// Whether the commands of the player at this computer turn him: what
/// `P_PlayerThink` asks before it moves him.
fn can_turn(game: &Game) -> bool {
    let Some(world) = &game.world else {
        return false;
    };
    let player = &world.players[game.consoleplayer];
    let body = player.mo.and_then(|mo| world.thinkers.get_mobj(mo));
    // A demo has other commands, or rounds them when it is recorded.
    !(game.paused || game.demoplayback || game.demorecording)
        && player.playerstate == PlayerState::Live
        && body.is_some_and(|mo| mo.reactiontime == 0 && mo.flags & MF_JUSTATTACKED == 0)
}

/// The `angleturn` of a command as an angle.
fn turn_angle(turn: i16) -> Angle {
    Angle((turn as i32 as u32) << 16)
}

impl Motion {
    /// A command was made, for so many tics, in which the mouse turns
    /// the player so far.
    fn made(&mut self, turn: i16, tics: i32) {
        self.turns.push_back((turn_angle(turn), tics));
    }

    /// The turn by the mouse in the command of the tic that is run.
    fn take_turn(&mut self) -> Angle {
        let Some((turn, tics)) = self.turns.front_mut() else {
            return Angle(0);
        };
        let turn = *turn;
        *tics -= 1;
        if *tics <= 0 {
            self.turns.pop_front();
        }
        turn
    }

    /// Before a tic.
    pub(super) fn note(&mut self, game: &Game) {
        let turn = self.take_turn();
        self.turned = if can_turn(game) { turn } else { Angle(0) };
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
        self.turns.clear();
        self.mouse = None;
    }

    /// The turn by the mouse that the level does not know of yet.
    fn ahead(&self, game: &Game) -> Angle {
        if !can_turn(game) {
            return Angle(0);
        }
        let mut ahead = Angle(0);
        for &(turn, tics) in &self.turns {
            ahead += Angle(turn.0.wrapping_mul(tics as u32));
        }
        // The menu has the mouse while it is up.
        if let (Some((_, x, _)), false) = (self.mouse, game.menuactive) {
            let tics = game.consistancy.ticdup as u32;
            ahead += Angle(turn_angle(game.input.mouse_turn(x)).0.wrapping_mul(tics));
        }
        ahead
    }
}

impl Doom<'_> {
    /// The command that was just made will be run for so many tics.
    pub(crate) fn command_made(&mut self, tics: i32) {
        self.motion.made(self.game.input.mouseturn, tics);
    }

    /// Says what the mouse does, as often as it does something: the
    /// buttons that are held, and how far it has moved since this was
    /// last called, in the numbers of [`Event::Mouse`]. All of it up to
    /// the next command goes into that as one event, since the game
    /// keeps only the last. Until then [`Doom::display_at`] shows the
    /// turn that will come of it.
    pub fn move_mouse(&mut self, buttons: i32, x: i32, y: i32) {
        let (_, oldx, oldy) = self.motion.mouse.unwrap_or_default();
        self.motion.mouse = Some((buttons, oldx.wrapping_add(x), oldy.wrapping_add(y)));
    }

    /// Posts what the mouse has done, for the command that is made next.
    /// While the others of a network game are waited for and no more
    /// commands can be made, it is kept.
    pub(super) fn post_mouse(&mut self) {
        if self.motion.turns.len() >= MAXAHEAD {
            return;
        }
        if let Some((buttons, x, y)) = self.motion.mouse.take() {
            self.post_event(Event::Mouse { buttons, x, y });
        }
    }

    /// Where the player on the screen looks from in the frame of
    /// [`Doom::display_at`], if there is a level.
    pub fn view_at(&self, fraction: Fixed) -> Option<View> {
        let world = self.game.world.as_ref()?;
        let motion = &self.motion;
        let player = self.game.displayplayer;
        let way = if motion.moved { fraction } else { FRACUNIT };
        if player != self.game.consoleplayer {
            return Some(world.view_between(&motion.before, player, way, Angle(0)));
        }
        let mut view = world.view_between(&motion.before, player, way, motion.turned);
        view.angle += motion.ahead(&self.game);
        Some(view)
    }

    /// Prepares the view and, in `motion.scene`, what is seen. Without a
    /// fraction, it is a frame as the original draws it.
    pub(super) fn look(&mut self, fraction: Option<Fixed>) -> View {
        let player = self.game.displayplayer;
        let view = match fraction {
            Some(fraction) => self.view_at(fraction),
            None => self.game.world.as_ref().map(|world| world.view(player)),
        };
        let motion = &mut self.motion;
        let way = match fraction {
            Some(fraction) if motion.moved => fraction,
            _ => FRACUNIT,
        };
        if let Some(world) = &self.game.world {
            world.scene_between(&motion.before, player, way, &mut motion.scene);
        }
        if fraction.is_some() {
            // The shadows flicker with the tics, not with the frames.
            let fuzzpos = &mut self.renderer.fuzzpos;
            *fuzzpos = *motion.fuzzpos.get_or_insert(*fuzzpos);
        }
        view.expect("a level is being played")
    }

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
