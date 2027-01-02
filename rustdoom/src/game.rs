//! The game around the levels, after `g_game.c`: starting a game,
//! going from one level to the next, players who die and come back,
//! playing and recording demos, and turning keys and mouse into the
//! commands the simulation runs on.
//!
//! The state that `g_game.c` keeps in global variables is held in a
//! `Game`. What the original reaches through other globals is handed
//! in: the WAD and its pictures to load a level with, and the commands
//! of the players for a tic.
//!
//! Not done here yet: the intermission and finale screens (the game waits in their state until it is told they
//! are over), and the parts of the original that talk to the menu, the
//! status bar, the map and the network.

use crate::automap::Automap;
use crate::finale::{Finale, FinaleAction};
use crate::hud::Hud;
use crate::info::MF_SHADOW;
use crate::intermission::Intermission;
use crate::net::players::{turbo, Consistancy};
use crate::play::player::{PlayerState, TicCmd, MAXPLAYERS};
use crate::play::saveg::Reader;
use crate::play::sound::{start_plain, SoundEvent};
use crate::play::spec::Exit;
use crate::play::user::{BT_ATTACK, BT_CHANGE, BT_SPECIAL, BT_USE, BT_WEAPONSHIFT};
use crate::play::{Carry, GameMode, GameSettings, Skill, World};
use crate::rdata::PictureLookup;
use crate::sounds::*;
use crate::status_bar::{Music, StatusBar};
use crate::wad::{lump_name, Wad, WadError};

/// The version demos and saved games are marked with.
pub const VERSION: u8 = 110;

const BT_SPECIALMASK: u8 = 3;
const BTS_PAUSE: u8 = 1;
const BTS_SAVEGAME: u8 = 2;
const BTS_SAVEMASK: u8 = 4 + 8 + 16;
const BTS_SAVESHIFT: u8 = 2;

const DEMOMARKER: u8 = 0x80;

const SAVESTRINGSIZE: usize = 24;
const VERSIONSIZE: usize = 16;
const GGSAVED: &str = "game saved.";

/// The name of the file a saved game is kept in.
pub fn save_game_name(slot: i32) -> String {
    format!("doomsav{slot}.dsg")
}

// Keys, as the game numbers them.
pub const KEY_RIGHTARROW: usize = 0xae;
pub const KEY_LEFTARROW: usize = 0xac;
pub const KEY_UPARROW: usize = 0xad;
pub const KEY_DOWNARROW: usize = 0xaf;
pub const KEY_F12: usize = 0x80 + 0x58;
pub const KEY_PAUSE: usize = 0xff;
pub const KEY_RSHIFT: usize = 0x80 + 0x36;
pub const KEY_RCTRL: usize = 0x80 + 0x1d;
pub const KEY_RALT: usize = 0x80 + 0x38;

const NUMKEYS: usize = 256;

/// What the game is to do at the start of the next tic
/// (`gameaction_t`).
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum GameAction {
    Nothing,
    LoadLevel,
    NewGame,
    LoadGame,
    SaveGame,
    PlayDemo,
    Completed,
    Victory,
    WorldDone,
    Screenshot,
}

/// The current state of the game: whether we are playing, gazing at
/// the intermission screen, the game final animation, or a demo.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum GameState {
    Level,
    Intermission,
    Finale,
    DemoScreen,
}

/// What a player did in a level, for the intermission
/// (`wbplayerstruct_t`).
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub struct WbPlayer {
    /// whether the player is in game
    pub ingame: bool,
    // Player stats, kills, collected items etc.
    pub skills: i32,
    pub sitems: i32,
    pub ssecret: i32,
    pub stime: i32,
    pub frags: [i32; 4],
}

/// What the intermission is told about a finished level
/// (`wbstartstruct_t`).
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub struct WbStart {
    /// episode # (0-2)
    pub epsd: i32,
    /// if true, splash the secret level
    pub didsecret: bool,
    /// previous and next levels, origin 0
    pub last: i32,
    pub next: i32,
    pub maxkills: i32,
    pub maxitems: i32,
    pub maxsecret: i32,
    pub maxfrags: i32,
    /// the par time
    pub partime: i32,
    /// index of this player in game
    pub pnum: usize,
    pub plyr: [WbPlayer; MAXPLAYERS],
}

/// Something the player did at the machine (`event_t`).
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Event {
    KeyDown(usize),
    KeyUp(usize),
    /// The buttons held, as bits, and how far the mouse moved.
    Mouse {
        buttons: i32,
        x: i32,
        y: i32,
    },
    /// The buttons held, as bits, and where the stick is (-1, 0, 1).
    Joystick {
        buttons: i32,
        x: i32,
        y: i32,
    },
}

/// Which keys and buttons do what, as the original's config file sets
/// them. The second keys are those the SDL2 port added.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Controls {
    pub key_right: usize,
    pub key_left: usize,
    pub key_up: usize,
    pub key_down: usize,
    pub key_strafeleft: usize,
    pub key_straferight: usize,
    pub key_fire: usize,
    pub key_use: usize,
    pub key_strafe: usize,
    pub key_speed: usize,
    pub key_up2: usize,
    pub key_down2: usize,
    pub key_strafeleft2: usize,
    pub key_straferight2: usize,
    pub key_use2: usize,
    /// Moving the mouse forward and back walks.
    pub mouse_move: bool,
    // Numbers of buttons, or -1 for none.
    pub mousebfire: i32,
    pub mousebstrafe: i32,
    pub mousebforward: i32,
    pub joybfire: i32,
    pub joybstrafe: i32,
    pub joybuse: i32,
    pub joybspeed: i32,
    pub mouse_sensitivity: i32,
}

impl Default for Controls {
    fn default() -> Controls {
        Controls {
            key_right: KEY_RIGHTARROW,
            key_left: KEY_LEFTARROW,
            key_up: KEY_UPARROW,
            key_down: KEY_DOWNARROW,
            key_strafeleft: b',' as usize,
            key_straferight: b'.' as usize,
            key_fire: KEY_RCTRL,
            key_use: b' ' as usize,
            key_strafe: KEY_RALT,
            key_speed: KEY_RSHIFT,
            key_up2: b'w' as usize,
            key_down2: b's' as usize,
            key_strafeleft2: b'a' as usize,
            key_straferight2: b'd' as usize,
            key_use2: b'e' as usize,
            mouse_move: false,
            mousebfire: 0,
            mousebstrafe: 1,
            mousebforward: 2,
            joybfire: 0,
            joybstrafe: 1,
            joybuse: 3,
            joybspeed: 2,
            mouse_sensitivity: 5,
        }
    }
}

const FORWARDMOVE: [i32; 2] = [0x19, 0x32];
const SIDEMOVE: [i32; 2] = [0x18, 0x28];
/// + slow turn
const ANGLETURN: [i32; 3] = [640, 1280, 320];
const MAXPLMOVE: i32 = FORWARDMOVE[1];
const SLOWTURNTICS: i32 = 6;

/// The keys and buttons held, and what is remembered of them from tic
/// to tic.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Input {
    pub controls: Controls,
    gamekeydown: [bool; NUMKEYS],
    /// for accelerative turning
    turnheld: i32,
    mousebuttons: [bool; 3],
    // mouse values are used once
    mousex: i32,
    mousey: i32,
    dclicktime: i32,
    dclickstate: bool,
    dclicks: i32,
    dclicktime2: i32,
    dclickstate2: bool,
    dclicks2: i32,
    // joystick values are repeated
    joyxmove: i32,
    joyymove: i32,
    joybuttons: [bool; 4],
}

impl Default for Input {
    fn default() -> Input {
        Input {
            controls: Controls::default(),
            gamekeydown: [false; NUMKEYS],
            turnheld: 0,
            mousebuttons: [false; 3],
            mousex: 0,
            mousey: 0,
            dclicktime: 0,
            dclickstate: false,
            dclicks: 0,
            dclicktime2: 0,
            dclickstate2: false,
            dclicks2: 0,
            joyxmove: 0,
            joyymove: 0,
            joybuttons: [false; 4],
        }
    }
}

impl Input {
    /// Whether a key is held.
    pub fn key(&self, key: usize) -> bool {
        self.gamekeydown.get(key).copied().unwrap_or(false)
    }

    /// Whether a button of the mouse is held. -1 is no button: the
    /// original has a place for it in front of its list.
    fn mousebutton(&self, button: i32) -> bool {
        usize::try_from(button)
            .ok()
            .and_then(|button| self.mousebuttons.get(button))
            .is_some_and(|&held| held)
    }

    /// The same for the joystick.
    fn joybutton(&self, button: i32) -> bool {
        usize::try_from(button)
            .ok()
            .and_then(|button| self.joybuttons.get(button))
            .is_some_and(|&held| held)
    }

    /// Forgets everything held, as at the start of a level.
    fn clear(&mut self) {
        self.gamekeydown = [false; NUMKEYS];
        self.joyxmove = 0;
        self.joyymove = 0;
        self.mousex = 0;
        self.mousey = 0;
        self.mousebuttons = [false; 3];
        self.joybuttons = [false; 4];
    }

    /// The movement and buttons part of `G_BuildTiccmd`: builds a
    /// ticcmd from all of the available inputs. `ticdup` is how many
    /// tics a command stands for, 1 outside of slow network games.
    fn build(&mut self, ticdup: i32) -> TicCmd {
        let c = self.controls;
        let mut cmd = TicCmd::default();
        let mut turn: i32 = 0;

        let strafe = self.key(c.key_strafe)
            || self.mousebutton(c.mousebstrafe)
            || self.joybutton(c.joybstrafe);
        let speed = (self.key(c.key_speed) || self.joybutton(c.joybspeed)) as usize;

        let mut forward = 0;
        let mut side = 0;

        // use two stage accelerative turning
        // on the keyboard and joystick
        if self.joyxmove < 0 || self.joyxmove > 0 || self.key(c.key_right) || self.key(c.key_left) {
            self.turnheld += ticdup;
        } else {
            self.turnheld = 0;
        }

        let tspeed = if self.turnheld < SLOWTURNTICS {
            // slow turn
            2
        } else {
            speed
        };

        // let movement keys cancel each other out
        if strafe {
            if self.key(c.key_right) {
                side += SIDEMOVE[speed];
            }
            if self.key(c.key_left) {
                side -= SIDEMOVE[speed];
            }
            if self.joyxmove > 0 {
                side += SIDEMOVE[speed];
            }
            if self.joyxmove < 0 {
                side -= SIDEMOVE[speed];
            }
        } else {
            if self.key(c.key_right) {
                turn -= ANGLETURN[tspeed];
            }
            if self.key(c.key_left) {
                turn += ANGLETURN[tspeed];
            }
            if self.joyxmove > 0 {
                turn -= ANGLETURN[tspeed];
            }
            if self.joyxmove < 0 {
                turn += ANGLETURN[tspeed];
            }
        }

        if self.key(c.key_up) || self.key(c.key_up2) {
            forward += FORWARDMOVE[speed];
        }
        if self.key(c.key_down) || self.key(c.key_down2) {
            forward -= FORWARDMOVE[speed];
        }
        if self.joyymove < 0 {
            forward += FORWARDMOVE[speed];
        }
        if self.joyymove > 0 {
            forward -= FORWARDMOVE[speed];
        }
        if self.key(c.key_straferight) || self.key(c.key_straferight2) {
            side += SIDEMOVE[speed];
        }
        if self.key(c.key_strafeleft) || self.key(c.key_strafeleft2) {
            side -= SIDEMOVE[speed];
        }

        // buttons
        // (The letter of a chat message would be taken here.)

        if self.key(c.key_fire) || self.mousebutton(c.mousebfire) || self.joybutton(c.joybfire) {
            cmd.buttons |= BT_ATTACK;
        }

        if self.key(c.key_use) || self.key(c.key_use2) || self.joybutton(c.joybuse) {
            cmd.buttons |= BT_USE;
            // clear double clicks if hit use button
            self.dclicks = 0;
        }

        // chainsaw overrides
        for i in 0..8 {
            if self.key(b'1' as usize + i) {
                cmd.buttons |= BT_CHANGE;
                cmd.buttons |= (i as u8) << BT_WEAPONSHIFT;
                break;
            }
        }

        // mouse
        if self.mousebutton(c.mousebforward) {
            forward += FORWARDMOVE[speed];
        }

        // forward double click
        if self.mousebutton(c.mousebforward) != self.dclickstate && self.dclicktime > 1 {
            self.dclickstate = self.mousebutton(c.mousebforward);
            if self.dclickstate {
                self.dclicks += 1;
            }
            if self.dclicks == 2 {
                cmd.buttons |= BT_USE;
                self.dclicks = 0;
            } else {
                self.dclicktime = 0;
            }
        } else {
            self.dclicktime += ticdup;
            if self.dclicktime > 20 {
                self.dclicks = 0;
                self.dclickstate = false;
            }
        }

        // strafe double click
        let bstrafe = self.mousebutton(c.mousebstrafe) || self.joybutton(c.joybstrafe);
        if bstrafe != self.dclickstate2 && self.dclicktime2 > 1 {
            self.dclickstate2 = bstrafe;
            if self.dclickstate2 {
                self.dclicks2 += 1;
            }
            if self.dclicks2 == 2 {
                cmd.buttons |= BT_USE;
                self.dclicks2 = 0;
            } else {
                self.dclicktime2 = 0;
            }
        } else {
            self.dclicktime2 += ticdup;
            if self.dclicktime2 > 20 {
                self.dclicks2 = 0;
                self.dclickstate2 = false;
            }
        }

        if c.mouse_move {
            forward += self.mousey;
        }
        if strafe {
            side += self.mousex * 2;
        } else {
            turn -= self.mousex * 0x8;
        }

        self.mousex = 0;
        self.mousey = 0;

        forward = forward.clamp(-MAXPLMOVE, MAXPLMOVE);
        side = side.clamp(-MAXPLMOVE, MAXPLMOVE);

        cmd.forwardmove = cmd.forwardmove.wrapping_add(forward as i8);
        cmd.sidemove = cmd.sidemove.wrapping_add(side as i8);
        cmd.angleturn = turn as i16;
        cmd
    }

    /// The part of `G_Responder` that notes what is held.
    fn event(&mut self, ev: Event) -> bool {
        match ev {
            Event::KeyDown(key) => {
                if key < NUMKEYS {
                    self.gamekeydown[key] = true;
                }
                // eat key down events
                true
            }
            Event::KeyUp(key) => {
                if key < NUMKEYS {
                    self.gamekeydown[key] = false;
                }
                // always let key up events filter down
                false
            }
            Event::Mouse { buttons, x, y } => {
                self.mousebuttons[0] = buttons & 1 != 0;
                self.mousebuttons[1] = buttons & 2 != 0;
                self.mousebuttons[2] = buttons & 4 != 0;
                self.mousex = x.wrapping_mul(self.controls.mouse_sensitivity + 5) / 10;
                self.mousey = y.wrapping_mul(self.controls.mouse_sensitivity + 5) / 10;
                // eat events
                true
            }
            Event::Joystick { buttons, x, y } => {
                self.joybuttons[0] = buttons & 1 != 0;
                self.joybuttons[1] = buttons & 2 != 0;
                self.joybuttons[2] = buttons & 4 != 0;
                self.joybuttons[3] = buttons & 8 != 0;
                self.joyxmove = x;
                self.joyymove = y;
                // eat events
                true
            }
        }
    }
}

// DOOM Par Times
const PARS: [[i32; 10]; 4] = [
    [0; 10],
    [0, 30, 75, 120, 90, 165, 180, 180, 30, 165],
    [0, 90, 90, 90, 120, 90, 360, 240, 30, 170],
    [0, 90, 45, 90, 150, 90, 90, 165, 30, 135],
];

// DOOM II Par Times
const CPARS: [i32; 32] = [
    30, 90, 120, 120, 90, 150, 120, 120, 270, 90, // 1-10
    210, 150, 150, 150, 210, 150, 420, 150, 210, 150, // 11-20
    240, 150, 180, 150, 150, 300, 330, 420, 300, 180, // 21-30
    120, 30, // 31-32
];

/// The game: what `g_game.c` keeps.
#[derive(Clone, Debug)]
pub struct Game {
    pub mode: GameMode,
    pub action: GameAction,
    pub state: GameState,
    pub skill: Skill,
    pub episode: i32,
    pub map: i32,
    pub respawnparm: bool,
    pub fastparm: bool,
    pub nomonsters: bool,
    /// 0 for none, 1 for deathmatch, 2 for the later rules.
    pub deathmatch: i32,
    /// only true if packets are broadcast
    pub netgame: bool,
    pub playeringame: [bool; MAXPLAYERS],
    /// player taking events and displaying
    pub consoleplayer: usize,
    /// view being displayed
    pub displayplayer: usize,
    pub paused: bool,
    /// send a pause event next tic
    pub sendpause: bool,
    /// send a save event next tic
    sendsave: bool,
    /// ok to save / end game
    pub usergame: bool,
    pub viewactive: bool,
    /// The menu is up, which holds a game played alone.
    pub menuactive: bool,
    pub gametic: i32,
    /// gametic at level start
    pub levelstarttic: i32,

    /// The level being played, or the last one played.
    pub world: Option<World>,
    /// What the next level takes over, while no level holds it.
    carry: Carry,

    /// The sounds and the music started and stopped, in order, for
    /// whoever plays them to take.
    pub sounds: Vec<SoundEvent>,

    /// parms for world map / intermission
    pub wminfo: WbStart,
    pub secretexit: bool,
    /// The texture of the sky, for the renderer.
    pub skytexture: i32,

    d_skill: Skill,
    d_episode: i32,
    d_map: i32,

    pub demoplayback: bool,
    /// only true if playing back a netgame demo
    pub netdemo: bool,
    pub demorecording: bool,
    demobuffer: Vec<u8>,
    demo_p: usize,
    demoend: usize,
    /// quit after playing a demo from cmdline
    pub singledemo: bool,
    /// A demo ended and the next thing in the title loop is wanted
    /// (`D_AdvanceDemo`).
    pub advancedemo: bool,
    /// The tics a title picture has left (`pagetic`).
    pub pagetic: i32,
    /// The program is to end: a demo from the command line ended, or
    /// one was recorded.
    pub quit: bool,
    /// A demo that was recorded to its end.
    pub recorded: Option<Vec<u8>>,

    pub savegameslot: i32,
    pub savedescription: String,
    /// The messages at the top of the screen.
    pub hud: Hud,
    /// The map of the level.
    pub automap: Automap,
    /// The bar at the bottom of the screen.
    pub status_bar: StatusBar,
    /// The tally and the map between levels.
    pub intermission: Intermission,
    /// The end of an episode.
    pub finale: Finale,
    /// Set when the game wants the menu up (`M_StartControlPanel`):
    /// whoever hands the events on takes it.
    pub startmenu: bool,
    /// A saved game to load.
    savebuffer: Vec<u8>,
    /// Why the saved game that was to be loaded was not: whoever shows
    /// messages takes it.
    pub load_error: Option<String>,
    /// A game that was saved, with its slot: the file to write.
    pub saved: Option<(i32, Vec<u8>)>,
    /// A picture of the screen is wanted: whoever has the screen takes
    /// it.
    pub screenshot: bool,

    pub input: Input,
    /// Whether the computers of a network game still agree.
    pub consistancy: Consistancy,
}

impl Game {
    /// The game as it is when the program has started and nothing is
    /// played yet.
    pub fn new(mode: GameMode) -> Game {
        let settings = GameSettings::single_player(mode, Skill::Baby, 1, 1);
        Game {
            mode,
            action: GameAction::Nothing,
            state: GameState::DemoScreen,
            skill: Skill::Baby,
            episode: 1,
            map: 1,
            respawnparm: false,
            fastparm: false,
            nomonsters: false,
            deathmatch: 0,
            netgame: false,
            playeringame: [true, false, false, false],
            consoleplayer: 0,
            displayplayer: 0,
            paused: false,
            sendpause: false,
            sendsave: false,
            usergame: false,
            viewactive: false,
            menuactive: false,
            gametic: 0,
            levelstarttic: 0,
            world: None,
            carry: Carry {
                speeds: Default::default(),
                ..Carry::new_game(&settings)
            },
            sounds: Vec::new(),
            wminfo: WbStart::default(),
            secretexit: false,
            skytexture: 0,
            d_skill: Skill::Baby,
            d_episode: 1,
            d_map: 1,
            demoplayback: false,
            netdemo: false,
            demorecording: false,
            demobuffer: Vec::new(),
            demo_p: 0,
            demoend: 0,
            singledemo: false,
            advancedemo: false,
            pagetic: 0,
            quit: false,
            recorded: None,
            savegameslot: 0,
            savedescription: String::new(),
            hud: Hud::new(),
            automap: Automap::new(),
            status_bar: StatusBar::new(mode),
            intermission: Intermission::new(),
            finale: Finale::new(),
            startmenu: false,
            savebuffer: Vec::new(),
            load_error: None,
            saved: None,
            screenshot: false,
            input: Input::default(),
            consistancy: Consistancy::default(),
        }
    }

    /// What a level is set up with.
    fn settings(&self) -> GameSettings {
        GameSettings {
            mode: self.mode,
            skill: self.skill,
            episode: self.episode,
            map: self.map,
            deathmatch: self.deathmatch,
            netgame: self.netgame,
            nomonsters: self.nomonsters,
            respawnparm: self.respawnparm,
            fastparm: self.fastparm,
            consoleplayer: self.consoleplayer,
            playeringame: self.playeringame,
        }
    }

    /// `S_SetSfxVolume`: the maximum volume of a sound effect, 0-15.
    pub fn set_sfx_volume(&mut self, volume: i32) {
        self.carry.snd_sfx_volume = volume;
        if let Some(world) = self.world.as_mut() {
            world.snd_sfx_volume = volume;
        }
    }

    /// Whether sounds are started at all. They are, unless this is
    /// called. Starting a sound takes a number from the random
    /// numbers that do not affect play, but do pick the face in the
    /// status bar and the like.
    pub fn set_sound_starts(&mut self, starts: bool) {
        self.carry.sound_starts = starts;
        if let Some(world) = self.world.as_mut() {
            world.sound_starts = starts;
        }
    }

    /// `S_StartSound` with no origin: a sound from nowhere in the
    /// level, as those of the menu are.
    pub fn start_sound(&mut self, sfx: usize) {
        if !self.carry.sound_starts {
            return;
        }
        let volume = self.carry.snd_sfx_volume;
        let rng = match self.world.as_mut() {
            Some(world) => &mut world.rng,
            None => &mut self.carry.rng,
        };
        self.sounds.extend(start_plain(rng, sfx, volume));
    }

    /// `S_ChangeMusic`, by the name of the piece in the table.
    pub fn change_music(&mut self, name: &str, looping: bool) {
        let music = S_MUSIC
            .iter()
            .position(|piece| *piece == name)
            .unwrap_or_else(|| panic!("Bad music name {name}"));
        self.sounds.push(SoundEvent::ChangeMusic { music, looping });
    }

    /// `M_Random`, from wherever the random numbers are just now.
    pub fn m_random(&mut self) -> i32 {
        match self.world.as_mut() {
            Some(world) => world.rng.m_random(),
            None => self.carry.rng.m_random(),
        }
    }

    /// Takes the players and the random numbers back out of the level
    /// that held them.
    fn reclaim(&mut self) {
        if let Some(world) = self.world.take() {
            self.carry.players = world.players;
            self.carry.rng = world.rng;
        }
    }

    /// `G_BuildTiccmd`: builds a ticcmd from all of the available
    /// inputs or reads it from the demo buffer. If recording a demo,
    /// write it out.
    pub fn build_ticcmd(&mut self) -> TicCmd {
        let mut cmd = self.input.build(self.consistancy.ticdup);
        cmd.chatchar = self.hud.dequeue_chat_char();

        // special buttons
        if self.sendpause {
            self.sendpause = false;
            cmd.buttons = BT_SPECIAL | BTS_PAUSE;
        }

        if self.sendsave {
            self.sendsave = false;
            cmd.buttons = BT_SPECIAL | BTS_SAVEGAME | ((self.savegameslot as u8) << BTS_SAVESHIFT);
        }

        cmd
    }

    /// The command of the number `maketic` for a network game: with it
    /// goes where this computer has the player.
    pub fn build_net_ticcmd(&mut self, maketic: i32) -> TicCmd {
        TicCmd {
            consistancy: self.consistancy.of(self.consoleplayer, maketic),
            ..self.build_ticcmd()
        }
    }

    /// `G_DoLoadLevel`
    fn do_load_level(&mut self, wad: &Wad, pictures: &impl PictureLookup) -> Result<(), WadError> {
        // DOOM determines the sky texture to be used depending on the
        // current episode, and the game version.
        if self.mode == GameMode::Commercial {
            self.skytexture = pictures.texture_num_for_name(&lump_name(if self.map < 12 {
                "SKY1"
            } else if self.map < 21 {
                "SKY2"
            } else {
                "SKY3"
            }))?;
        }

        self.levelstarttic = self.gametic;
        self.state = GameState::Level;

        self.reclaim();
        for (i, player) in self.carry.players.iter_mut().enumerate() {
            if self.playeringame[i] && player.playerstate == PlayerState::Dead {
                player.playerstate = PlayerState::Reborn;
            }
            player.frags = Default::default();
        }

        // S_Start: kills playing sounds at start of level, determines
        // music if any, changes music.
        self.sounds.push(SoundEvent::StopAll);
        let music = if self.mode == GameMode::Commercial {
            MUS_RUNNIN as i32 + self.map - 1
        } else if self.episode < 4 {
            MUS_E1M1 as i32 + (self.episode - 1) * 9 + self.map - 1
        } else {
            // Song - Who? - Where?
            const SPMUS: [usize; 9] = [
                MUS_E3M4, // American	e4m1
                MUS_E3M2, // Romero	e4m2
                MUS_E3M3, // Shawn	e4m3
                MUS_E1M5, // American	e4m4
                MUS_E2M7, // Tim 	e4m5
                MUS_E2M4, // Romero	e4m6
                MUS_E2M6, // J.Anderson	e4m7 CHIRON.WAD
                MUS_E2M5, // Shawn	e4m8
                MUS_E1M9, // Tim		e4m9
            ];
            SPMUS[(self.map - 1) as usize] as i32
        };
        self.sounds.push(SoundEvent::ChangeMusic {
            music: music as usize,
            looping: true,
        });

        let mut world = World::load(wad, pictures, self.settings(), self.carry.clone())?;
        self.sounds.append(&mut world.sounds);
        self.world = Some(world);
        // view the guy you are playing
        self.displayplayer = self.consoleplayer;
        self.action = GameAction::Nothing;

        // clear cmd building stuff
        self.input.clear();
        self.sendpause = false;
        self.sendsave = false;
        self.paused = false;
        Ok(())
    }

    /// `G_Responder`: get info needed to make ticcmd_ts for the
    /// players. Returns whether the event was taken.
    ///
    /// The menu, the messages, the status bar and the map, which see
    /// an event before the keys of the game do, are not asked yet.
    pub fn responder(&mut self, ev: Event) -> bool {
        // allow spy mode changes even during the demo
        if self.state == GameState::Level
            && ev == Event::KeyDown(KEY_F12)
            && (self.singledemo || self.deathmatch == 0)
        {
            // spy mode
            loop {
                self.displayplayer += 1;
                if self.displayplayer == MAXPLAYERS {
                    self.displayplayer = 0;
                }
                if self.playeringame[self.displayplayer] || self.displayplayer == self.consoleplayer
                {
                    break;
                }
            }
            return true;
        }

        // any other key pops up menu if in demos
        if self.action == GameAction::Nothing
            && !self.singledemo
            && (self.demoplayback || self.state == GameState::DemoScreen)
        {
            let wanted = match ev {
                Event::KeyDown(_) => true,
                Event::Mouse { buttons, .. } | Event::Joystick { buttons, .. } => buttons != 0,
                Event::KeyUp(_) => false,
            };
            if wanted {
                // M_StartControlPanel
                self.startmenu = true;
            }
            return wanted;
        }

        if self.state == GameState::Level {
            // (The heads-up display has the event first.)
            let mut hud = std::mem::take(&mut self.hud);
            let eaten = hud.responder(self, ev);
            self.hud = hud;
            for sfx in std::mem::take(&mut self.hud.sounds) {
                self.start_sound(sfx);
            }
            if eaten {
                // chat ate the event
                return true;
            }
            if self.status_bar_responder(ev) {
                // status window ate it
                return true;
            }
            let mut automap = std::mem::take(&mut self.automap);
            let eaten = automap.responder(self, ev);
            self.automap = automap;
            if eaten {
                // automap ate it
                return true;
            }
        }

        if self.state == GameState::Finale && self.finale.responder(matches!(ev, Event::KeyDown(_)))
        {
            // finale ate the event
            return true;
        }

        if ev == Event::KeyDown(KEY_PAUSE) {
            self.sendpause = true;
            return true;
        }

        self.input.event(ev)
    }

    /// `G_Ticker`: make ticcmd_ts for the players. `cmds` holds what
    /// each player asks for in this tic; while a demo plays, its
    /// commands take their place.
    ///
    /// Unlike the original, this counts `gametic` up itself when the
    /// tic is done.
    pub fn ticker(
        &mut self,
        wad: &Wad,
        pictures: &impl PictureLookup,
        cmds: &[TicCmd; MAXPLAYERS],
    ) -> Result<(), WadError> {
        // do player reborns if needed
        for i in 0..MAXPLAYERS {
            let reborn = self.playeringame[i]
                && self
                    .world
                    .as_ref()
                    .is_some_and(|world| world.players[i].playerstate == PlayerState::Reborn);
            if reborn {
                self.do_reborn(i);
            }
        }

        // do things to change the game state
        while self.action != GameAction::Nothing {
            match self.action {
                GameAction::LoadLevel => self.do_load_level(wad, pictures)?,
                GameAction::NewGame => self.do_new_game(wad, pictures)?,
                GameAction::LoadGame => self.do_load_game(wad, pictures),
                GameAction::SaveGame => self.do_save_game(),
                GameAction::PlayDemo => self.do_play_demo(wad, pictures)?,
                GameAction::Completed => self.do_completed(wad)?,
                GameAction::Victory => self.start_finale(),
                GameAction::WorldDone => self.do_world_done(wad, pictures)?,
                GameAction::Screenshot => {
                    // M_ScreenShot
                    self.screenshot = true;
                    if let Some(world) = self.world.as_mut() {
                        world.players[self.consoleplayer].message = Some("screen shot");
                    }
                    self.action = GameAction::Nothing;
                }
                GameAction::Nothing => {}
            }
        }

        // get commands, check consistancy,
        // and build new consistancy check
        let mut tic = [TicCmd::default(); MAXPLAYERS];
        for i in 0..MAXPLAYERS {
            if self.playeringame[i] {
                let mut cmd = cmds[i];

                if self.demoplayback {
                    self.read_demo_ticcmd(&mut cmd);
                }
                if self.demorecording {
                    self.write_demo_ticcmd(&mut cmd);
                }

                if let Some(world) = self.world.as_mut() {
                    if let Some(message) = turbo(self.gametic, i, &cmd) {
                        world.players[self.consoleplayer].message = Some(message);
                    }
                    if self.netgame && !self.netdemo {
                        self.consistancy.check(self.gametic, i, &cmd, world);
                    }
                }
                tic[i] = cmd;
            }
        }

        // check for special buttons
        for (i, cmd) in tic.iter().enumerate() {
            if self.playeringame[i] && cmd.buttons & BT_SPECIAL != 0 {
                match cmd.buttons & BT_SPECIALMASK {
                    BTS_PAUSE => {
                        self.paused ^= true;
                        self.sounds.push(if self.paused {
                            SoundEvent::PauseMusic
                        } else {
                            SoundEvent::ResumeMusic
                        });
                    }
                    // A demo does not save. In the original it does,
                    // over the game that was saved in the slot it
                    // names. No demo of the game presses this.
                    BTS_SAVEGAME if !self.demoplayback => {
                        if self.savedescription.is_empty() {
                            self.savedescription = "NET GAME".to_string();
                        }
                        self.savegameslot = ((cmd.buttons & BTS_SAVEMASK) >> BTS_SAVESHIFT) as i32;
                        self.action = GameAction::SaveGame;
                    }
                    _ => {}
                }
            }
        }

        // do main actions
        if self.state == GameState::Level {
            if let Some(world) = self.world.as_mut() {
                for i in 0..MAXPLAYERS {
                    if self.playeringame[i] {
                        world.players[i].cmd = tic[i];
                    }
                }

                // `P_Ticker` does nothing while the game is paused, or
                // while the menu is up in a game played alone.
                let held = self.paused
                    || (!self.netgame
                        && self.menuactive
                        && !self.demoplayback
                        && world.players[self.consoleplayer].viewz.0 != 1);
                if !held {
                    world.ticker();
                }
                self.sounds.append(&mut world.sounds);
                if std::mem::take(&mut world.am_stop) && self.automap.active {
                    // don't die in auto map, switch view prior to dying
                    self.stop_automap();
                }
            }
            if let Some(world) = self.world.as_mut() {
                let start = std::mem::take(&mut world.st_start);
                if start {
                    self.status_bar.start(world);
                }
                self.status_bar.ticker(world);
                self.automap.ticker(world);
                if start {
                    self.hud
                        .start(wad, self.mode, self.episode, self.map, self.consoleplayer)?;
                }
                self.hud.ticker(world, self.mode);
                if self.carry.sound_starts {
                    for sfx in std::mem::take(&mut self.hud.sounds) {
                        self.sounds
                            .extend(start_plain(&mut world.rng, sfx, world.snd_sfx_volume));
                    }
                }

                // `G_ExitLevel` and `G_SecretExitLevel`
                match world.exit.take() {
                    Some(Exit::Normal) => self.exit_level(),
                    Some(Exit::Secret) => self.secret_exit_level(wad),
                    None => {}
                }
            }
        }
        if self.state != GameState::Level {
            let mut music = None;
            if let Some(world) = self.world.as_mut() {
                // The commands go to the players in every state.
                for i in 0..MAXPLAYERS {
                    if self.playeringame[i] {
                        world.players[i].cmd = tic[i];
                    }
                }

                match self.state {
                    GameState::Intermission => {
                        self.intermission.snd_sfx_volume =
                            world.sound_starts.then_some(world.snd_sfx_volume);
                        let over = self
                            .intermission
                            .ticker(&mut world.players, &mut world.rng);
                        self.sounds.append(&mut self.intermission.started);
                        if let Some(name) = self.intermission.music_change.take() {
                            music = Some(name);
                        }
                        if over {
                            // WI_End
                            self.world_done();
                        }
                    }
                    GameState::Finale => {
                        let done = self.finale.ticker(&world.players);
                        if world.sound_starts {
                            for sfx in std::mem::take(&mut self.finale.sounds) {
                                self.sounds.extend(start_plain(
                                    &mut world.rng,
                                    sfx,
                                    world.snd_sfx_volume,
                                ));
                            }
                        }
                        if let Some(name) = self.finale.music_change.take() {
                            music = Some(name);
                        }
                        if done == FinaleAction::WorldDone {
                            self.action = GameAction::WorldDone;
                        }
                    }
                    _ => {}
                }
            }
            if let Some(name) = music {
                self.change_music(name, name != "bunny");
            }
        }
        if self.state == GameState::DemoScreen {
            // D_PageTicker: handles timing for warped projection
            self.pagetic -= 1;
            if self.pagetic < 0 {
                // D_AdvanceDemo
                self.advancedemo = true;
            }
        }

        self.gametic += 1;
        Ok(())
    }

    //
    // PLAYER STRUCTURE FUNCTIONS
    // also see P_SpawnPlayer in P_Things
    //

    /// `G_PlayerFinishLevel`: can when a player completes a level.
    fn player_finish_level(&mut self, player: usize) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        let p = &mut world.players[player];

        p.powers = Default::default();
        p.cards = Default::default();
        // cancel ir gogles
        p.extralight = 0;
        // cancel ir gogles
        p.fixedcolormap = 0;
        // no palette changes
        p.damagecount = 0;
        p.bonuscount = 0;

        // cancel invisibility
        if let Some(mo) = p.mo {
            world.thinkers.mobj_mut(mo).flags &= !MF_SHADOW;
        }
    }

    /// `G_DoReborn`
    fn do_reborn(&mut self, playernum: usize) {
        if !self.netgame {
            // reload the level from scratch
            self.action = GameAction::LoadLevel;
        } else if let Some(world) = self.world.as_mut() {
            world.reborn_in_place(playernum);
        }
    }

    /// `G_ExitLevel`
    pub fn exit_level(&mut self) {
        self.secretexit = false;
        self.action = GameAction::Completed;
    }

    /// `G_SecretExitLevel`: here's for the german edition.
    pub fn secret_exit_level(&mut self, wad: &Wad) {
        // IF NO WOLF3D LEVELS, NO SECRET EXIT!
        self.secretexit =
            !(self.mode == GameMode::Commercial && wad.check_num_for_name("map31").is_none());
        self.action = GameAction::Completed;
    }

    /// `G_DoCompleted`
    fn do_completed(&mut self, wad: &Wad) -> Result<(), WadError> {
        self.action = GameAction::Nothing;

        for i in 0..MAXPLAYERS {
            if self.playeringame[i] {
                // take away cards and stuff
                self.player_finish_level(i);
            }
        }

        if self.automap.active {
            self.stop_automap();
        }

        let Some(world) = self.world.as_mut() else {
            return Ok(());
        };

        if self.mode != GameMode::Commercial {
            match self.map {
                8 => {
                    self.action = GameAction::Victory;
                    return Ok(());
                }
                9 => {
                    for player in world.players.iter_mut() {
                        player.didsecret = true;
                    }
                }
                _ => {}
            }
        }

        self.wminfo.didsecret = world.players[self.consoleplayer].didsecret;
        self.wminfo.epsd = self.episode - 1;
        self.wminfo.last = self.map - 1;

        // wminfo.next is 0 biased, unlike gamemap
        if self.mode == GameMode::Commercial {
            if self.secretexit {
                match self.map {
                    15 => self.wminfo.next = 30,
                    31 => self.wminfo.next = 31,
                    _ => {}
                }
            } else {
                self.wminfo.next = match self.map {
                    31 | 32 => 15,
                    map => map,
                };
            }
        } else if self.secretexit {
            // go to secret level
            self.wminfo.next = 8;
        } else if self.map == 9 {
            // returning from secret level
            match self.episode {
                1 => self.wminfo.next = 3,
                2 => self.wminfo.next = 5,
                3 => self.wminfo.next = 6,
                4 => self.wminfo.next = 2,
                _ => {}
            }
        } else {
            // go to next level
            self.wminfo.next = self.map;
        }

        self.wminfo.maxkills = world.totalkills;
        self.wminfo.maxitems = world.totalitems;
        self.wminfo.maxsecret = world.totalsecret;
        self.wminfo.maxfrags = 0;
        self.wminfo.partime = if self.mode == GameMode::Commercial {
            35 * CPARS.get((self.map - 1) as usize).copied().unwrap_or(0)
        } else {
            let pars = PARS.get(self.episode as usize).copied().unwrap_or([0; 10]);
            35 * pars.get(self.map as usize).copied().unwrap_or(0)
        };
        self.wminfo.pnum = self.consoleplayer;

        for i in 0..MAXPLAYERS {
            let p = &world.players[i];
            self.wminfo.plyr[i] = WbPlayer {
                ingame: self.playeringame[i],
                skills: p.killcount,
                sitems: p.itemcount,
                ssecret: p.secretcount,
                stime: world.leveltime,
                frags: p.frags,
            };
        }

        self.state = GameState::Intermission;
        self.viewactive = false;
        self.automap.active = false;

        let deathmatch = self.deathmatch != 0;
        let world = self.world.as_mut().expect("a level was played");
        self.intermission.start(
            &self.wminfo,
            self.mode,
            deathmatch,
            self.netgame,
            self.playeringame,
            wad,
            &mut world.rng,
        )?;
        // The intermission sets some of these right for itself.
        self.wminfo = self.intermission.wbs;
        Ok(())
    }

    /// Hands an event to the status bar (`ST_Responder`).
    pub(crate) fn status_bar_responder(&mut self, ev: Event) -> bool {
        let mut status_bar = std::mem::take(&mut self.status_bar);
        let eaten = status_bar.responder(self, ev);
        self.status_bar = status_bar;
        match self.status_bar.music_change.take() {
            Some(Music::Map(number)) => self.sounds.push(SoundEvent::ChangeMusic {
                music: MUS_E1M1 + number as usize,
                looping: true,
            }),
            Some(Music::Piece(number)) => self.sounds.push(SoundEvent::ChangeMusic {
                music: MUS_RUNNIN + number as usize - 1,
                looping: true,
            }),
            None => {}
        }
        eaten
    }

    /// `AM_Stop`
    fn stop_automap(&mut self) {
        let mut automap = std::mem::take(&mut self.automap);
        automap.stop(self);
        self.automap = automap;
    }

    /// `F_StartFinale`
    fn start_finale(&mut self) {
        self.action = GameAction::Nothing;
        self.state = GameState::Finale;
        self.viewactive = false;
        let speeds = self
            .world
            .as_ref()
            .map(|world| world.speeds)
            .unwrap_or_default();
        self.finale.start(self.mode, self.episode, self.map, speeds);
    }

    /// `G_WorldDone`: the intermission is over.
    pub fn world_done(&mut self) {
        self.action = GameAction::WorldDone;

        if self.secretexit {
            if let Some(world) = self.world.as_mut() {
                world.players[self.consoleplayer].didsecret = true;
            }
        }

        if self.mode == GameMode::Commercial {
            match self.map {
                15 | 31 if !self.secretexit => {}
                6 | 11 | 15 | 20 | 30 | 31 => self.start_finale(),
                _ => {}
            }
        }
    }

    /// `G_DoWorldDone`
    fn do_world_done(&mut self, wad: &Wad, pictures: &impl PictureLookup) -> Result<(), WadError> {
        self.state = GameState::Level;
        self.map = self.wminfo.next + 1;
        self.do_load_level(wad, pictures)?;
        self.action = GameAction::Nothing;
        self.viewactive = true;
        Ok(())
    }

    /// `G_LoadGame`: can be called by the startup code or the menu
    /// task. Takes the bytes of the file.
    pub fn load_game(&mut self, save: Vec<u8>) {
        self.savebuffer = save;
        self.action = GameAction::LoadGame;
    }

    /// `G_DoLoadGame`. Where the original ends the program, or goes on
    /// with what it has read so far, this goes on with the game it had.
    fn do_load_game(&mut self, wad: &Wad, pictures: &impl PictureLookup) {
        self.action = GameAction::Nothing;

        let save = std::mem::take(&mut self.savebuffer);
        let mut loaded = self.clone();
        match loaded.read_saved_game(&save, wad, pictures) {
            Ok(()) => *self = loaded,
            Err(err) => self.load_error = Some(err.to_string()),
        }
    }

    /// The reading of `G_DoLoadGame`. After an error the game is not
    /// fit to be played.
    fn read_saved_game(
        &mut self,
        save: &[u8],
        wad: &Wad,
        pictures: &impl PictureLookup,
    ) -> Result<(), WadError> {
        let bad = |err: String| WadError::BadLump(err);
        let mut rd = Reader::new(save, SAVESTRINGSIZE);

        // skip the description field
        let mut vcheck = [0u8; VERSIONSIZE];
        let version = format!("version {VERSION}");
        vcheck[..version.len()].copy_from_slice(version.as_bytes());
        let found = save.get(SAVESTRINGSIZE..SAVESTRINGSIZE + VERSIONSIZE);
        let same = found.is_some_and(|found| {
            // The original compares up to the first zero byte.
            let end = found.iter().position(|&b| b == 0).unwrap_or(VERSIONSIZE);
            found[..end] == *version.as_bytes()
        });
        if !same {
            return Err(bad("the saved game is of another version".to_string()));
        }
        rd.pos += VERSIONSIZE;

        let mut byte = || rd.byte().map_err(bad);
        let skill = Skill::from_number(byte()? as i32)
            .ok_or_else(|| bad("the saved game has an unknown skill".to_string()))?;
        let episode = byte()? as i32;
        let map = byte()? as i32;
        for i in 0..MAXPLAYERS {
            self.playeringame[i] = byte()? != 0;
        }
        if !self.playeringame[self.consoleplayer] {
            return Err(bad("the saved game is without the player".to_string()));
        }

        // load a base level
        self.init_new(wad, pictures, skill, episode, map)?;

        // get the times
        let a = byte()? as i32;
        let b = byte()? as i32;
        let c = byte()? as i32;

        let world = self.world.as_mut().expect("a game was started");
        world.leveltime = (a << 16) + (b << 8) + c;

        // dearchive all the modifications
        world.unarchive(&mut rd).map_err(bad)?;

        if rd.byte().map_err(bad)? != 0x1d {
            return Err(bad("Bad savegame".to_string()));
        }

        // (The view is set to its size again and the border drawn.)
        Ok(())
    }

    /// `G_DoSaveGame`: the file is left in `saved` for whoever runs
    /// the game to write. It may be as long as the level makes it: the
    /// original ends with an error past a megabyte.
    pub fn do_save_game(&mut self) {
        self.action = GameAction::Nothing;
        let Some(world) = self.world.as_mut() else {
            return;
        };

        let mut save = vec![0u8; SAVESTRINGSIZE + VERSIONSIZE];
        let description = self.savedescription.as_bytes();
        let length = description.len().min(SAVESTRINGSIZE);
        save[..length].copy_from_slice(&description[..length]);
        let version = format!("version {VERSION}");
        save[SAVESTRINGSIZE..SAVESTRINGSIZE + version.len()].copy_from_slice(version.as_bytes());

        save.push(self.skill as u8);
        save.push(self.episode as u8);
        save.push(self.map as u8);
        for ingame in self.playeringame {
            save.push(ingame as u8);
        }
        save.push((world.leveltime >> 16) as u8);
        save.push((world.leveltime >> 8) as u8);
        save.push(world.leveltime as u8);

        world.archive(&mut save);

        // consistancy marker
        save.push(0x1d);

        self.saved = Some((self.savegameslot, save));
        self.savedescription.clear();

        world.players[self.consoleplayer].message = Some(GGSAVED);

        // (The border is drawn again.)
    }

    /// `G_ScreenShot`
    pub fn screen_shot(&mut self) {
        self.action = GameAction::Screenshot;
    }

    /// `G_SaveGame`: called by the menu task. Description is a 24 byte
    /// text string.
    pub fn save_game(&mut self, slot: i32, description: &str) {
        self.savegameslot = slot;
        self.savedescription = description.to_string();
        self.sendsave = true;
    }

    /// `G_DeferedInitNew`: can be called by the startup code or the
    /// menu task, consoleplayer, displayplayer, playeringame[] should
    /// be set.
    pub fn defered_init_new(&mut self, skill: Skill, episode: i32, map: i32) {
        self.d_skill = skill;
        self.d_episode = episode;
        self.d_map = map;
        self.action = GameAction::NewGame;
    }

    /// `G_DoNewGame`
    fn do_new_game(&mut self, wad: &Wad, pictures: &impl PictureLookup) -> Result<(), WadError> {
        self.demoplayback = false;
        self.netdemo = false;
        self.netgame = false;
        self.deathmatch = 0;
        self.playeringame[1] = false;
        self.playeringame[2] = false;
        self.playeringame[3] = false;
        self.respawnparm = false;
        self.fastparm = false;
        self.nomonsters = false;
        self.consoleplayer = 0;
        self.init_new(wad, pictures, self.d_skill, self.d_episode, self.d_map)?;
        self.action = GameAction::Nothing;
        Ok(())
    }

    /// `G_InitNew`: starts a game at once. The settings of the game
    /// (players, deathmatch, monsters) should be set before.
    pub fn init_new(
        &mut self,
        wad: &Wad,
        pictures: &impl PictureLookup,
        skill: Skill,
        episode: i32,
        map: i32,
    ) -> Result<(), WadError> {
        if self.paused {
            self.paused = false;
            self.sounds.push(SoundEvent::ResumeMusic);
        }

        // This was quite messy with SPECIAL and commented parts.
        // Supposedly hacks to make the latest edition work.
        // It might not work properly.
        let most = match self.mode {
            GameMode::Retail => 4,
            GameMode::Shareware => 1,
            _ => 3,
        };
        let episode = episode.clamp(1, most);

        let mut map = map.max(1);
        if map > 9 && self.mode != GameMode::Commercial {
            map = 9;
        }

        self.reclaim();
        // M_ClearRandom
        self.carry.rng = Default::default();

        self.carry.speeds.new_game(self.skill, skill, self.fastparm);

        // force players to be initialized upon first level load
        for player in self.carry.players.iter_mut() {
            player.playerstate = PlayerState::Reborn;
        }

        // will be set false if a demo
        self.usergame = true;
        self.paused = false;
        self.demoplayback = false;
        self.automap.active = false;
        self.viewactive = true;
        self.episode = episode;
        self.map = map;
        self.skill = skill;

        // set the sky map for the episode
        if self.mode != GameMode::Commercial {
            let name = match episode {
                1 => "SKY1",
                2 => "SKY2",
                3 => "SKY3",
                // Special Edition sky
                _ => "SKY4",
            };
            self.skytexture = pictures.texture_num_for_name(&lump_name(name))?;
        }

        self.do_load_level(wad, pictures)
    }

    //
    // DEMO RECORDING
    //

    /// `G_ReadDemoTiccmd`
    fn read_demo_ticcmd(&mut self, cmd: &mut TicCmd) {
        let Some(bytes) = self.demobuffer.get(self.demo_p..self.demo_p + 4) else {
            // (The original reads on past a demo that lacks its end
            // mark.)
            self.check_demo_status();
            return;
        };

        if bytes[0] == DEMOMARKER {
            // end of demo data stream
            self.check_demo_status();
            return;
        }

        cmd.forwardmove = bytes[0] as i8;
        cmd.sidemove = bytes[1] as i8;
        cmd.angleturn = ((bytes[2] as u16) << 8) as i16;
        cmd.buttons = bytes[3];
        self.demo_p += 4;
    }

    /// `G_WriteDemoTiccmd`
    fn write_demo_ticcmd(&mut self, cmd: &mut TicCmd) {
        // press q to end demo recording
        if self.input.key(b'q' as usize) {
            self.check_demo_status();
            return;
        }

        self.demobuffer.truncate(self.demo_p);
        self.demobuffer.extend_from_slice(&[
            cmd.forwardmove as u8,
            cmd.sidemove as u8,
            (cmd.angleturn.wrapping_add(128) >> 8) as u8,
            cmd.buttons,
        ]);

        if self.demo_p + 16 > self.demoend {
            // no more space
            self.demobuffer.truncate(self.demo_p);
            self.check_demo_status();
            return;
        }

        // make SURE it is exactly the same
        self.read_demo_ticcmd(cmd);
    }

    /// `G_RecordDemo` and `G_BeginRecording`: starts a demo of the
    /// game as it is set now, with room for `maxsize` bytes (the
    /// original takes 128 KB unless told otherwise).
    pub fn record_demo(&mut self, maxsize: usize) {
        self.usergame = false;
        self.demoend = maxsize;
        self.demorecording = true;

        self.demobuffer = vec![
            VERSION,
            self.skill as u8,
            self.episode as u8,
            self.map as u8,
            self.deathmatch as u8,
            self.respawnparm as u8,
            self.fastparm as u8,
            self.nomonsters as u8,
            self.consoleplayer as u8,
        ];
        for ingame in self.playeringame {
            self.demobuffer.push(ingame as u8);
        }
        self.demo_p = self.demobuffer.len();
    }

    /// `G_DeferedPlayDemo`: plays a demo, given as the bytes of its
    /// lump, from the next tic on.
    pub fn defered_play_demo(&mut self, demo: Vec<u8>) {
        self.demobuffer = demo;
        self.demo_p = 0;
        self.action = GameAction::PlayDemo;
    }

    /// `G_DoPlayDemo`
    fn do_play_demo(&mut self, wad: &Wad, pictures: &impl PictureLookup) -> Result<(), WadError> {
        self.action = GameAction::Nothing;

        let header: [u8; 13] = match self.demobuffer.get(..13).map(TryInto::try_into) {
            Some(Ok(header)) => header,
            _ => return Ok(()),
        };

        let skill = Skill::from_number(header[1] as i32);
        let (Some(skill), true) = (skill, header[0] == VERSION || header[0] == 109) else {
            // Demo is from a different game version!
            return Ok(());
        };

        // The player who is looked through has to be in the game.
        // (The original follows a null pointer.)
        let consoleplayer = header[8] as usize;
        if consoleplayer >= MAXPLAYERS || header[9 + consoleplayer] == 0 {
            return Ok(());
        }

        let episode = header[2] as i32;
        let map = header[3] as i32;
        self.deathmatch = header[4] as i32;
        self.respawnparm = header[5] != 0;
        self.fastparm = header[6] != 0;
        self.nomonsters = header[7] != 0;
        self.consoleplayer = consoleplayer;

        for i in 0..MAXPLAYERS {
            self.playeringame[i] = header[9 + i] != 0;
        }
        self.demo_p = 13;

        if self.playeringame[1] {
            self.netgame = true;
            self.netdemo = true;
        }

        self.init_new(wad, pictures, skill, episode, map)?;

        self.usergame = false;
        self.demoplayback = true;
        Ok(())
    }

    /// A player has left the network game, as `GetPackets` is told: what
    /// was his body stays where it is. A recording ends with it.
    pub fn player_left(&mut self, player: usize) {
        self.playeringame[player] = false;
        if let Some(world) = self.world.as_mut() {
            world.settings.playeringame[player] = false;
            world.players[self.consoleplayer].message = Some(
                [
                    "Player 1 left the game",
                    "Player 2 left the game",
                    "Player 3 left the game",
                    "Player 4 left the game",
                ][player],
            );
        }
        if self.demorecording {
            self.check_demo_status();
        }
    }

    /// `G_CheckDemoStatus`: called after a death or level completion
    /// to allow demos to be cleaned up. Returns true if a new demo loop
    /// action will take place.
    pub fn check_demo_status(&mut self) -> bool {
        if self.demoplayback {
            if self.singledemo {
                self.quit = true;
            }

            self.demoplayback = false;
            self.netdemo = false;
            self.netgame = false;
            self.deathmatch = 0;
            self.playeringame[1] = false;
            self.playeringame[2] = false;
            self.playeringame[3] = false;
            self.respawnparm = false;
            self.fastparm = false;
            self.nomonsters = false;
            self.consoleplayer = 0;
            self.advancedemo = true;
            return true;
        }

        if self.demorecording {
            let mut demo = std::mem::take(&mut self.demobuffer);
            demo.truncate(self.demo_p);
            demo.push(DEMOMARKER);
            self.recorded = Some(demo);
            self.demorecording = false;
            // The original ends the program here: "Demo recorded".
            self.quit = true;
        }

        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_become_a_command() {
        let mut input = Input::default();
        input.event(Event::KeyDown(KEY_UPARROW));
        input.event(Event::KeyDown(KEY_RCTRL));
        let cmd = input.build(1);
        assert_eq!(cmd.forwardmove, 0x19);
        assert_eq!(cmd.buttons, BT_ATTACK);

        // Running, and walking backwards cancels walking forwards.
        input.event(Event::KeyDown(KEY_RSHIFT));
        assert_eq!(input.build(1).forwardmove, 0x32);
        input.event(Event::KeyDown(b's' as usize));
        assert_eq!(input.build(1).forwardmove, 0);

        input.event(Event::KeyUp(KEY_RCTRL));
        input.event(Event::KeyDown(b'3' as usize));
        assert_eq!(input.build(1).buttons, BT_CHANGE | (2 << BT_WEAPONSHIFT));
    }

    #[test]
    fn turning_starts_slowly() {
        let mut input = Input::default();
        input.event(Event::KeyDown(KEY_LEFTARROW));
        for _ in 0..5 {
            assert_eq!(input.build(1).angleturn, 320);
        }
        assert_eq!(input.build(1).angleturn, 640);

        // With the strafe key held the same key steps sideways.
        input.event(Event::KeyDown(KEY_RALT));
        let cmd = input.build(1);
        assert_eq!((cmd.angleturn, cmd.sidemove), (0, -0x18));
    }

    #[test]
    fn the_mouse_turns_once() {
        let mut input = Input::default();
        input.event(Event::Mouse {
            buttons: 1,
            x: 10,
            y: 0,
        });
        let cmd = input.build(1);
        assert_eq!(cmd.angleturn, -80);
        assert_eq!(cmd.buttons, BT_ATTACK);
        // The movement is used up; the button is still held.
        let cmd = input.build(1);
        assert_eq!(cmd.angleturn, 0);
        assert_eq!(cmd.buttons, BT_ATTACK);
    }

    #[test]
    fn pause_and_save_are_special_commands() {
        let mut game = Game::new(GameMode::Shareware);
        game.state = GameState::Level;
        game.usergame = true;
        assert!(game.responder(Event::KeyDown(KEY_PAUSE)));
        assert_eq!(game.build_ticcmd().buttons, BT_SPECIAL | BTS_PAUSE);
        assert_eq!(game.build_ticcmd().buttons, 0);

        game.save_game(3, "a game");
        assert_eq!(
            game.build_ticcmd().buttons,
            BT_SPECIAL | BTS_SAVEGAME | (3 << BTS_SAVESHIFT)
        );
    }

    #[test]
    fn nightmare_makes_demons_and_missiles_fast_until_an_easier_game() {
        use crate::info::{STATES, S_SARG_RUN1};
        use crate::play::Speeds;

        let normal = Speeds::default();
        let mut speeds = normal;
        speeds.new_game(Skill::Medium, Skill::Nightmare, false);
        assert_eq!(speeds.sarg_tics[0], STATES[S_SARG_RUN1].tics >> 1);
        assert_eq!(speeds.troopshot, 20 << 16);

        // A second game on nightmare changes nothing more.
        let fast = speeds;
        speeds.new_game(Skill::Nightmare, Skill::Nightmare, false);
        assert_eq!(speeds, fast);

        speeds.new_game(Skill::Nightmare, Skill::Hard, false);
        assert_eq!(speeds.troopshot, normal.troopshot);
        assert_eq!(speeds.headshot, normal.headshot);
        assert_eq!(speeds.bruisershot, normal.bruisershot);
    }
}
