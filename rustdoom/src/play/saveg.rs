//! Archiving of a level for saved games, after `p_saveg.c`.
//!
//! The original writes its structures as they lie in memory, so a
//! saved game depends on the machine that wrote it. This reads and
//! writes the files of the C game in this repository built for a
//! 64-bit machine: numbers with the low byte first, pointers of eight
//! bytes. Where the original leaves a pointer of the running program
//! in the file, this writes zero.
//!
//! As in the original, a saved game does not hold everything: whom a
//! monster is after, flickering fire lights, lifts that were stopped,
//! switches about to pop back and who made the last noise are all
//! forgotten by a game that is loaded.

use std::ops::RangeInclusive;

use super::ceiling::{Ceiling, CeilingKind};
use super::doors::{Door, DoorKind};
use super::enemy::DI_NODIR;
use super::floor::{FloorKind, FloorMove};
use super::lights::{Glow, LightFlash, Strobe};
use super::mobj::Mobj;
use super::plats::{Plat, PlatKind, PlatStatus};
use super::player::{
    Player, PlayerState, PspDef, TicCmd, MAXPLAYERS, PS_WEAPON, WEAPONINFO, WP_NOCHANGE,
};
use super::thinker::{Think, Thinkers};
use super::World;
use crate::angle::Angle;
use crate::fixed::{Fixed, FRACBITS};
use crate::info::*;
use crate::level::{MapThing, ML_TWOSIDED};

const PLAYER_SIZE: usize = 320;
const MOBJ_SIZE: usize = 224;
const CEILING_SIZE: usize = 72;
const DOOR_SIZE: usize = 64;
const FLOOR_SIZE: usize = 64;
const PLAT_SIZE: usize = 72;
const FLASH_SIZE: usize = 56;
const STROBE_SIZE: usize = 56;
const GLOW_SIZE: usize = 48;

/// Where a thinker keeps the function that runs it. The original
/// writes the pointer, and looks at a loaded one only to see whether a
/// ceiling or a lift was stopped: then it is zero.
const THINKER_FUNCTION: usize = 16;

// thinkerclass_t
const TC_END: u8 = 0;
const TC_MOBJ: u8 = 1;

// specials_e
const TC_CEILING: u8 = 0;
const TC_DOOR: u8 = 1;
const TC_FLOOR: u8 = 2;
const TC_PLAT: u8 = 3;
const TC_FLASH: u8 = 4;
const TC_STROBE: u8 = 5;
const TC_GLOW: u8 = 6;
const TC_ENDSPECIALS: u8 = 7;

const CEILINGS: [CeilingKind; 6] = [
    CeilingKind::LowerToFloor,
    CeilingKind::RaiseToHighest,
    CeilingKind::LowerAndCrush,
    CeilingKind::CrushAndRaise,
    CeilingKind::FastCrushAndRaise,
    CeilingKind::SilentCrushAndRaise,
];

const DOORS: [DoorKind; 8] = [
    DoorKind::Normal,
    DoorKind::Close30ThenOpen,
    DoorKind::Close,
    DoorKind::Open,
    DoorKind::RaiseIn5Mins,
    DoorKind::BlazeRaise,
    DoorKind::BlazeOpen,
    DoorKind::BlazeClose,
];

const FLOORS: [FloorKind; 13] = [
    FloorKind::LowerFloor,
    FloorKind::LowerFloorToLowest,
    FloorKind::TurboLower,
    FloorKind::RaiseFloor,
    FloorKind::RaiseFloorToNearest,
    FloorKind::RaiseToTexture,
    FloorKind::LowerAndChange,
    FloorKind::RaiseFloor24,
    FloorKind::RaiseFloor24AndChange,
    FloorKind::RaiseFloorCrush,
    FloorKind::RaiseFloorTurbo,
    FloorKind::DonutRaise,
    FloorKind::RaiseFloor512,
];

const PLAT_STATES: [PlatStatus; 4] = [
    PlatStatus::Up,
    PlatStatus::Down,
    PlatStatus::Waiting,
    PlatStatus::InStasis,
];

const PLATS: [PlatKind; 5] = [
    PlatKind::PerpetualRaise,
    PlatKind::DownWaitUpStay,
    PlatKind::RaiseAndChange,
    PlatKind::RaiseToNearestAndChange,
    PlatKind::BlazeDWUS,
];

/// What may be special about a sector of a level that has started. The
/// other numbers a map can have are taken away when their lights and
/// doors are started.
const SPECIALS: [i16; 7] = [0, 4, 5, 7, 9, 11, 16];

/// How big a number that counts something may be, tics for the most
/// part. The time of a level is kept in three bytes of the saved game,
/// so nothing counts further, and nothing that is done with a count
/// overflows.
const COUNT: RangeInclusive<i32> = -0x100_0000..=0x100_0000;

/// How long a state lasts, or -1 for ever.
const TICS: RangeInclusive<i32> = -1..=*COUNT.end();

/// How wide or high a thing may be. The biggest in the game are 128
/// units wide.
const SIZE: RangeInclusive<i32> = 0..=1024 << FRACBITS;

/// A level of light.
const LIGHT: RangeInclusive<i32> = i16::MIN as i32..=i16::MAX as i32;

const PLAYER_STATES: [PlayerState; 3] = [PlayerState::Live, PlayerState::Dead, PlayerState::Reborn];

/// The number the original has for a value of one of its lists.
fn number_of<T: PartialEq>(list: &[T], value: &T) -> i32 {
    list.iter()
        .position(|other| other == value)
        .expect("every value is in its list") as i32
}

/// A structure being written: its bytes, all zero to begin with.
struct Record(Vec<u8>);

impl Record {
    fn new(size: usize) -> Record {
        Record(vec![0; size])
    }

    fn i32(&mut self, at: usize, value: i32) {
        self.0[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn i16(&mut self, at: usize, value: i16) {
        self.0[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }

    /// A pointer that the original turns into a number.
    fn index(&mut self, at: usize, value: usize) {
        self.0[at..at + 8].copy_from_slice(&(value as u64).to_le_bytes());
    }

    /// A thinker that runs: the pointer to its function is not zero.
    fn running(&mut self) {
        self.index(THINKER_FUNCTION, 1);
    }
}

fn bad(what: &str, value: impl std::fmt::Display) -> String {
    format!("the saved game has a bad {what}: {value}")
}

/// Reads a saved game.
///
/// What is read is trusted by the game that goes on with it, so numbers
/// that stand for something, and those that would overflow, are checked
/// here. The original takes everything as it is.
pub struct Reader<'a> {
    data: &'a [u8],
    pub pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8], pos: usize) -> Reader<'a> {
        Reader { data, pos }
    }

    pub fn byte(&mut self) -> Result<u8, String> {
        let byte = self
            .data
            .get(self.pos)
            .copied()
            .ok_or("the saved game is cut short")?;
        self.pos += 1;
        Ok(byte)
    }

    fn short(&mut self) -> Result<i16, String> {
        let bytes = self
            .data
            .get(self.pos..self.pos + 2)
            .ok_or("the saved game is cut short")?;
        self.pos += 2;
        Ok(i16::from_le_bytes([bytes[0], bytes[1]]))
    }

    /// The number of a flat or a texture, of which there are so many.
    fn picture(&mut self, count: usize, what: &str) -> Result<i16, String> {
        let value = self.short()?;
        if value < 0 || value as usize >= count {
            return Err(bad(what, value));
        }
        Ok(value)
    }

    /// `PADSAVEP`
    fn pad(&mut self) {
        self.pos += (4 - (self.pos & 3)) & 3;
    }

    /// The next structure, after padding.
    fn record(&mut self, size: usize) -> Result<Fields<'a>, String> {
        self.pad();
        let bytes = self
            .data
            .get(self.pos..self.pos + size)
            .ok_or("the saved game is cut short")?;
        self.pos += size;
        Ok(Fields(bytes))
    }
}

/// A structure that was read.
struct Fields<'a>(&'a [u8]);

impl Fields<'_> {
    fn i32(&self, at: usize) -> i32 {
        i32::from_le_bytes(self.0[at..at + 4].try_into().expect("four bytes"))
    }

    fn i16(&self, at: usize) -> i16 {
        i16::from_le_bytes(self.0[at..at + 2].try_into().expect("two bytes"))
    }

    fn fixed(&self, at: usize) -> Fixed {
        Fixed(self.i32(at))
    }

    fn flag(&self, at: usize) -> bool {
        self.i32(at) != 0
    }

    fn index(&self, at: usize) -> u64 {
        u64::from_le_bytes(self.0[at..at + 8].try_into().expect("eight bytes"))
    }

    /// A number that has to be below a limit to make sense.
    fn below(&self, at: usize, limit: usize, what: &str) -> Result<usize, String> {
        let value = self.i32(at);
        if value < 0 || value as usize >= limit {
            return Err(bad(what, value));
        }
        Ok(value as usize)
    }

    /// A pointer that was turned into a number below a limit.
    fn index_below(&self, at: usize, limit: usize, what: &str) -> Result<usize, String> {
        let value = self.index(at);
        if value >= limit as u64 {
            return Err(bad(what, value));
        }
        Ok(value as usize)
    }

    /// A number from a range that it has to be in to make sense.
    fn within(&self, at: usize, range: RangeInclusive<i32>, what: &str) -> Result<i32, String> {
        let value = self.i32(at);
        if !range.contains(&value) {
            return Err(bad(what, value));
        }
        Ok(value)
    }

    fn one_of<T: Copy>(&self, at: usize, list: &[T], what: &str) -> Result<T, String> {
        Ok(list[self.below(at, list.len(), what)?])
    }
}

/// `PADSAVEP`
fn pad(out: &mut Vec<u8>) {
    while out.len() & 3 != 0 {
        out.push(0);
    }
}

fn put_player(p: &Player) -> Vec<u8> {
    let mut r = Record::new(PLAYER_SIZE);
    r.i32(8, number_of(&PLAYER_STATES, &p.playerstate));
    r.0[12] = p.cmd.forwardmove as u8;
    r.0[13] = p.cmd.sidemove as u8;
    r.i16(14, p.cmd.angleturn);
    r.i16(16, p.cmd.consistancy);
    r.0[18] = p.cmd.chatchar;
    r.0[19] = p.cmd.buttons;
    r.i32(20, p.viewz.0);
    r.i32(24, p.viewheight.0);
    r.i32(28, p.deltaviewheight.0);
    r.i32(32, p.bob.0);
    r.i32(36, p.health);
    r.i32(40, p.armorpoints);
    r.i32(44, p.armortype);
    for (i, &power) in p.powers.iter().enumerate() {
        r.i32(48 + 4 * i, power);
    }
    for (i, &card) in p.cards.iter().enumerate() {
        r.i32(72 + 4 * i, card as i32);
    }
    r.i32(96, p.backpack as i32);
    for (i, &frags) in p.frags.iter().enumerate() {
        r.i32(100 + 4 * i, frags);
    }
    r.i32(116, p.readyweapon as i32);
    r.i32(120, p.pendingweapon as i32);
    for (i, &owned) in p.weaponowned.iter().enumerate() {
        r.i32(124 + 4 * i, owned as i32);
    }
    for i in 0..p.ammo.len() {
        r.i32(160 + 4 * i, p.ammo[i]);
        r.i32(176 + 4 * i, p.maxammo[i]);
    }
    r.i32(192, p.attackdown as i32);
    r.i32(196, p.usedown as i32);
    r.i32(200, p.cheats);
    r.i32(204, p.refire);
    r.i32(208, p.killcount);
    r.i32(212, p.itemcount);
    r.i32(216, p.secretcount);
    r.i32(232, p.damagecount);
    r.i32(236, p.bonuscount);
    r.i32(248, p.extralight);
    r.i32(252, p.fixedcolormap);
    r.i32(256, p.colormap);
    for (i, psp) in p.psprites.iter().enumerate() {
        let at = 264 + 24 * i;
        r.index(at, psp.state.unwrap_or(0));
        r.i32(at + 8, psp.tics);
        r.i32(at + 12, psp.sx.0);
        r.i32(at + 16, psp.sy.0);
    }
    r.i32(312, p.didsecret as i32);
    r.0
}

/// The states that one leads to, itself among them.
fn states_from(first: usize) -> impl Iterator<Item = usize> {
    // No state of a weapon or of a flash has more than these after it.
    std::iter::successors(Some(first), |&state| Some(STATES[state].nextstate)).take(32)
}

/// Whether a weapon in hand can be in this state. What the states of
/// one weapon do may not be possible with another.
fn is_state_of_weapon(state: usize, weapon: usize) -> bool {
    let info = &WEAPONINFO[weapon];
    [info.upstate, info.downstate, info.readystate, info.atkstate]
        .into_iter()
        .flat_map(states_from)
        .any(|known| known == state)
}

/// Whether this can be the state of the flash of a shot: nothing is
/// done in it but to light the surroundings.
fn is_state_of_flash(state: usize) -> bool {
    states_from(state).all(|next| {
        matches!(
            STATES[next].action,
            Action::None | Action::Light0 | Action::Light1 | Action::Light2
        )
    })
}

fn get_player(f: &Fields) -> Result<Player, String> {
    let mut p = Player {
        // The body is found again with the things.
        mo: None,
        playerstate: f.one_of(8, &PLAYER_STATES, "state of a player")?,
        cmd: TicCmd {
            forwardmove: f.0[12] as i8,
            sidemove: f.0[13] as i8,
            angleturn: f.i16(14),
            consistancy: f.i16(16),
            chatchar: f.0[18],
            buttons: f.0[19],
        },
        viewz: f.fixed(20),
        viewheight: f.fixed(24),
        deltaviewheight: f.fixed(28),
        bob: f.fixed(32),
        health: f.within(36, COUNT, "health")?,
        armorpoints: f.within(40, COUNT, "armor")?,
        armortype: f.i32(44),
        backpack: f.flag(96),
        attackdown: f.flag(192),
        usedown: f.flag(196),
        cheats: f.i32(200),
        refire: f.within(204, COUNT, "count")?,
        killcount: f.within(208, COUNT, "count")?,
        itemcount: f.within(212, COUNT, "count")?,
        secretcount: f.within(216, COUNT, "count")?,
        message: None,
        damagecount: f.within(232, COUNT, "count")?,
        bonuscount: f.within(236, COUNT, "count")?,
        attacker: None,
        extralight: f.within(248, 0..=2, "light of a gun")?,
        fixedcolormap: f.within(252, 0..=32, "light table")?,
        colormap: f.i32(256),
        didsecret: f.flag(312),
        ..Player::default()
    };

    for i in 0..p.powers.len() {
        p.powers[i] = f.within(48 + 4 * i, COUNT, "power")?;
    }
    for i in 0..p.cards.len() {
        p.cards[i] = f.flag(72 + 4 * i);
    }
    for i in 0..p.frags.len() {
        p.frags[i] = f.within(100 + 4 * i, COUNT, "count")?;
    }
    let weapons = p.weaponowned.len();
    p.readyweapon = f.below(116, weapons, "weapon")?;
    p.pendingweapon = f.below(120, WP_NOCHANGE + 1, "weapon")?;
    if (weapons..WP_NOCHANGE).contains(&p.pendingweapon) {
        return Err(bad("weapon", p.pendingweapon));
    }
    for i in 0..weapons {
        p.weaponowned[i] = f.flag(124 + 4 * i);
    }
    for i in 0..p.ammo.len() {
        p.ammo[i] = f.within(160 + 4 * i, COUNT, "count")?;
        p.maxammo[i] = f.within(176 + 4 * i, COUNT, "count")?;
    }
    for i in 0..p.psprites.len() {
        let at = 264 + 24 * i;
        let state = f.index_below(at, NUMSTATES, "state of a weapon")?;
        let known = match i {
            PS_WEAPON => is_state_of_weapon(state, p.readyweapon),
            _ => is_state_of_flash(state),
        };
        if state != 0 && !known {
            return Err(bad("state of a weapon", state));
        }
        p.psprites[i] = PspDef {
            state: (state != 0).then_some(state),
            tics: f.within(at + 8, TICS, "time of a weapon")?,
            sx: f.fixed(at + 12),
            sy: f.fixed(at + 16),
        };
    }
    Ok(p)
}

fn put_mobj(m: &Mobj) -> Vec<u8> {
    let mut r = Record::new(MOBJ_SIZE);
    r.running();
    r.i32(24, m.x.0);
    r.i32(28, m.y.0);
    r.i32(32, m.z.0);
    r.i32(56, m.angle.0 as i32);
    r.i32(60, m.sprite as i32);
    r.i32(64, m.frame);
    r.i32(96, m.floorz.0);
    r.i32(100, m.ceilingz.0);
    r.i32(104, m.radius.0);
    r.i32(108, m.height.0);
    r.i32(112, m.momx.0);
    r.i32(116, m.momy.0);
    r.i32(120, m.momz.0);
    r.i32(124, m.validcount);
    r.i32(128, m.kind as i32);
    r.i32(144, m.tics);
    r.index(152, m.state);
    r.i32(160, m.flags);
    r.i32(164, m.health);
    r.i32(168, m.movedir);
    r.i32(172, m.movecount);
    r.i32(184, m.reactiontime);
    r.i32(188, m.threshold);
    r.index(192, m.player.map_or(0, |player| player + 1));
    r.i32(200, m.lastlook);
    r.i16(204, m.spawnpoint.x);
    r.i16(206, m.spawnpoint.y);
    r.i16(208, m.spawnpoint.angle);
    r.i16(210, m.spawnpoint.kind);
    r.i16(212, m.spawnpoint.options);
    r.0
}

/// Whether a thing that looks like this can be picked up.
fn is_gettable(sprite: usize) -> bool {
    MOBJINFO
        .iter()
        .any(|info| info.flags & MF_SPECIAL != 0 && STATES[info.spawnstate].sprite == sprite)
}

fn get_mobj(f: &Fields) -> Result<Mobj, String> {
    let kind = f.below(128, NUMMOBJTYPES, "kind of thing")?;
    let player = f.index_below(192, MAXPLAYERS + 1, "player")?;

    let mut m = Mobj::blank(kind);
    m.x = f.fixed(24);
    m.y = f.fixed(28);
    m.z = f.fixed(32);
    m.angle = Angle(f.i32(56) as u32);
    m.sprite = f.below(60, NUMSPRITES, "sprite")?;
    m.frame = f.i32(64);
    m.radius = Fixed(f.within(104, SIZE, "size of a thing")?);
    m.height = Fixed(f.within(108, SIZE, "size of a thing")?);
    m.momx = f.fixed(112);
    m.momy = f.fixed(116);
    m.momz = f.fixed(120);
    m.validcount = f.i32(124);
    m.tics = f.within(144, TICS, "time of a thing")?;
    m.state = f.index_below(152, NUMSTATES, "state of a thing")?;
    if (S_LIGHTDONE..=S_BFGFLASH2).contains(&m.state) {
        // Those are the weapons in the hands of players.
        return Err(bad("state of a thing", m.state));
    }
    m.flags = f.i32(160);
    if m.flags & MF_SPECIAL != 0 && !is_gettable(m.sprite) {
        return Err(bad("thing to pick up", m.sprite));
    }
    m.health = f.within(164, COUNT, "health")?;
    m.movedir = f.within(168, 0..=DI_NODIR, "direction")?;
    m.movecount = f.within(172, COUNT, "count")?;
    m.target = None;
    m.reactiontime = f.within(184, COUNT, "count")?;
    m.threshold = f.within(188, COUNT, "count")?;
    m.player = player.checked_sub(1);
    m.lastlook = f.within(200, 0..=MAXPLAYERS as i32 - 1, "player")?;
    m.spawnpoint = MapThing {
        x: f.i16(204),
        y: f.i16(206),
        angle: f.i16(208),
        kind: f.i16(210),
        options: f.i16(212),
    };
    // (The original keeps the pointer of the program that saved as
    // what a homing missile follows.)
    m.tracer = None;
    Ok(m)
}

impl World {
    /// `P_ArchivePlayers`, `P_ArchiveWorld`, `P_ArchiveThinkers` and
    /// `P_ArchiveSpecials`: writes the level to the end of a saved
    /// game.
    pub fn archive(&self, out: &mut Vec<u8>) {
        // P_ArchivePlayers
        for i in 0..MAXPLAYERS {
            if self.settings.playeringame[i] {
                pad(out);
                out.extend(put_player(&self.players[i]));
            }
        }

        // P_ArchiveWorld
        let mut short = |value: i16| out.extend(value.to_le_bytes());

        // do sectors
        for sec in &self.level.sectors {
            short((sec.floorheight.0 >> FRACBITS) as i16);
            short((sec.ceilingheight.0 >> FRACBITS) as i16);
            short(sec.floorpic);
            short(sec.ceilingpic);
            short(sec.lightlevel);
            // needed?
            short(sec.special);
            // needed?
            short(sec.tag);
        }

        // do lines
        for li in &self.level.lines {
            short(li.flags);
            short(li.special);
            short(li.tag);
            for &side in &li.sidenum {
                if side == -1 {
                    continue;
                }

                let si = &self.level.sides[side as usize];
                short((si.textureoffset.0 >> FRACBITS) as i16);
                short((si.rowoffset.0 >> FRACBITS) as i16);
                short(si.toptexture);
                short(si.bottomtexture);
                short(si.midtexture);
            }
        }

        // P_ArchiveThinkers: save off the current thinkers
        for id in self.thinkers.ids() {
            if self.thinkers.is_removed(id) {
                continue;
            }
            if let Some(Think::Mobj(mobj)) = self.thinkers.get(id) {
                out.push(TC_MOBJ);
                pad(out);
                out.extend(put_mobj(mobj));
            }
        }

        // add a terminating marker
        out.push(TC_END);

        // P_ArchiveSpecials: things to handle are ceilings, doors,
        // floors, plats, flashes, strobes and glows. Flickering fire
        // is not among them, and neither is a lift that was stopped.
        for id in self.thinkers.ids() {
            if self.thinkers.is_removed(id) {
                continue;
            }

            let (class, r) = match self.thinkers.get(id) {
                Some(Think::Ceiling(ceiling)) => {
                    // A stopped one is saved if it is among the active
                    // ceilings still.
                    let stopped = ceiling.direction == 0;
                    if stopped && !self.activeceilings.contains(&Some(id)) {
                        continue;
                    }

                    let mut r = Record::new(CEILING_SIZE);
                    if !stopped {
                        r.running();
                    }
                    r.i32(24, number_of(&CEILINGS, &ceiling.kind));
                    r.index(32, ceiling.sector);
                    r.i32(40, ceiling.bottomheight.0);
                    r.i32(44, ceiling.topheight.0);
                    r.i32(48, ceiling.speed.0);
                    r.i32(52, ceiling.crush as i32);
                    r.i32(56, ceiling.direction);
                    r.i32(60, ceiling.tag as i32);
                    r.i32(64, ceiling.olddirection);
                    (TC_CEILING, r)
                }
                Some(Think::Door(door)) => {
                    let mut r = Record::new(DOOR_SIZE);
                    r.running();
                    r.i32(24, number_of(&DOORS, &door.kind));
                    r.index(32, door.sector);
                    r.i32(40, door.topheight.0);
                    r.i32(44, door.speed.0);
                    r.i32(48, door.direction);
                    r.i32(52, door.topwait);
                    r.i32(56, door.topcountdown);
                    (TC_DOOR, r)
                }
                Some(Think::Floor(floor)) => {
                    let mut r = Record::new(FLOOR_SIZE);
                    r.running();
                    r.i32(24, number_of(&FLOORS, &floor.kind));
                    r.i32(28, floor.crush as i32);
                    r.index(32, floor.sector);
                    r.i32(40, floor.direction);
                    r.i32(44, floor.newspecial as i32);
                    r.i16(48, floor.texture);
                    r.i32(52, floor.floordestheight.0);
                    r.i32(56, floor.speed.0);
                    (TC_FLOOR, r)
                }
                Some(Think::Plat(plat)) => {
                    if plat.status == PlatStatus::InStasis {
                        continue;
                    }

                    let mut r = Record::new(PLAT_SIZE);
                    r.running();
                    r.index(24, plat.sector);
                    r.i32(32, plat.speed.0);
                    r.i32(36, plat.low.0);
                    r.i32(40, plat.high.0);
                    r.i32(44, plat.wait);
                    r.i32(48, plat.count);
                    r.i32(52, number_of(&PLAT_STATES, &plat.status));
                    r.i32(56, number_of(&PLAT_STATES, &plat.oldstatus));
                    r.i32(60, plat.crush as i32);
                    r.i32(64, plat.tag as i32);
                    r.i32(68, number_of(&PLATS, &plat.kind));
                    (TC_PLAT, r)
                }
                Some(Think::LightFlash(flash)) => {
                    let mut r = Record::new(FLASH_SIZE);
                    r.running();
                    r.index(24, flash.sector);
                    r.i32(32, flash.count);
                    r.i32(36, flash.maxlight);
                    r.i32(40, flash.minlight);
                    r.i32(44, flash.maxtime);
                    r.i32(48, flash.mintime);
                    (TC_FLASH, r)
                }
                Some(Think::Strobe(strobe)) => {
                    let mut r = Record::new(STROBE_SIZE);
                    r.running();
                    r.index(24, strobe.sector);
                    r.i32(32, strobe.count);
                    r.i32(36, strobe.minlight);
                    r.i32(40, strobe.maxlight);
                    r.i32(44, strobe.darktime);
                    r.i32(48, strobe.brighttime);
                    (TC_STROBE, r)
                }
                Some(Think::Glow(glow)) => {
                    let mut r = Record::new(GLOW_SIZE);
                    r.running();
                    r.index(24, glow.sector);
                    r.i32(32, glow.minlight);
                    r.i32(36, glow.maxlight);
                    r.i32(40, glow.direction);
                    (TC_GLOW, r)
                }
                _ => continue,
            };

            out.push(class);
            pad(out);
            out.extend(r.0);
        }

        // add a terminating marker
        out.push(TC_ENDSPECIALS);
    }

    /// `P_UnArchivePlayers`, `P_UnArchiveWorld`, `P_UnArchiveThinkers`
    /// and `P_UnArchiveSpecials`: reads what `archive` wrote into a
    /// level that was just started.
    ///
    /// After an error the level is not fit to be played.
    pub fn unarchive(&mut self, rd: &mut Reader) -> Result<(), String> {
        let (numflats, numtextures) = (self.numflats, self.textureheight.len());

        // P_UnArchivePlayers
        for i in 0..MAXPLAYERS {
            if self.settings.playeringame[i] {
                // will be set when unarc thinker
                self.players[i] = get_player(&rd.record(PLAYER_SIZE)?)?;
            }
        }

        // P_UnArchiveWorld

        // do sectors
        for sec in self.level.sectors.iter_mut() {
            sec.floorheight = Fixed::from_int(rd.short()? as i32);
            sec.ceilingheight = Fixed::from_int(rd.short()? as i32);
            sec.floorpic = rd.picture(numflats, "floor")?;
            sec.ceilingpic = rd.picture(numflats, "ceiling")?;
            sec.lightlevel = rd.short()?;
            // needed?
            sec.special = rd.short()?;
            if !SPECIALS.contains(&sec.special) {
                return Err(bad("special sector", sec.special));
            }
            // needed?
            sec.tag = rd.short()?;
            sec.specialdata = None;
            sec.soundtarget = None;
        }

        // do lines
        for li in self.level.lines.iter_mut() {
            li.flags = rd.short()?;
            if li.flags & ML_TWOSIDED != 0 && li.backsector.is_none() {
                return Err(bad("line", li.flags));
            }
            li.special = rd.short()?;
            li.tag = rd.short()?;
            for &side in &li.sidenum {
                if side == -1 {
                    continue;
                }
                let si = &mut self.level.sides[side as usize];
                si.textureoffset = Fixed::from_int(rd.short()? as i32);
                si.rowoffset = Fixed::from_int(rd.short()? as i32);
                si.toptexture = rd.picture(numtextures, "wall")?;
                si.bottomtexture = rd.picture(numtextures, "wall")?;
                si.midtexture = rd.picture(numtextures, "wall")?;
            }
        }

        // P_UnArchiveThinkers

        // remove all the current thinkers
        let current: Vec<_> = self.thinkers.ids().collect();
        for id in current {
            if !self.thinkers.is_removed(id)
                && matches!(self.thinkers.get(id), Some(Think::Mobj(_)))
            {
                self.remove_mobj(id);
            }
        }
        self.thinkers = Thinkers::new();

        // read in saved thinkers
        loop {
            match rd.byte()? {
                TC_END => break,
                TC_MOBJ => {
                    let mobj = get_mobj(&rd.record(MOBJ_SIZE)?)?;
                    let player = mobj.player;
                    let id = self.thinkers.add(Think::Mobj(Box::new(mobj)));

                    if let Some(player) = player {
                        if !self.settings.playeringame[player] {
                            return Err(bad("player", player));
                        }
                        self.players[player].mo = Some(id);
                    }

                    self.set_thing_position(id);
                    let subsector = self.thinkers.mobj(id).subsector;
                    let sector = &self.level.sectors[self.level.subsectors[subsector].sector];
                    let (floorz, ceilingz) = (sector.floorheight, sector.ceilingheight);
                    let mobj = self.thinkers.mobj_mut(id);
                    mobj.floorz = floorz;
                    mobj.ceilingz = ceilingz;
                }
                tclass => return Err(format!("Unknown tclass {tclass} in savegame")),
            }
        }

        // P_UnArchiveSpecials
        let sectors = self.level.sectors.len();
        loop {
            match rd.byte()? {
                TC_ENDSPECIALS => break,
                TC_CEILING => {
                    let f = rd.record(CEILING_SIZE)?;
                    let ceiling = Ceiling {
                        kind: f.one_of(24, &CEILINGS, "kind of ceiling")?,
                        sector: f.index_below(32, sectors, "sector")?,
                        bottomheight: f.fixed(40),
                        topheight: f.fixed(44),
                        speed: f.fixed(48),
                        crush: f.flag(52),
                        direction: f.within(56, -1..=1, "direction")?,
                        tag: f.i32(60) as i16,
                        olddirection: f.within(64, -1..=1, "direction")?,
                    };
                    let id = self.thinkers.add(Think::Ceiling(ceiling));
                    self.level.sectors[ceiling.sector].specialdata = Some(id);
                    self.add_active_ceiling(id);
                }
                TC_DOOR => {
                    let f = rd.record(DOOR_SIZE)?;
                    let door = Door {
                        kind: f.one_of(24, &DOORS, "kind of door")?,
                        sector: f.index_below(32, sectors, "sector")?,
                        topheight: f.fixed(40),
                        speed: f.fixed(44),
                        direction: f.within(48, -1..=2, "direction")?,
                        topwait: f.within(52, COUNT, "wait of a door")?,
                        topcountdown: f.within(56, COUNT, "wait of a door")?,
                    };
                    let id = self.thinkers.add(Think::Door(door));
                    self.level.sectors[door.sector].specialdata = Some(id);
                }
                TC_FLOOR => {
                    let f = rd.record(FLOOR_SIZE)?;
                    let kind = f.one_of(24, &FLOORS, "kind of floor")?;
                    // Only these set their sector's floor and special
                    // when they are done. For the others the original
                    // leaves what was in the memory before.
                    let (newspecial, texture) = (f.i32(44) as i16, f.i16(48));
                    if matches!(kind, FloorKind::LowerAndChange | FloorKind::DonutRaise) {
                        if !SPECIALS.contains(&newspecial) {
                            return Err(bad("special sector", newspecial));
                        }
                        if texture < 0 || texture as usize >= numflats {
                            return Err(bad("floor", texture));
                        }
                    }
                    let floor = FloorMove {
                        kind,
                        crush: f.flag(28),
                        sector: f.index_below(32, sectors, "sector")?,
                        direction: f.within(40, -1..=1, "direction")?,
                        newspecial,
                        texture,
                        floordestheight: f.fixed(52),
                        speed: f.fixed(56),
                    };
                    let id = self.thinkers.add(Think::Floor(floor));
                    self.level.sectors[floor.sector].specialdata = Some(id);
                }
                TC_PLAT => {
                    let f = rd.record(PLAT_SIZE)?;
                    let plat = Plat {
                        sector: f.index_below(24, sectors, "sector")?,
                        speed: f.fixed(32),
                        low: f.fixed(36),
                        high: f.fixed(40),
                        wait: f.within(44, COUNT, "wait of a lift")?,
                        count: f.within(48, COUNT, "wait of a lift")?,
                        status: f.one_of(52, &PLAT_STATES, "state of a lift")?,
                        oldstatus: f.one_of(56, &PLAT_STATES, "state of a lift")?,
                        crush: f.flag(60),
                        tag: f.i32(64) as i16,
                        kind: f.one_of(68, &PLATS, "kind of lift")?,
                    };
                    let id = self.thinkers.add(Think::Plat(plat));
                    self.level.sectors[plat.sector].specialdata = Some(id);
                    if self.activeplats.iter().all(|slot| slot.is_some()) {
                        return Err("the saved game has too many lifts".to_string());
                    }
                    self.add_active_plat(id);
                }
                TC_FLASH => {
                    let f = rd.record(FLASH_SIZE)?;
                    self.thinkers.add(Think::LightFlash(LightFlash {
                        sector: f.index_below(24, sectors, "sector")?,
                        count: f.within(32, COUNT, "time of a light")?,
                        maxlight: f.within(36, LIGHT, "light")?,
                        minlight: f.within(40, LIGHT, "light")?,
                        maxtime: f.within(44, COUNT, "time of a light")?,
                        mintime: f.within(48, COUNT, "time of a light")?,
                    }));
                }
                TC_STROBE => {
                    let f = rd.record(STROBE_SIZE)?;
                    self.thinkers.add(Think::Strobe(Strobe {
                        sector: f.index_below(24, sectors, "sector")?,
                        count: f.within(32, COUNT, "time of a light")?,
                        minlight: f.within(36, LIGHT, "light")?,
                        maxlight: f.within(40, LIGHT, "light")?,
                        darktime: f.within(44, COUNT, "time of a light")?,
                        brighttime: f.within(48, COUNT, "time of a light")?,
                    }));
                }
                TC_GLOW => {
                    let f = rd.record(GLOW_SIZE)?;
                    self.thinkers.add(Think::Glow(Glow {
                        sector: f.index_below(24, sectors, "sector")?,
                        minlight: f.within(32, LIGHT, "light")?,
                        maxlight: f.within(36, LIGHT, "light")?,
                        direction: f.within(40, -1..=1, "direction")?,
                    }));
                }
                tclass => {
                    return Err(format!(
                        "P_UnarchiveSpecials:Unknown tclass {tclass} in savegame"
                    ))
                }
            }
        }

        // Every player in the game must have found a body.
        for i in 0..MAXPLAYERS {
            if self.settings.playeringame[i] && self.players[i].mo.is_none() {
                return Err(format!("the saved game has no body for player {}", i + 1));
            }
        }

        Ok(())
    }
}
