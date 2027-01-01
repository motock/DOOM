//! The parts of the simulation that are not written yet.
//!
//! Each does nothing but note that it was wanted, so that a game can
//! run on past it and a test can tell how far the game was complete.

use super::World;

impl World {
    /// Notes that something was wanted that is not written yet.
    pub(super) fn unported(&mut self, what: &'static str) {
        if !self.unported.iter().any(|&(name, _)| name == what) {
            self.unported.push((what, self.leveltime));
        }
    }
}
