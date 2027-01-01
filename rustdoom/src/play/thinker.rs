//! The list of everything that acts each tic, after `p_tick.c`.
//!
//! The original links its thinkers (things, moving doors, flickering
//! lights) in a ring through a fixed head, `thinkercap`. New ones go on
//! at the end, and the order they run in matters to the outcome of the
//! game. Here the ring is kept by index: slot 0 is the head.

use super::ceiling::Ceiling;
use super::doors::Door;
use super::floor::FloorMove;
use super::lights::{FireFlicker, Glow, LightFlash, Strobe};
use super::mobj::Mobj;
use super::plats::Plat;

/// Names a thinker: its slot in the list.
pub type ThinkerId = usize;

/// What a thinker is.
#[derive(Clone, Debug)]
pub enum Think {
    /// A thing (`P_MobjThinker`).
    Mobj(Box<Mobj>),
    /// `T_FireFlicker`
    FireFlicker(FireFlicker),
    /// `T_LightFlash`
    LightFlash(LightFlash),
    /// `T_StrobeFlash`
    Strobe(Strobe),
    /// `T_Glow`
    Glow(Glow),
    /// `T_VerticalDoor`
    Door(Door),
    /// `T_PlatRaise`
    Plat(Plat),
    /// `T_MoveFloor`
    Floor(FloorMove),
    /// `T_MoveCeiling`
    Ceiling(Ceiling),
}

#[derive(Clone, Debug)]
struct Slot {
    prev: ThinkerId,
    next: ThinkerId,
    /// Set by `remove`; the slot is freed when the list next runs.
    removed: bool,
    think: Option<Think>,
}

/// The thinkers of a level, in the order they run.
#[derive(Clone, Debug)]
pub struct Thinkers {
    slots: Vec<Slot>,
    free: Vec<ThinkerId>,
    /// Things taken out of the list that something may still refer to.
    /// They can be read, and their slots are not given away.
    retired: Vec<ThinkerId>,
}

const CAP: ThinkerId = 0;

impl Default for Thinkers {
    fn default() -> Self {
        Thinkers::new()
    }
}

impl Thinkers {
    /// `P_InitThinkers`
    pub fn new() -> Thinkers {
        Thinkers {
            slots: vec![Slot {
                prev: CAP,
                next: CAP,
                removed: false,
                think: None,
            }],
            free: Vec::new(),
            retired: Vec::new(),
        }
    }

    /// `P_AddThinker`: adds a new thinker at the end of the list.
    pub fn add(&mut self, think: Think) -> ThinkerId {
        let last = self.slots[CAP].prev;
        let slot = Slot {
            prev: last,
            next: CAP,
            removed: false,
            think: Some(think),
        };

        let id = match self.free.pop() {
            Some(id) => {
                self.slots[id] = slot;
                id
            }
            None => {
                self.slots.push(slot);
                self.slots.len() - 1
            }
        };

        self.slots[last].next = id;
        self.slots[CAP].prev = id;
        id
    }

    /// `P_RemoveThinker`: deallocation is lazy; it will not actually be
    /// freed until its thinking turn comes up.
    pub fn remove(&mut self, id: ThinkerId) {
        self.slots[id].removed = true;
    }

    /// The first thinker of the list.
    pub fn first(&self) -> Option<ThinkerId> {
        self.next(CAP)
    }

    /// The thinker after this one.
    pub fn next(&self, id: ThinkerId) -> Option<ThinkerId> {
        match self.slots[id].next {
            CAP => None,
            next => Some(next),
        }
    }

    /// Every thinker in running order, those marked as removed too.
    pub fn ids(&self) -> impl Iterator<Item = ThinkerId> + '_ {
        let mut at = CAP;
        std::iter::from_fn(move || {
            at = self.slots[at].next;
            (at != CAP).then_some(at)
        })
    }

    pub fn is_removed(&self, id: ThinkerId) -> bool {
        self.slots[id].removed
    }

    /// Takes a removed thinker out of the list and frees its slot, as
    /// `P_RunThinkers` does when it comes to one. Returns the thinker
    /// that followed it.
    pub fn unlink(&mut self, id: ThinkerId) -> Option<ThinkerId> {
        let next = self.take_out(id);
        self.slots[id].think = None;
        self.free.push(id);
        next
    }

    /// As `unlink`, but for a thing that others may still refer to, as
    /// a monster does to its dead target. The original frees its
    /// memory, and goes on reading there what the thing last was. Here
    /// it stays in its slot until `release_retired` finds that nothing
    /// refers to it.
    pub fn retire(&mut self, id: ThinkerId) -> Option<ThinkerId> {
        let next = self.take_out(id);
        self.retired.push(id);
        next
    }

    fn take_out(&mut self, id: ThinkerId) -> Option<ThinkerId> {
        let (prev, next) = (self.slots[id].prev, self.slots[id].next);
        self.slots[next].prev = prev;
        self.slots[prev].next = next;
        (next != CAP).then_some(next)
    }

    /// Frees the slots of the retired things that neither `roots` nor
    /// any other thing still refers to.
    pub fn release_retired(&mut self, roots: impl Iterator<Item = ThinkerId>) {
        if self.retired.is_empty() {
            return;
        }

        let mut referred = vec![false; self.slots.len()];
        let mut mark = |id: Option<ThinkerId>| {
            // A reference kept from the level before may be past the end.
            if let Some(mark) = id.and_then(|id| referred.get_mut(id)) {
                *mark = true;
            }
        };
        roots.for_each(|id| mark(Some(id)));
        for slot in &self.slots {
            if let Some(Think::Mobj(mobj)) = &slot.think {
                mark(mobj.target);
                mark(mobj.tracer);
            }
        }

        let (kept, released): (Vec<_>, Vec<_>) = self.retired.iter().partition(|&&id| referred[id]);
        self.retired = kept;
        for id in released {
            self.slots[id].think = None;
            self.free.push(id);
        }
    }

    pub fn get(&self, id: ThinkerId) -> Option<&Think> {
        self.slots.get(id)?.think.as_ref()
    }

    /// A thing, if that is what the thinker is. One that was removed
    /// can be read for as long as something refers to it.
    pub fn get_mobj(&self, id: ThinkerId) -> Option<&Mobj> {
        match self.get(id) {
            Some(Think::Mobj(mobj)) => Some(mobj),
            _ => None,
        }
    }

    /// Puts a thinker back into its slot after it has run.
    pub fn set(&mut self, id: ThinkerId, think: Think) {
        self.slots[id].think = Some(think);
    }

    pub fn get_mut(&mut self, id: ThinkerId) -> Option<&mut Think> {
        self.slots.get_mut(id)?.think.as_mut()
    }

    /// The thing in this slot.
    ///
    /// # Panics
    ///
    /// If the slot holds no thing.
    pub fn mobj(&self, id: ThinkerId) -> &Mobj {
        match self.get(id) {
            Some(Think::Mobj(mobj)) => mobj,
            _ => panic!("thinker {id} is not a thing"),
        }
    }

    /// As `mobj`, to change it.
    pub fn mobj_mut(&mut self, id: ThinkerId) -> &mut Mobj {
        match self.get_mut(id) {
            Some(Think::Mobj(mobj)) => mobj,
            _ => panic!("thinker {id} is not a thing"),
        }
    }

    /// The things of the list in running order, with their ids.
    pub fn mobjs(&self) -> impl Iterator<Item = (ThinkerId, &Mobj)> + '_ {
        self.ids()
            .filter(|&id| !self.is_removed(id))
            .filter_map(|id| match self.get(id) {
                Some(Think::Mobj(mobj)) => Some((id, &**mobj)),
                _ => None,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::info::MT_PLAYER;

    fn thing() -> Think {
        Think::Mobj(Box::new(Mobj::blank(MT_PLAYER)))
    }

    #[test]
    fn runs_in_the_order_added() {
        let mut list = Thinkers::new();
        let a = list.add(thing());
        let b = list.add(thing());
        let c = list.add(thing());
        assert_eq!(list.ids().collect::<Vec<_>>(), vec![a, b, c]);
    }

    #[test]
    fn a_removed_thinker_stays_until_unlinked() {
        let mut list = Thinkers::new();
        let a = list.add(thing());
        let b = list.add(thing());
        let c = list.add(thing());

        list.remove(b);
        assert_eq!(list.ids().count(), 3);
        assert_eq!(list.mobjs().count(), 2);

        assert_eq!(list.unlink(b), Some(c));
        assert_eq!(list.ids().collect::<Vec<_>>(), vec![a, c]);

        // The freed slot is used again, at the end of the list.
        let d = list.add(thing());
        assert_eq!(d, b);
        assert_eq!(list.ids().collect::<Vec<_>>(), vec![a, c, d]);
    }
}
