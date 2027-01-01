//! The player, after `d_player.h`, `doomdef.h` and `d_items.c`.

use super::thinker::ThinkerId;
use crate::fixed::Fixed;
use crate::info::*;

pub const MAXPLAYERS: usize = 4;
pub const MAXHEALTH: i32 = 100;
/// How far above its feet a player's eyes are.
pub const VIEWHEIGHT: Fixed = Fixed::from_int(41);

// Key cards.
pub const IT_BLUECARD: usize = 0;
pub const IT_YELLOWCARD: usize = 1;
pub const IT_REDCARD: usize = 2;
pub const IT_BLUESKULL: usize = 3;
pub const IT_YELLOWSKULL: usize = 4;
pub const IT_REDSKULL: usize = 5;
pub const NUMCARDS: usize = 6;

// Weapons.
pub const WP_FIST: usize = 0;
pub const WP_PISTOL: usize = 1;
pub const WP_SHOTGUN: usize = 2;
pub const WP_CHAINGUN: usize = 3;
pub const WP_MISSILE: usize = 4;
pub const WP_PLASMA: usize = 5;
pub const WP_BFG: usize = 6;
pub const WP_CHAINSAW: usize = 7;
pub const WP_SUPERSHOTGUN: usize = 8;
pub const NUMWEAPONS: usize = 9;
/// No pending weapon change.
pub const WP_NOCHANGE: usize = 10;

// Ammunition.
/// Pistol / chaingun ammo.
pub const AM_CLIP: usize = 0;
/// Shotgun / double barreled shotgun.
pub const AM_SHELL: usize = 1;
/// Plasma rifle, BFG.
pub const AM_CELL: usize = 2;
/// Missile launcher.
pub const AM_MISL: usize = 3;
pub const NUMAMMO: usize = 4;
/// Unlimited for chainsaw / fist.
pub const AM_NOAMMO: usize = 5;

/// The most a player can carry of each kind of ammunition.
pub const MAXAMMO: [i32; NUMAMMO] = [200, 50, 300, 50];
/// How much a clip of each kind holds.
pub const CLIPAMMO: [i32; NUMAMMO] = [10, 4, 20, 1];

// Power ups.
pub const PW_INVULNERABILITY: usize = 0;
pub const PW_STRENGTH: usize = 1;
pub const PW_INVISIBILITY: usize = 2;
pub const PW_IRONFEET: usize = 3;
pub const PW_ALLMAP: usize = 4;
pub const PW_INFRARED: usize = 5;
pub const NUMPOWERS: usize = 6;

// Cheats.
/// No clipping, walk through barriers.
pub const CF_NOCLIP: i32 = 1;
/// No damage, no health loss.
pub const CF_GODMODE: i32 = 2;
/// Not really a cheat, just a debug aid.
pub const CF_NOMOMENTUM: i32 = 4;

// The overlays drawn over the view.
pub const PS_WEAPON: usize = 0;
pub const PS_FLASH: usize = 1;
pub const NUMPSPRITES: usize = 2;

/// What a player is doing in the game.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum PlayerState {
    /// Playing or camping.
    #[default]
    Live,
    /// Dead on the ground, view follows killer.
    Dead,
    /// Ready to restart/respawn???
    Reborn,
}

/// The states a weapon goes through.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct WeaponInfo {
    pub ammo: usize,
    pub upstate: usize,
    pub downstate: usize,
    pub readystate: usize,
    pub atkstate: usize,
    pub flashstate: usize,
}

const fn weapon(
    ammo: usize,
    upstate: usize,
    downstate: usize,
    readystate: usize,
    atkstate: usize,
    flashstate: usize,
) -> WeaponInfo {
    WeaponInfo {
        ammo,
        upstate,
        downstate,
        readystate,
        atkstate,
        flashstate,
    }
}

pub static WEAPONINFO: [WeaponInfo; NUMWEAPONS] = [
    // fist
    weapon(AM_NOAMMO, S_PUNCHUP, S_PUNCHDOWN, S_PUNCH, S_PUNCH1, S_NULL),
    // pistol
    weapon(
        AM_CLIP,
        S_PISTOLUP,
        S_PISTOLDOWN,
        S_PISTOL,
        S_PISTOL1,
        S_PISTOLFLASH,
    ),
    // shotgun
    weapon(
        AM_SHELL,
        S_SGUNUP,
        S_SGUNDOWN,
        S_SGUN,
        S_SGUN1,
        S_SGUNFLASH1,
    ),
    // chaingun
    weapon(
        AM_CLIP,
        S_CHAINUP,
        S_CHAINDOWN,
        S_CHAIN,
        S_CHAIN1,
        S_CHAINFLASH1,
    ),
    // missile launcher
    weapon(
        AM_MISL,
        S_MISSILEUP,
        S_MISSILEDOWN,
        S_MISSILE,
        S_MISSILE1,
        S_MISSILEFLASH1,
    ),
    // plasma rifle
    weapon(
        AM_CELL,
        S_PLASMAUP,
        S_PLASMADOWN,
        S_PLASMA,
        S_PLASMA1,
        S_PLASMAFLASH1,
    ),
    // bfg 9000
    weapon(AM_CELL, S_BFGUP, S_BFGDOWN, S_BFG, S_BFG1, S_BFGFLASH1),
    // chainsaw
    weapon(AM_NOAMMO, S_SAWUP, S_SAWDOWN, S_SAW, S_SAW1, S_NULL),
    // super shotgun
    weapon(
        AM_SHELL,
        S_DSGUNUP,
        S_DSGUNDOWN,
        S_DSGUN,
        S_DSGUN1,
        S_DSGUNFLASH1,
    ),
];

/// What the player's keys and mouse ask for in one tic. Demos and
/// network games are made of these.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub struct TicCmd {
    /// *2048 for move
    pub forwardmove: i8,
    /// *2048 for move
    pub sidemove: i8,
    /// <<16 for angle delta
    pub angleturn: i16,
    /// Checks for net game.
    pub consistancy: i16,
    pub chatchar: u8,
    pub buttons: u8,
}

/// An overlay sprite: the weapon or its muzzle flash.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub struct PspDef {
    /// `None` means not active.
    pub state: Option<usize>,
    pub tics: i32,
    pub sx: Fixed,
    pub sy: Fixed,
}

/// A player (`player_t`).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Player {
    /// The player's thing in the map.
    pub mo: Option<ThinkerId>,
    pub playerstate: PlayerState,
    pub cmd: TicCmd,

    /// Focal origin above r.z.
    pub viewz: Fixed,
    /// Base height above floor for viewz.
    pub viewheight: Fixed,
    /// Bob/squat speed.
    pub deltaviewheight: Fixed,
    /// Bounded/scaled total momentum.
    pub bob: Fixed,

    /// This is only used between levels, mo->health is used during
    /// levels.
    pub health: i32,
    pub armorpoints: i32,
    /// Armor type is 0-2.
    pub armortype: i32,

    /// Power ups. invinc and invis are tic counters.
    pub powers: [i32; NUMPOWERS],
    pub cards: [bool; NUMCARDS],
    pub backpack: bool,

    /// Frags, kills of other players.
    pub frags: [i32; MAXPLAYERS],
    pub readyweapon: usize,
    /// Is `WP_NOCHANGE` if not changing.
    pub pendingweapon: usize,

    pub weaponowned: [bool; NUMWEAPONS],
    pub ammo: [i32; NUMAMMO],
    pub maxammo: [i32; NUMAMMO],

    /// True if button down last tic.
    pub attackdown: bool,
    pub usedown: bool,

    /// Bit flags, for cheats and debug.
    pub cheats: i32,
    /// Refired shots are less accurate.
    pub refire: i32,

    /// For intermission stats.
    pub killcount: i32,
    pub itemcount: i32,
    pub secretcount: i32,

    /// Hint messages.
    pub message: Option<&'static str>,

    /// For screen flashing (red or bright).
    pub damagecount: i32,
    pub bonuscount: i32,

    /// Who did damage (`None` for floors/ceilings).
    pub attacker: Option<ThinkerId>,

    /// So gun flashes light up areas.
    pub extralight: i32,
    /// Current PLAYPAL, ???  can be set to REDCOLORMAP for pain, etc.
    pub fixedcolormap: i32,
    /// Player skin colorshift, 0-3 for which color to draw player.
    pub colormap: i32,

    /// Overlay view sprites (gun, etc).
    pub psprites: [PspDef; NUMPSPRITES],

    /// True if secret level has been done.
    pub didsecret: bool,
}

impl Player {
    /// `G_PlayerReborn`: called after a player dies; almost everything
    /// is cleared and initialized.
    pub fn reborn(&mut self) {
        let fresh = Player {
            frags: self.frags,
            killcount: self.killcount,
            itemcount: self.itemcount,
            secretcount: self.secretcount,
            // don't do anything immediately
            usedown: true,
            attackdown: true,
            playerstate: PlayerState::Live,
            health: MAXHEALTH,
            readyweapon: WP_PISTOL,
            pendingweapon: WP_PISTOL,
            maxammo: MAXAMMO,
            ..Player::default()
        };
        *self = fresh;
        self.weaponowned[WP_FIST] = true;
        self.weaponowned[WP_PISTOL] = true;
        self.ammo[AM_CLIP] = 50;
    }
}
