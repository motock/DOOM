//! The parts of the simulation that are not written yet.
//!
//! Each does nothing but note that it was wanted, so that a game can
//! run on past it and a test can tell how far the game was complete.

use super::thinker::ThinkerId;
use super::World;
use crate::info::Action;

impl World {
    /// Notes that something was wanted that is not written yet.
    pub(super) fn unported(&mut self, what: &'static str) {
        if !self.unported.iter().any(|&(name, _)| name == what) {
            self.unported.push((what, self.leveltime));
        }
    }

    /// `P_DamageMobj` (`p_inter.c`)
    pub(super) fn damage_mobj(
        &mut self,
        _target: ThinkerId,
        _inflictor: Option<ThinkerId>,
        _source: Option<ThinkerId>,
        _damage: i32,
    ) {
        self.unported("P_DamageMobj");
    }

    /// `P_TouchSpecialThing` (`p_inter.c`): picking things up.
    pub(super) fn touch_special_thing(&mut self, _special: ThinkerId, _toucher: ThinkerId) {
        self.unported("P_TouchSpecialThing");
    }

    /// `P_CrossSpecialLine` (`p_spec.c`): walking over a trigger.
    pub(super) fn cross_special_line(&mut self, _line: usize, _side: i32, _thing: ThinkerId) {
        self.unported("P_CrossSpecialLine");
    }

    /// `P_UseSpecialLine` (`p_switch.c`): doors and switches.
    pub(super) fn use_special_line(&mut self, _thing: ThinkerId, _line: usize, _side: i32) {
        self.unported("P_UseSpecialLine");
    }

    /// `P_PlayerInSpecialSector` (`p_spec.c`): damaging floors and
    /// secrets.
    pub(super) fn player_in_special_sector(&mut self, _player: usize) {
        self.unported("P_PlayerInSpecialSector");
    }

    /// `P_UpdateSpecials` (`p_spec.c`): animated walls and floors,
    /// buttons popping back.
    pub(super) fn update_specials(&mut self) {}

    /// `P_NoiseAlert` (`p_enemy.c`): monsters hear a shot.
    pub(super) fn noise_alert(&mut self, _target: ThinkerId, _emitter: ThinkerId) {
        self.unported("P_NoiseAlert");
    }

    /// What a state of a thing does: the `A_` functions of
    /// `p_enemy.c`.
    pub(super) fn mobj_action(&mut self, action: Action, _mobj: ThinkerId) {
        match action {
            Action::Look => self.unported("A_Look"),
            Action::Chase => self.unported("A_Chase"),
            _ => self.unported("a thing's action"),
        }
    }
}
