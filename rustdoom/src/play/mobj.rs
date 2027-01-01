//! Things in the map, after `p_mobj.h` and `p_mobj.c`.

use super::thinker::ThinkerId;
use crate::angle::Angle;
use crate::fixed::Fixed;
use crate::info::{MobjInfo, MOBJINFO};
use crate::level::MapThing;

/// Asks `spawn_mobj` to put the thing on the floor.
pub const ONFLOORZ: Fixed = Fixed::MIN;
/// Asks `spawn_mobj` to hang the thing from the ceiling.
pub const ONCEILINGZ: Fixed = Fixed::MAX;

/// The flag of a map thing that makes a monster deaf.
pub const MTF_AMBUSH: i16 = 8;

/// A thing in the map (`mobj_t`): a player, a monster, a missile, an
/// item, a decoration.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Mobj {
    // Info for drawing: position.
    pub x: Fixed,
    pub y: Fixed,
    pub z: Fixed,

    /// More list: links in sector (if needed).
    pub snext: Option<ThinkerId>,
    pub sprev: Option<ThinkerId>,

    // More drawing info: to determine current sprite.
    /// Orientation.
    pub angle: Angle,
    /// Used to find patch_t and flip value.
    pub sprite: usize,
    /// Might be ORed with FF_FULLBRIGHT.
    pub frame: i32,

    /// Interaction info, by BLOCKMAP. Links in blocks (if needed).
    pub bnext: Option<ThinkerId>,
    pub bprev: Option<ThinkerId>,

    pub subsector: usize,

    /// The closest interval over all contacted sectors.
    pub floorz: Fixed,
    pub ceilingz: Fixed,

    /// For movement checking.
    pub radius: Fixed,
    pub height: Fixed,

    /// Momentums, used to update position.
    pub momx: Fixed,
    pub momy: Fixed,
    pub momz: Fixed,

    /// If == validcount, already checked.
    pub validcount: i32,

    /// The kind of thing: an index into `MOBJINFO`.
    pub kind: usize,

    /// State tic counter.
    pub tics: i32,
    /// An index into `STATES`.
    pub state: usize,
    pub flags: i32,
    pub health: i32,

    /// Movement direction, movement generation (zig-zagging). 0-7.
    pub movedir: i32,
    /// When 0, select a new dir.
    pub movecount: i32,

    /// Thing being chased/attacked (or `None`), also the originator for
    /// missiles.
    pub target: Option<ThinkerId>,

    /// Reaction time: if non 0, don't attack yet. Used by player to
    /// freeze a bit after teleporting.
    pub reactiontime: i32,

    /// If >0, the target will be chased no matter what (even if shot).
    pub threshold: i32,

    /// Additional info record for player avatars only: which player.
    pub player: Option<usize>,

    /// Player number last looked for.
    pub lastlook: i32,

    /// For nightmare respawn.
    pub spawnpoint: MapThing,

    /// Thing being chased/attacked for tracers.
    pub tracer: Option<ThinkerId>,
}

impl Mobj {
    /// A thing of this kind with everything else zero, as
    /// `P_SpawnMobj` starts from.
    pub fn blank(kind: usize) -> Mobj {
        Mobj {
            x: Fixed::ZERO,
            y: Fixed::ZERO,
            z: Fixed::ZERO,
            snext: None,
            sprev: None,
            angle: Angle(0),
            sprite: 0,
            frame: 0,
            bnext: None,
            bprev: None,
            subsector: 0,
            floorz: Fixed::ZERO,
            ceilingz: Fixed::ZERO,
            radius: Fixed::ZERO,
            height: Fixed::ZERO,
            momx: Fixed::ZERO,
            momy: Fixed::ZERO,
            momz: Fixed::ZERO,
            validcount: 0,
            kind,
            tics: 0,
            state: 0,
            flags: 0,
            health: 0,
            movedir: 0,
            movecount: 0,
            target: None,
            reactiontime: 0,
            threshold: 0,
            player: None,
            lastlook: 0,
            spawnpoint: MapThing {
                x: 0,
                y: 0,
                angle: 0,
                kind: 0,
                options: 0,
            },
            tracer: None,
        }
    }

    /// What kind of thing this is.
    pub fn info(&self) -> &'static MobjInfo {
        &MOBJINFO[self.kind]
    }
}
