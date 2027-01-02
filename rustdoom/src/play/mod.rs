//! The play simulation: everything that happens in a level.
//!
//! After the `p_*.c` files. The state those keep in global variables
//! is held in a `World`.
//!
//! Only what the monsters of DOOM II alone do is missing. Wanting it is
//! noted in `World::unported`; see `todo.rs`.

pub mod ceiling;
pub mod demo;
pub mod doors;
mod enemy;
pub mod floor;
mod inter;
pub mod lights;
pub mod map;
pub mod mobj;
pub mod motion;
pub mod plats;
pub mod player;
mod pspr;
pub mod reborn;
pub mod saveg;
mod sight;
pub mod sound;
pub mod spec;
pub mod switch;
mod telept;
pub mod thinker;
mod tick;
mod todo;
pub mod user;
mod view;

use std::collections::HashMap;

use crate::angle::{Angle, ANG45};
use crate::fixed::{Fixed, FRACUNIT};
use crate::info::*;
use crate::level::{map_lump_name, Level, MapThing, MAPBLOCKSHIFT};
use crate::random::Random;
use crate::rdata::PictureLookup;
use crate::render::point_in_subsector;
use crate::wad::{lump_name, Wad, WadError};

use mobj::{Mobj, ITEMQUESIZE, MTF_AMBUSH, ONCEILINGZ, ONFLOORZ};
use player::{Player, PlayerState, MAXPLAYERS, NUMCARDS, VIEWHEIGHT};
use thinker::{Think, ThinkerId, Thinkers};

/// How hard the game is.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Skill {
    Baby = 0,
    Easy = 1,
    Medium = 2,
    Hard = 3,
    Nightmare = 4,
}

impl Skill {
    /// The skill a demo or a command line gives as a number.
    pub fn from_number(number: i32) -> Option<Skill> {
        Some(match number {
            0 => Skill::Baby,
            1 => Skill::Easy,
            2 => Skill::Medium,
            3 => Skill::Hard,
            4 => Skill::Nightmare,
            _ => return None,
        })
    }
}

/// Which game the data file holds.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum GameMode {
    /// DOOM 1 shareware, E1, M9
    Shareware,
    /// DOOM 1 registered, E3, M27
    Registered,
    /// DOOM 2 retail, E1 M34
    Commercial,
    /// DOOM 1 retail, E4, M36
    Retail,
}

/// What a game is started with.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct GameSettings {
    pub mode: GameMode,
    pub skill: Skill,
    pub episode: i32,
    pub map: i32,
    /// 0 for none, 1 for deathmatch, 2 for the later rules.
    pub deathmatch: i32,
    pub netgame: bool,
    pub nomonsters: bool,
    pub respawnparm: bool,
    pub fastparm: bool,
    pub consoleplayer: usize,
    pub playeringame: [bool; MAXPLAYERS],
}

impl GameSettings {
    /// One player on a map, with nothing special.
    pub fn single_player(mode: GameMode, skill: Skill, episode: i32, map: i32) -> GameSettings {
        GameSettings {
            mode,
            skill,
            episode,
            map,
            deathmatch: 0,
            netgame: false,
            nomonsters: false,
            respawnparm: false,
            fastparm: false,
            consoleplayer: 0,
            playeringame: [true, false, false, false],
        }
    }
}

/// The speeds that a game on "nightmare" or with `-fast` changes, and
/// that the original keeps in its tables from one game to the next.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Speeds {
    /// The tics of the demon's states from running to pain.
    pub sarg_tics: [i32; S_SARG_PAIN2 - S_SARG_RUN1 + 1],
    /// The speeds of the missiles of baron, cacodemon and imp.
    pub bruisershot: i32,
    pub headshot: i32,
    pub troopshot: i32,
}

impl Default for Speeds {
    /// As the tables are at the start of the program.
    fn default() -> Speeds {
        let mut sarg_tics = [0; S_SARG_PAIN2 - S_SARG_RUN1 + 1];
        for (i, tics) in sarg_tics.iter_mut().enumerate() {
            *tics = STATES[S_SARG_RUN1 + i].tics;
        }
        Speeds {
            sarg_tics,
            bruisershot: MOBJINFO[MT_BRUISERSHOT].speed,
            headshot: MOBJINFO[MT_HEADSHOT].speed,
            troopshot: MOBJINFO[MT_TROOPSHOT].speed,
        }
    }
}

impl Speeds {
    /// The part of `G_InitNew` that changes the tables: a game with
    /// `-fast`, or the first on "nightmare" after one that was not,
    /// makes demons and missiles faster, and the first that is not
    /// "nightmare" after one that was makes them slow again. As in the
    /// original, every new game with `-fast` halves the demon's tics
    /// once more.
    pub fn new_game(&mut self, before: Skill, skill: Skill, fastparm: bool) {
        if fastparm || (skill == Skill::Nightmare && before != Skill::Nightmare) {
            for tics in self.sarg_tics.iter_mut() {
                *tics >>= 1;
            }
            self.bruisershot = 20 * FRACUNIT.0;
            self.headshot = 20 * FRACUNIT.0;
            self.troopshot = 20 * FRACUNIT.0;
        } else if skill != Skill::Nightmare && before == Skill::Nightmare {
            for tics in self.sarg_tics.iter_mut() {
                *tics <<= 1;
            }
            self.bruisershot = 15 * FRACUNIT.0;
            self.headshot = 10 * FRACUNIT.0;
            self.troopshot = 10 * FRACUNIT.0;
        }
    }
}

/// What a level takes over from the game before it.
#[derive(Clone, Debug)]
pub struct Carry {
    /// The players: one who is marked as born again starts afresh, the
    /// others keep what they have.
    pub players: [Player; MAXPLAYERS],
    /// The random numbers go on from one level to the next.
    pub rng: Random,
    pub speeds: Speeds,
    /// Maximum volume of a sound effect, 0-15 (`snd_SfxVolume`).
    pub snd_sfx_volume: i32,
    /// Whether sounds are started: see [`World::sound_starts`].
    pub sound_starts: bool,
}

impl Carry {
    /// What the first level of the first game of the program starts
    /// from: `G_InitNew` after nothing.
    pub fn new_game(settings: &GameSettings) -> Carry {
        let mut players: [Player; MAXPLAYERS] = Default::default();
        // force players to be initialized upon first level load
        for player in players.iter_mut() {
            player.playerstate = PlayerState::Reborn;
        }

        let mut speeds = Speeds::default();
        speeds.new_game(Skill::Baby, settings.skill, settings.fastparm);

        Carry {
            snd_sfx_volume: 8,
            sound_starts: true,
            players,
            // M_ClearRandom
            rng: Random::default(),
            speeds,
        }
    }
}

/// A level being played.
#[derive(Clone, Debug)]
pub struct World {
    pub settings: GameSettings,
    pub level: Level,
    pub rng: Random,
    pub thinkers: Thinkers,
    pub players: [Player; MAXPLAYERS],
    pub speeds: Speeds,
    /// The bodies players left behind in a network game.
    pub bodyque: [Option<ThinkerId>; reborn::BODYQUESIZE],
    pub bodyqueslot: usize,

    /// For each sector, the first of the things in it.
    pub thinglists: Vec<Option<ThinkerId>>,
    /// For each square of the blockmap, the first of the things in it.
    pub blocklinks: Vec<Option<ThinkerId>>,

    pub playerstarts: [Option<MapThing>; MAXPLAYERS],
    pub deathmatchstarts: Vec<MapThing>,

    /// Counts up so that a line is looked at once in a sweep that
    /// meets it in several squares of the blockmap.
    pub validcount: i32,
    pub line_validcount: Vec<i32>,
    /// What moving and collision keep between their steps.
    pub mv: map::MoveState,
    /// Whether the player being moved stands on the floor.
    pub onground: bool,
    /// The flat that marks a ceiling as open sky.
    pub skyflatnum: i32,
    /// Whether monsters come back, as at the hardest skill.
    pub respawnmonsters: bool,

    // Items waiting to come back, in the later deathmatch rules.
    pub itemrespawnque: Vec<MapThing>,
    pub itemrespawntime: Vec<i32>,
    pub iquehead: usize,
    pub iquetail: usize,

    /// How many flats there are.
    pub numflats: usize,
    /// The heights of the textures, for floors that rise by one.
    pub textureheight: Vec<Fixed>,
    /// The textures of switches, off and on in turn.
    pub switchlist: Vec<i16>,
    /// Switches waiting to pop back out.
    pub buttonlist: Vec<switch::Button>,
    /// The lines whose walls scroll.
    pub linespeciallist: Vec<usize>,
    /// The lifts and the ceilings in motion, which a line can stop
    /// and start again.
    pub activeplats: Vec<Option<ThinkerId>>,
    pub activeceilings: [Option<ThinkerId>; ceiling::MAXCEILINGS],
    /// Set when the level has been left.
    pub exit: Option<spec::Exit>,

    /// Who made the noise that is spreading through the sectors.
    pub soundtarget: Option<ThinkerId>,
    /// The slope the player's bullets fly at.
    pub bulletslope: Fixed,

    /// Set when the player at the screen dies: the map, if it is up,
    /// is to go away (`AM_Stop`).
    pub am_stop: bool,
    /// The sounds started and stopped, in order, for whoever plays
    /// them to take.
    pub sounds: Vec<sound::SoundEvent>,
    /// Maximum volume of a sound effect, 0-15 (`snd_SfxVolume`).
    pub snd_sfx_volume: i32,
    /// Whether sounds are started at all. Starting one takes a number
    /// from those that do not affect play, so this is told in what
    /// the status bar shows.
    pub sound_starts: bool,
    /// The things that were put somewhere else in the last tic without a
    /// way in between, for whoever draws the way of the others. Nothing
    /// in the play asks for them.
    pub teleported: Vec<ThinkerId>,
    /// Set when the player at the screen is put in the level: the
    /// status bar is to start over (`ST_Start`).
    pub st_start: bool,
    /// What the game wanted that is not written yet, with the level
    /// time it was first wanted at.
    pub unported: Vec<(&'static str, i32)>,

    /// Tics since the level began.
    pub leveltime: i32,
    // For the intermission.
    pub totalkills: i32,
    pub totalitems: i32,
    pub totalsecret: i32,
}

impl World {
    /// Starts a new game on a map, as `G_InitNew` followed by
    /// `G_DoLoadLevel` and `P_SetupLevel`: the random numbers start
    /// over, every player is born again, and the map is loaded and
    /// filled with its things.
    ///
    pub fn new(
        wad: &Wad,
        pictures: &impl PictureLookup,
        settings: GameSettings,
    ) -> Result<World, WadError> {
        World::load(wad, pictures, settings, Carry::new_game(&settings))
    }

    /// `P_SetupLevel`: loads a map and fills it with its things, for
    /// players and random numbers that come from the level before.
    pub fn load(
        wad: &Wad,
        pictures: &impl PictureLookup,
        settings: GameSettings,
        carry: Carry,
    ) -> Result<World, WadError> {
        let name = map_lump_name(
            settings.episode,
            settings.map,
            settings.mode == GameMode::Commercial,
        );
        let level = Level::load(wad, &name, pictures)?;

        let squares = (level.blockmap.width * level.blockmap.height) as usize;
        let mut world = World {
            settings,
            thinglists: vec![None; level.sectors.len()],
            blocklinks: vec![None; squares],
            level,
            rng: carry.rng,
            speeds: carry.speeds,
            bodyque: [None; reborn::BODYQUESIZE],
            bodyqueslot: 0,
            // P_InitThinkers
            thinkers: Thinkers::new(),
            players: carry.players,
            playerstarts: [None; MAXPLAYERS],
            deathmatchstarts: Vec::new(),
            validcount: 1,
            line_validcount: Vec::new(),
            mv: map::MoveState::default(),
            onground: false,
            skyflatnum: pictures.flat_num_for_name(&lump_name("F_SKY1"))?,
            respawnmonsters: settings.skill == Skill::Nightmare || settings.respawnparm,
            itemrespawnque: vec![
                MapThing {
                    x: 0,
                    y: 0,
                    angle: 0,
                    kind: 0,
                    options: 0
                };
                ITEMQUESIZE
            ],
            itemrespawntime: vec![0; ITEMQUESIZE],
            iquehead: 0,
            iquetail: 0,
            numflats: pictures.flat_count(),
            textureheight: pictures.texture_heights(),
            switchlist: switch::init_switch_list(pictures, settings.mode)?,
            buttonlist: vec![switch::Button::default(); switch::MAXBUTTONS],
            linespeciallist: Vec::new(),
            activeplats: vec![None; plats::MAXPLATS],
            activeceilings: [None; ceiling::MAXCEILINGS],
            exit: None,
            soundtarget: None,
            bulletslope: Fixed::ZERO,
            st_start: false,
            am_stop: false,
            sounds: Vec::new(),
            teleported: Vec::new(),
            snd_sfx_volume: carry.snd_sfx_volume,
            sound_starts: carry.sound_starts,
            unported: Vec::new(),
            leveltime: 0,
            totalkills: 0,
            totalitems: 0,
            totalsecret: 0,
        };

        for player in world.players.iter_mut() {
            player.killcount = 0;
            player.secretcount = 0;
            player.itemcount = 0;
            // The body belonged to the level before.
            player.mo = None;
        }

        // Initial height of PointOfView
        // will be set by player think.
        world.players[settings.consoleplayer].viewz = Fixed(1);

        world.line_validcount = vec![0; world.level.lines.len()];

        world.load_things()?;
        world.check_starts()?;

        // if deathmatch, randomly spawn the active players
        if settings.deathmatch != 0 {
            for i in 0..MAXPLAYERS {
                if settings.playeringame[i] {
                    world.players[i].mo = None;
                    world.deathmatch_spawn_player(i);
                }
            }
        }

        // set up world state
        world.spawn_specials()?;

        Ok(world)
    }

    /// `P_LoadThings`: spawns the things of the map.
    fn load_things(&mut self) -> Result<(), WadError> {
        let things = self.level.things.clone();
        for mthing in &things {
            // Do not spawn cool, new monsters if !commercial.
            // As in the original, the first one met ends the loading of
            // things altogether.
            if self.settings.mode != GameMode::Commercial
                && matches!(mthing.kind, 68 | 64 | 88 | 89 | 69 | 67 | 71 | 65 | 66 | 84)
            {
                break;
            }

            self.spawn_map_thing(mthing)?;
        }
        Ok(())
    }

    /// `P_SetThingPosition`: links a thing into both a block and a
    /// subsector based on its x y. Sets thing->subsector properly.
    pub fn set_thing_position(&mut self, id: ThinkerId) {
        let (x, y, flags) = {
            let thing = self.thinkers.mobj(id);
            (thing.x, thing.y, thing.flags)
        };

        // link into subsector
        let ss = point_in_subsector(&self.level, x, y);
        self.thinkers.mobj_mut(id).subsector = ss;

        if flags & MF_NOSECTOR == 0 {
            // invisible things don't go into the sector links
            let sec = self.level.subsectors[ss].sector;
            let first = self.thinglists[sec];

            let thing = self.thinkers.mobj_mut(id);
            thing.sprev = None;
            thing.snext = first;

            if let Some(first) = first {
                self.thinkers.mobj_mut(first).sprev = Some(id);
            }
            self.thinglists[sec] = Some(id);
        }

        // link into blockmap
        if flags & MF_NOBLOCKMAP == 0 {
            // inert things don't need to be in blockmap
            match self.block_of(x, y) {
                Some(block) => {
                    let first = self.blocklinks[block];

                    let thing = self.thinkers.mobj_mut(id);
                    thing.bprev = None;
                    thing.bnext = first;

                    if let Some(first) = first {
                        self.thinkers.mobj_mut(first).bprev = Some(id);
                    }
                    self.blocklinks[block] = Some(id);
                }
                None => {
                    // thing is off the map
                    let thing = self.thinkers.mobj_mut(id);
                    thing.bnext = None;
                    thing.bprev = None;
                }
            }
        }
    }

    /// `P_UnsetThingPosition`: unlinks a thing from block map and
    /// sectors. On each position change, BLOCKMAP and other lookups
    /// maintaining lists of things inside these structures need to be
    /// updated.
    pub fn unset_thing_position(&mut self, id: ThinkerId) {
        let (x, y, flags, snext, sprev, bnext, bprev, subsector) = {
            let t = self.thinkers.mobj(id);
            (
                t.x,
                t.y,
                t.flags,
                t.snext,
                t.sprev,
                t.bnext,
                t.bprev,
                t.subsector,
            )
        };

        if flags & MF_NOSECTOR == 0 {
            // inert things don't need to be in blockmap?
            // unlink from subsector
            if let Some(next) = snext {
                self.thinkers.mobj_mut(next).sprev = sprev;
            }

            match sprev {
                Some(prev) => self.thinkers.mobj_mut(prev).snext = snext,
                None => {
                    let sec = self.level.subsectors[subsector].sector;
                    self.thinglists[sec] = snext;
                }
            }
        }

        if flags & MF_NOBLOCKMAP == 0 {
            // inert things don't need to be in blockmap
            // unlink from block map
            if let Some(next) = bnext {
                self.thinkers.mobj_mut(next).bprev = bprev;
            }

            match bprev {
                Some(prev) => self.thinkers.mobj_mut(prev).bnext = bnext,
                None => {
                    if let Some(block) = self.block_of(x, y) {
                        self.blocklinks[block] = bnext;
                    }
                }
            }
        }
    }

    /// The square of the blockmap a point is in, if it is on the map.
    fn block_of(&self, x: Fixed, y: Fixed) -> Option<usize> {
        let blockmap = &self.level.blockmap;
        let blockx = (x - blockmap.orgx).0 >> MAPBLOCKSHIFT;
        let blocky = (y - blockmap.orgy).0 >> MAPBLOCKSHIFT;

        if blockx >= 0 && blockx < blockmap.width && blocky >= 0 && blocky < blockmap.height {
            Some((blocky * blockmap.width + blockx) as usize)
        } else {
            None
        }
    }

    /// How long a state lasts, which for the demon depends on the
    /// game.
    pub fn state_tics(&self, state: usize) -> i32 {
        if (S_SARG_RUN1..=S_SARG_PAIN2).contains(&state) {
            self.speeds.sarg_tics[state - S_SARG_RUN1]
        } else {
            STATES[state].tics
        }
    }

    /// How fast a kind of thing moves, which for three missiles
    /// depends on the game.
    pub fn speed_of(&self, kind: usize) -> i32 {
        match kind {
            MT_BRUISERSHOT => self.speeds.bruisershot,
            MT_HEADSHOT => self.speeds.headshot,
            MT_TROOPSHOT => self.speeds.troopshot,
            _ => MOBJINFO[kind].speed,
        }
    }

    /// `P_SpawnMobj`
    pub fn spawn_mobj(&mut self, x: Fixed, y: Fixed, z: Fixed, kind: usize) -> ThinkerId {
        let info = &MOBJINFO[kind];
        let mut mobj = Mobj::blank(kind);

        mobj.x = x;
        mobj.y = y;
        mobj.radius = Fixed(info.radius);
        mobj.height = Fixed(info.height);
        mobj.flags = info.flags;
        mobj.health = info.spawnhealth;

        if self.settings.skill != Skill::Nightmare {
            mobj.reactiontime = info.reactiontime;
        }

        mobj.lastlook = self.rng.p_random() % MAXPLAYERS as i32;
        // do not set the state with P_SetMobjState,
        // because action routines can not be called yet
        let st = &STATES[info.spawnstate];

        mobj.state = info.spawnstate;
        mobj.tics = self.state_tics(info.spawnstate);
        mobj.sprite = st.sprite;
        mobj.frame = st.frame;

        // The original sets the position before the thing is in the
        // list of thinkers. Nothing looks at the list in between.
        let id = self.thinkers.add(Think::Mobj(Box::new(mobj)));

        // set subsector and/or block links
        self.set_thing_position(id);

        let sector =
            &self.level.sectors[self.level.subsectors[self.thinkers.mobj(id).subsector].sector];
        let (floorheight, ceilingheight) = (sector.floorheight, sector.ceilingheight);

        let mobj = self.thinkers.mobj_mut(id);
        mobj.floorz = floorheight;
        mobj.ceilingz = ceilingheight;

        mobj.z = if z == ONFLOORZ {
            mobj.floorz
        } else if z == ONCEILINGZ {
            mobj.ceilingz - Fixed(info.height)
        } else {
            z
        };

        id
    }

    /// `P_SpawnPlayer`: called when a player is spawned on the level.
    /// Most of the player structure stays unchanged between levels.
    pub fn spawn_player(&mut self, mthing: &MapThing) {
        let number = (mthing.kind - 1) as usize;

        // not playing?
        if !self.settings.playeringame[number] {
            return;
        }

        if self.players[number].playerstate == PlayerState::Reborn {
            self.players[number].reborn();
        }

        let x = Fixed::from_int(mthing.x as i32);
        let y = Fixed::from_int(mthing.y as i32);
        let id = self.spawn_mobj(x, y, ONFLOORZ, MT_PLAYER);
        let health = self.players[number].health;

        let mobj = self.thinkers.mobj_mut(id);

        // set color translations for player sprites
        if mthing.kind > 1 {
            mobj.flags |= (mthing.kind as i32 - 1) << MF_TRANSSHIFT;
        }

        mobj.angle = Angle(ANG45.0.wrapping_mul((mthing.angle as i32 / 45) as u32));
        mobj.player = Some(number);
        mobj.health = health;

        let p = &mut self.players[number];
        p.mo = Some(id);
        p.playerstate = PlayerState::Live;
        p.refire = 0;
        p.message = None;
        p.damagecount = 0;
        p.bonuscount = 0;
        p.extralight = 0;
        p.fixedcolormap = 0;
        p.viewheight = VIEWHEIGHT;

        // setup gun psprite
        self.setup_psprites(number);

        if number == self.settings.consoleplayer {
            // wake up the status bar (`ST_Start`), and the heads up
            // text (`HU_Start`)
            self.st_start = true;
        }

        // give all cards in death match mode
        if self.settings.deathmatch != 0 {
            self.players[number].cards = [true; NUMCARDS];
        }

        // The status bar and heads up display start here in the
        // original, for the player at this machine.
    }

    /// `P_SpawnMapThing`: the fields of the map thing should already be
    /// in host byte order.
    pub fn spawn_map_thing(&mut self, mthing: &MapThing) -> Result<(), WadError> {
        // count deathmatch start positions
        if mthing.kind == 11 {
            if self.deathmatchstarts.len() < 10 {
                self.deathmatchstarts.push(*mthing);
            }
            return Ok(());
        }

        // check for players specially
        if mthing.kind <= 4 {
            // save spots for respawning in network games
            // (A kind below 1 writes before the list in the original.)
            if mthing.kind >= 1 {
                self.playerstarts[(mthing.kind - 1) as usize] = Some(*mthing);
                if self.settings.deathmatch == 0 {
                    self.spawn_player(mthing);
                }
            }
            return Ok(());
        }

        // check for apropriate skill level
        if !self.settings.netgame && mthing.options & 16 != 0 {
            return Ok(());
        }

        let bit = match self.settings.skill {
            Skill::Baby => 1,
            Skill::Nightmare => 4,
            skill => 1 << (skill as i32 - 1),
        };

        if mthing.options & bit == 0 {
            return Ok(());
        }

        // find which type to spawn
        let Some(i) = MOBJINFO
            .iter()
            .position(|info| mthing.kind as i32 == info.doomednum)
        else {
            return Err(WadError::BadLump(format!(
                "P_SpawnMapThing: Unknown type {} at ({}, {})",
                mthing.kind, mthing.x, mthing.y
            )));
        };

        // don't spawn keycards and players in deathmatch
        if self.settings.deathmatch != 0 && MOBJINFO[i].flags & MF_NOTDMATCH != 0 {
            return Ok(());
        }

        // don't spawn any monsters if -nomonsters
        if self.settings.nomonsters && (i == MT_SKULL || MOBJINFO[i].flags & MF_COUNTKILL != 0) {
            return Ok(());
        }

        // spawn it
        let x = Fixed::from_int(mthing.x as i32);
        let y = Fixed::from_int(mthing.y as i32);
        let z = if MOBJINFO[i].flags & MF_SPAWNCEILING != 0 {
            ONCEILINGZ
        } else {
            ONFLOORZ
        };

        let id = self.spawn_mobj(x, y, z, i);
        self.thinkers.mobj_mut(id).spawnpoint = *mthing;

        if self.thinkers.mobj(id).tics > 0 {
            let tics = self.thinkers.mobj(id).tics;
            self.thinkers.mobj_mut(id).tics = 1 + (self.rng.p_random() % tics);
        }

        let mobj = self.thinkers.mobj_mut(id);
        if mobj.flags & MF_COUNTKILL != 0 {
            self.totalkills += 1;
        }
        if mobj.flags & MF_COUNTITEM != 0 {
            self.totalitems += 1;
        }

        mobj.angle = Angle(ANG45.0.wrapping_mul((mthing.angle as i32 / 45) as u32));
        if mthing.options & MTF_AMBUSH != 0 {
            mobj.flags |= MF_AMBUSH;
        }
        Ok(())
    }

    /// The hash the C game writes with `-trace`: every thing in
    /// running order and the heights of every sector, folded into one
    /// number. Returns the number of things and the hash.
    pub fn trace_hash(&self) -> (usize, u32) {
        let mut hash: u32 = 2166136261;
        let mut count = 0;
        let mut add = |value: u32| {
            for byte in value.to_le_bytes() {
                hash = (hash ^ byte as u32).wrapping_mul(16777619);
            }
        };

        // The place of each thing in the running order, which is how a
        // target is told.
        let places: HashMap<ThinkerId, usize> = self
            .thinkers
            .mobjs()
            .enumerate()
            .map(|(place, (id, _))| (id, place))
            .collect();

        for (_, mo) in self.thinkers.mobjs() {
            add(mo.kind as u32);
            add(mo.x.0 as u32);
            add(mo.y.0 as u32);
            add(mo.z.0 as u32);
            add(mo.angle.0);
            add(mo.momx.0 as u32);
            add(mo.momy.0 as u32);
            add(mo.momz.0 as u32);
            add(mo.health as u32);
            add(mo.state as u32);
            add(mo.tics as u32);
            add(mo.flags as u32);
            let target = mo.target.and_then(|id| places.get(&id));
            add(target.map_or(-1, |&place| place as i32) as u32);
            count += 1;
        }

        for sector in &self.level.sectors {
            add(sector.floorheight.0 as u32);
            add(sector.ceilingheight.0 as u32);
        }

        (count, hash)
    }
}
