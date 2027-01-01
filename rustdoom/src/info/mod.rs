//! States and kinds of things, after `info.h` and `info.c`.
//!
//! Every thing in the game (a monster, a rocket, a lamp, a puff of
//! smoke) is of a kind described by a `MobjInfo`, and at any moment is
//! in one of 967 states. A `State` says which sprite frame to show,
//! for how many tics, what to do on entering it, and which state
//! follows.

mod tables;

pub use tables::*;

/// One step in the life of a thing.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct State {
    /// Which sprite, as an index into `SPRNAMES`.
    pub sprite: usize,
    /// Which frame of it. With `FF_FULLBRIGHT` set it is drawn lit.
    pub frame: i32,
    /// How many tics the state lasts. -1 means for ever.
    pub tics: i32,
    pub action: Action,
    pub nextstate: usize,
    pub misc1: i32,
    pub misc2: i32,
}

/// Set in a state's frame when it is drawn at full brightness.
pub const FF_FULLBRIGHT: i32 = 0x8000;
/// The part of a state's frame that is the frame number.
pub const FF_FRAMEMASK: i32 = 0x7fff;

/// A kind of thing.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct MobjInfo {
    /// The number maps use for this kind, or -1.
    pub doomednum: i32,
    pub spawnstate: usize,
    pub spawnhealth: i32,
    pub seestate: usize,
    pub seesound: usize,
    pub reactiontime: i32,
    pub attacksound: usize,
    pub painstate: usize,
    pub painchance: i32,
    pub painsound: usize,
    pub meleestate: usize,
    pub missilestate: usize,
    pub deathstate: usize,
    pub xdeathstate: usize,
    pub deathsound: usize,
    pub speed: i32,
    pub radius: i32,
    pub height: i32,
    pub mass: i32,
    pub damage: i32,
    pub activesound: usize,
    pub flags: i32,
    pub raisestate: usize,
}

// Flags of a thing (`mobjflag_t`).
/// Call P_SpecialThing when touched.
pub const MF_SPECIAL: i32 = 1;
/// Blocks.
pub const MF_SOLID: i32 = 2;
/// Can be hit.
pub const MF_SHOOTABLE: i32 = 4;
/// Don't use the sector links (invisible but touchable).
pub const MF_NOSECTOR: i32 = 8;
/// Don't use the blocklinks (inert but displayable).
pub const MF_NOBLOCKMAP: i32 = 16;
/// Not to be activated by sound, deaf monster.
pub const MF_AMBUSH: i32 = 32;
/// Will try to attack right back.
pub const MF_JUSTHIT: i32 = 64;
/// Will take at least one step before attacking.
pub const MF_JUSTATTACKED: i32 = 128;
/// On level spawning (initial position), hang from ceiling instead of
/// stand on floor.
pub const MF_SPAWNCEILING: i32 = 256;
/// Don't apply gravity (every tic), that is, object will float,
/// keeping current height or changing it actively.
pub const MF_NOGRAVITY: i32 = 512;
/// This allows jumps from high places.
pub const MF_DROPOFF: i32 = 0x400;
/// For players, will pick up items.
pub const MF_PICKUP: i32 = 0x800;
/// Player cheat.
pub const MF_NOCLIP: i32 = 0x1000;
/// Player: keep info about sliding along walls.
pub const MF_SLIDE: i32 = 0x2000;
/// Allow moves to any height, no gravity. For active floaters, e.g.
/// cacodemons, pain elementals.
pub const MF_FLOAT: i32 = 0x4000;
/// Don't cross lines or look at heights on teleport.
pub const MF_TELEPORT: i32 = 0x8000;
/// Don't hit same species, explode on block. Player missiles as well
/// as fireballs of various kinds.
pub const MF_MISSILE: i32 = 0x10000;
/// Dropped by a demon, not level spawned. E.g. ammo clips dropped by
/// dying former humans.
pub const MF_DROPPED: i32 = 0x20000;
/// Use fuzzy draw (shadow demons or spectres), temporary player
/// invisibility powerup.
pub const MF_SHADOW: i32 = 0x40000;
/// Flag: don't bleed when shot (use puff), barrels and shootable
/// furniture shall not bleed.
pub const MF_NOBLOOD: i32 = 0x80000;
/// Don't stop moving halfway off a step, that is, have dead bodies
/// slide down all the way.
pub const MF_CORPSE: i32 = 0x100000;
/// Floating to a height for a move, don't auto float to target's
/// height.
pub const MF_INFLOAT: i32 = 0x200000;
/// On kill, count this enemy object towards intermission kill total.
/// Happy gathering.
pub const MF_COUNTKILL: i32 = 0x400000;
/// On picking up, count this item object towards intermission item
/// total.
pub const MF_COUNTITEM: i32 = 0x800000;
/// Special handling: skull in flight. Neither a cacodemon nor a
/// missile.
pub const MF_SKULLFLY: i32 = 0x1000000;
/// Don't spawn this object in death match mode (e.g. key cards).
pub const MF_NOTDMATCH: i32 = 0x2000000;
/// Player sprites in multiplayer modes are modified using an internal
/// color lookup table for re-indexing.
pub const MF_TRANSLATION: i32 = 0xc000000;
/// Hmm ???.
pub const MF_TRANSSHIFT: i32 = 26;

/// What a state does when a thing enters it: the `A_` functions of
/// `p_enemy.c` and `p_pspr.c`.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Action {
    None,
    BFGSpray,
    BFGsound,
    BabyMetal,
    BossDeath,
    BrainAwake,
    BrainDie,
    BrainExplode,
    BrainPain,
    BrainScream,
    BrainSpit,
    BruisAttack,
    BspiAttack,
    CPosAttack,
    CPosRefire,
    Chase,
    CheckReload,
    CloseShotgun2,
    CyberAttack,
    Explode,
    FaceTarget,
    Fall,
    FatAttack1,
    FatAttack2,
    FatAttack3,
    FatRaise,
    Fire,
    FireBFG,
    FireCGun,
    FireCrackle,
    FireMissile,
    FirePistol,
    FirePlasma,
    FireShotgun,
    FireShotgun2,
    GunFlash,
    HeadAttack,
    Hoof,
    KeenDie,
    Light0,
    Light1,
    Light2,
    LoadShotgun2,
    Look,
    Lower,
    Metal,
    OpenShotgun2,
    Pain,
    PainAttack,
    PainDie,
    PlayerScream,
    PosAttack,
    Punch,
    Raise,
    ReFire,
    SPosAttack,
    SargAttack,
    Saw,
    Scream,
    SkelFist,
    SkelMissile,
    SkelWhoosh,
    SkullAttack,
    SpawnFly,
    SpawnSound,
    SpidRefire,
    StartFire,
    Tracer,
    TroopAttack,
    VileAttack,
    VileChase,
    VileStart,
    VileTarget,
    WeaponReady,
    XScream,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_sizes() {
        assert_eq!((NUMSPRITES, NUMSTATES, NUMMOBJTYPES), (138, 967, 137));
        assert_eq!(SPRNAMES[SPR_TROO], "TROO");
        assert_eq!(SPRNAMES[NUMSPRITES - 1], "TLP2");
    }

    #[test]
    fn the_player_and_the_imp() {
        let player = &MOBJINFO[MT_PLAYER];
        assert_eq!(
            (player.doomednum, player.spawnhealth, player.painchance),
            (-1, 100, 255)
        );
        assert_eq!((player.radius, player.height), (16 << 16, 56 << 16));
        assert_eq!(
            player.flags,
            MF_SOLID | MF_SHOOTABLE | MF_DROPOFF | MF_PICKUP | MF_NOTDMATCH
        );

        let imp = &MOBJINFO[MT_TROOP];
        assert_eq!(
            (imp.doomednum, imp.spawnhealth, imp.seestate),
            (3001, 60, S_TROO_RUN1)
        );
        assert_eq!(STATES[S_TROO_ATK3].action, Action::TroopAttack);
    }

    #[test]
    fn every_state_leads_to_a_state() {
        for state in &STATES {
            assert!(state.nextstate < NUMSTATES);
            assert!(state.sprite < NUMSPRITES);
        }
    }
}
