//! The parts of the simulation that are not written yet.
//!
//! Each does nothing but note that it was wanted, so that a game can
//! run on past it and a test can tell how far the game was complete.

use super::thinker::ThinkerId;
use super::World;
use crate::info::*;

impl World {
    /// Notes that something was wanted that is not written yet.
    pub(super) fn unported(&mut self, what: &'static str) {
        if !self.unported.iter().any(|&(name, _)| name == what) {
            self.unported.push((what, self.leveltime));
        }
    }

    /// `P_NoiseAlert` (`p_enemy.c`): monsters hear a shot.
    pub(super) fn noise_alert(&mut self, _target: ThinkerId, _emitter: ThinkerId) {
        self.unported("P_NoiseAlert");
    }

    /// What a state of a thing does: the `A_` functions of
    /// `p_enemy.c`.
    pub(super) fn mobj_action(&mut self, action: Action, mobj: ThinkerId) {
        match action {
            // These only make a sound.
            Action::Pain | Action::Scream | Action::XScream | Action::PlayerScream => {}
            // `A_Fall`: actor is on ground, it can be walked over
            Action::Fall => self.thinkers.mobj_mut(mobj).flags &= !MF_SOLID,
            Action::Look => self.unported("A_Look"),
            Action::Chase => self.unported("A_Chase"),
            Action::Explode => self.unported("A_Explode"),
            _ => self.unported("a thing's action"),
        }
    }
}
