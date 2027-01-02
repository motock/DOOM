//! DOOM selection menu, options, episode etc., after `m_menu.c`.
//! Sliders and icons. Kinda widget stuff.
//!
//! The menu and the game are two things here, as they are two files
//! in the original: the menu is handed the game to look at and to
//! give its orders to. What it wants of the rest of the program
//! (quitting, the title screen, the size of the view, the volumes,
//! the brightness) is put in `requests`, and its sounds in `sounds`.
//!
//! - `defs`: the tables of the menus
//! - `draw`: the drawing
//! - `actions`: what the items do
//! - `field`: a line that is typed
//! - [`multiplayer`]: the menus the original does not have
//! - `smooth`: nor this line of the options

use crate::game::{Event, Game, KEY_DOWNARROW, KEY_LEFTARROW, KEY_RIGHTARROW, KEY_UPARROW};
use crate::info::*;
use crate::play::GameMode;
use std::path::PathBuf;

mod actions;
mod defs;
mod draw;
mod field;
pub mod multiplayer;
mod smooth;

use defs::{defs, MenuDef, MenuItem, Routine, LOAD_END, QUITDOOM, READTHIS, SFX_VOL};
use draw::FontWidths;
pub use draw::{string_height, string_width, write_text};
use field::{type_key, Typed};
use multiplayer::{Multiplayer, Order};

/// The words, which the build takes from the C game's `d_englsh.h`
/// and `dstrings.c`.
mod text {
    include!(concat!(env!("OUT_DIR"), "/menu_text.rs"));
}
use text::*;

pub const KEY_ESCAPE: usize = 27;
pub const KEY_ENTER: usize = 13;
pub const KEY_BACKSPACE: usize = 127;
pub const KEY_MINUS: usize = 0x2d;
pub const KEY_EQUALS: usize = 0x3d;
pub const KEY_F1: usize = 0x80 + 0x3b;
pub const KEY_F2: usize = 0x80 + 0x3c;
pub const KEY_F3: usize = 0x80 + 0x3d;
pub const KEY_F4: usize = 0x80 + 0x3e;
pub const KEY_F5: usize = 0x80 + 0x3f;
pub const KEY_F6: usize = 0x80 + 0x40;
pub const KEY_F7: usize = 0x80 + 0x41;
pub const KEY_F8: usize = 0x80 + 0x42;
pub const KEY_F9: usize = 0x80 + 0x43;
pub const KEY_F10: usize = 0x80 + 0x44;
pub const KEY_F11: usize = 0x80 + 0x57;

const HU_FONTSTART: i32 = b'!' as i32;
const HU_FONTSIZE: i32 = (b'_' - b'!') as i32 + 1;

const SAVESTRINGSIZE: usize = 24;
const LINEHEIGHT: i32 = 16;

static GAMMAMSG: [&str; 5] = [GAMMALVL0, GAMMALVL1, GAMMALVL2, GAMMALVL3, GAMMALVL4];

/// What the answer to a message is given to (`messageRoutine`).
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Answer {
    None,
    QuickSave,
    QuickLoad,
    VerifyNightmare,
    EndGame,
    Quit,
    LeaveNet,
    /// The menus of `multiplayer` come back after it.
    Multiplayer,
}

/// The menus there are.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum MenuId {
    Main,
    Episode,
    NewGame,
    Options,
    Read1,
    Read2,
    Sound,
    Load,
    Save,
    Multiplayer,
    Host,
    Join,
    Waiting,
}

/// What the menu asks of the rest of the program.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Request {
    /// `I_Quit`, after the sound has had three seconds to play.
    Quit,
    /// `D_StartTitle`
    StartTitle,
    /// `R_SetViewSize` with `screenblocks` and `detail_level`.
    SetViewSize,
    /// `S_SetSfxVolume` with `sfx_volume`.
    SfxVolume,
    /// `S_SetMusicVolume` with `music_volume`.
    MusicVolume,
    /// `I_SetPalette`, for the new `usegamma`.
    Palette,
}

/// The menu and the messages in the middle of the screen.
#[derive(Clone, Debug)]
pub struct Menu {
    mode: GameMode,

    // defaulted values
    /// has default 0-9
    pub mouse_sensitivity: i32,
    /// Show messages has default, 0 = off, 1 = on
    pub show_messages: i32,
    /// Blocky mode, has default, 0 = high, 1 = normal
    pub detail_level: i32,
    /// has default
    pub screenblocks: i32,
    /// temp for screenblocks (0-9)
    screen_size: i32,
    /// Maximum volume of a sound effect: 0-15.
    pub sfx_volume: i32,
    /// Maximum volume of music: 0-15.
    pub music_volume: i32,
    /// Brightness of the palette: 0-4.
    pub usegamma: usize,

    /// -1 = no quicksave slot picked!
    quick_save_slot: i32,

    /// 1 = message to be printed
    message_to_print: bool,
    /// ...and here is the message string!
    message_string: String,
    message_last_menu_active: bool,
    /// timed message = no input from user
    message_needs_input: bool,
    message_routine: Answer,

    /// we are going to be entering a savegame string
    save_string_enter: bool,
    /// which slot to save in
    save_slot: usize,
    /// old save description before edit
    save_old_string: String,

    /// True while one of the help screens is up.
    pub inhelpscreens: bool,
    /// menus are up
    pub active: bool,

    savegamestrings: [String; LOAD_END],
    /// Where the saved games are kept.
    pub save_dir: PathBuf,

    /// menu item skull is on
    item_on: usize,
    /// skull animation counter
    skull_anim_counter: i32,
    /// which skull to draw
    which_skull: usize,

    /// current menudef
    current: MenuId,
    defs: [MenuDef; 13],

    /// The widths of the letters, once the font has been seen.
    font_widths: Option<FontWidths>,

    /// `epi`: the episode that was picked.
    epi: i32,

    joywait: i32,
    mousewait: i32,
    mousey: i32,
    lasty: i32,
    mousex: i32,
    lastx: i32,

    /// Set for the heads-up display when a message must not be held
    /// back (`message_dontfuckwithme`).
    pub message_important: bool,
    /// The heads-up display's: a line of chat is being typed.
    pub chat_on: bool,
    /// The map's: it is up.
    pub automapactive: bool,
    /// `-devparm` was given.
    pub devparm: bool,

    /// Whether frames are wanted between the tics.
    pub smooth: bool,
    /// What is chosen in the menus for playing with others.
    pub multiplayer: Multiplayer,

    /// Sounds that were started, by their numbers in the sound table.
    pub sounds: Vec<usize>,
    pub requests: Vec<Request>,
}

impl Menu {
    /// `M_Init`
    pub fn new(mode: GameMode) -> Menu {
        let mut defs = defs();

        // Here we could catch other version dependencies,
        //  like HELP1/2, and four episodes.
        match mode {
            GameMode::Commercial => {
                // This is used because DOOM 2 had only one HELP
                //  page. I use CREDIT as second page now, but
                //  kept this hack for educational purposes.
                let main = &mut defs[MenuId::Main as usize];
                main.items[READTHIS] = main.items[QUITDOOM];
                main.items.pop();
                main.y += 8;
                defs[MenuId::NewGame as usize].prev = Some(MenuId::Main);
                let read1 = &mut defs[MenuId::Read1 as usize];
                read1.x = 330;
                read1.y = 165;
                read1.items[0].routine = Routine::FinishReadThis;
            }
            GameMode::Shareware | GameMode::Registered => {
                // We need to remove the fourth episode.
                // Episode 2 and 3 are handled,
                //  branching to an ad screen.
                defs[MenuId::Episode as usize].items.pop();
            }
            GameMode::Retail => {
                // We are fine.
            }
        }

        let screenblocks = 9;
        Menu {
            mode,
            mouse_sensitivity: 5,
            show_messages: 1,
            detail_level: 0,
            screenblocks,
            screen_size: screenblocks - 3,
            sfx_volume: 8,
            music_volume: 8,
            usegamma: 0,
            quick_save_slot: -1,
            message_to_print: false,
            message_string: String::new(),
            message_last_menu_active: false,
            message_needs_input: false,
            message_routine: Answer::None,
            save_string_enter: false,
            save_slot: 0,
            save_old_string: String::new(),
            inhelpscreens: false,
            active: false,
            savegamestrings: Default::default(),
            save_dir: PathBuf::from("."),
            item_on: defs[MenuId::Main as usize].last_on,
            skull_anim_counter: 10,
            which_skull: 0,
            current: MenuId::Main,
            defs,
            font_widths: None,
            epi: 0,
            joywait: 0,
            mousewait: 0,
            mousey: 0,
            lasty: 0,
            mousex: 0,
            lastx: 0,
            message_important: false,
            chat_on: false,
            automapactive: false,
            devparm: false,
            smooth: true,
            multiplayer: Multiplayer::new(),
            sounds: Vec::new(),
            requests: Vec::new(),
        }
    }

    /// Sets the size of the view as it was kept from the last run.
    pub fn set_screenblocks(&mut self, screenblocks: i32) {
        self.screenblocks = screenblocks;
        self.screen_size = screenblocks - 3;
    }

    /// The menu that is up, and the item the skull is on.
    pub fn position(&self) -> (MenuId, usize) {
        (self.current, self.item_on)
    }

    /// True while a message is in the middle of the screen.
    pub fn message_shown(&self) -> bool {
        self.message_to_print
    }

    fn def(&self) -> &MenuDef {
        &self.defs[self.current as usize]
    }

    fn sound(&mut self, sfx: usize) {
        self.sounds.push(sfx);
    }

    fn tell(&mut self, game: &mut Game, message: &'static str) {
        if let Some(world) = game.world.as_mut() {
            world.players[game.consoleplayer].message = Some(message);
        }
    }

    /// `M_StartMessage`
    fn start_message(&mut self, string: String, routine: Answer, input: bool) {
        self.message_last_menu_active = self.active;
        self.message_to_print = true;
        self.message_string = string;
        self.message_routine = routine;
        self.message_needs_input = input;
        self.active = true;
    }

    //
    // CONTROL PANEL
    //

    /// `M_Responder`. `time` is the time in tics (`I_GetTime`), which
    /// spaces out what the mouse and the joystick do.
    pub fn responder(&mut self, game: &mut Game, ev: Event, time: i32) -> bool {
        let eaten = self.respond(game, ev, time);
        game.menuactive = self.active;
        eaten
    }

    fn respond(&mut self, game: &mut Game, ev: Event, time: i32) -> bool {
        let mut ch = None;

        match ev {
            Event::Joystick { buttons, x, y } if self.joywait < time => {
                if y == -1 {
                    ch = Some(KEY_UPARROW);
                    self.joywait = time + 5;
                } else if y == 1 {
                    ch = Some(KEY_DOWNARROW);
                    self.joywait = time + 5;
                }

                if x == -1 {
                    ch = Some(KEY_LEFTARROW);
                    self.joywait = time + 2;
                } else if x == 1 {
                    ch = Some(KEY_RIGHTARROW);
                    self.joywait = time + 2;
                }

                if buttons & 1 != 0 {
                    ch = Some(KEY_ENTER);
                    self.joywait = time + 5;
                }
                if buttons & 2 != 0 {
                    ch = Some(KEY_BACKSPACE);
                    self.joywait = time + 5;
                }
            }
            Event::Mouse { buttons, x, y } if self.mousewait < time => {
                self.mousey += y;
                if self.mousey < self.lasty - 30 {
                    ch = Some(KEY_DOWNARROW);
                    self.mousewait = time + 5;
                    self.lasty -= 30;
                    self.mousey = self.lasty;
                } else if self.mousey > self.lasty + 30 {
                    ch = Some(KEY_UPARROW);
                    self.mousewait = time + 5;
                    self.lasty += 30;
                    self.mousey = self.lasty;
                }

                self.mousex += x;
                if self.mousex < self.lastx - 30 {
                    ch = Some(KEY_LEFTARROW);
                    self.mousewait = time + 5;
                    self.lastx -= 30;
                    self.mousex = self.lastx;
                } else if self.mousex > self.lastx + 30 {
                    ch = Some(KEY_RIGHTARROW);
                    self.mousewait = time + 5;
                    self.lastx += 30;
                    self.mousex = self.lastx;
                }

                if buttons & 1 != 0 {
                    ch = Some(KEY_ENTER);
                    self.mousewait = time + 15;
                }

                if buttons & 2 != 0 {
                    ch = Some(KEY_BACKSPACE);
                    self.mousewait = time + 15;
                }
            }
            Event::KeyDown(key) => ch = Some(key),
            _ => {}
        }

        let Some(ch) = ch else {
            return false;
        };

        // Save Game string input
        if self.save_string_enter {
            let string = &mut self.savegamestrings[self.save_slot];
            let pixels = (SAVESTRINGSIZE as i32 - 2) * 8;
            let widths = self.font_widths.as_ref();
            match type_key(string, ch, SAVESTRINGSIZE - 1, pixels, widths) {
                Typed::On => {}
                Typed::Dropped => {
                    self.save_string_enter = false;
                    self.savegamestrings[self.save_slot] = self.save_old_string.clone();
                }
                Typed::Done => {
                    self.save_string_enter = false;
                    if !self.savegamestrings[self.save_slot].is_empty() {
                        self.do_save(game, self.save_slot);
                    }
                }
            }
            return true;
        }

        if self.type_field(ch) {
            return true;
        }

        // Take care of any messages that need input
        if self.message_to_print {
            if self.message_needs_input
                && !(ch == b' ' as usize
                    || ch == b'n' as usize
                    || ch == b'y' as usize
                    || ch == KEY_ESCAPE)
            {
                return false;
            }

            self.active = self.message_last_menu_active;
            self.message_to_print = false;
            match self.message_routine {
                Answer::None => {}
                Answer::QuickSave => {
                    if ch == b'y' as usize {
                        self.do_save(game, self.quick_save_slot as usize);
                        self.sound(SFX_SWTCHX);
                    }
                }
                Answer::QuickLoad => {
                    if ch == b'y' as usize {
                        self.load_select(game, self.quick_save_slot as usize);
                        self.sound(SFX_SWTCHX);
                    }
                }
                Answer::VerifyNightmare => self.verify_nightmare(game, ch),
                Answer::EndGame => self.end_game_response(ch),
                Answer::Quit => self.quit_response(game, ch),
                Answer::LeaveNet => {
                    if ch == b'y' as usize {
                        self.multiplayer.order = Some(Order::Leave);
                    }
                }
                Answer::Multiplayer => {
                    self.active = true;
                    self.sound(SFX_SWTCHX);
                    return true;
                }
            }

            self.active = false;
            self.sound(SFX_SWTCHX);
            return true;
        }

        if self.devparm && ch == KEY_F1 {
            game.screen_shot();
            return true;
        }

        // F-Keys
        if !self.active {
            match ch {
                // Screen size down
                KEY_MINUS => {
                    if self.automapactive || self.chat_on {
                        return false;
                    }
                    self.size_display(0);
                    self.sound(SFX_STNMOV);
                    return true;
                }

                // Screen size up
                KEY_EQUALS => {
                    if self.automapactive || self.chat_on {
                        return false;
                    }
                    self.size_display(1);
                    self.sound(SFX_STNMOV);
                    return true;
                }

                // Help key
                KEY_F1 => {
                    self.start_control_panel();

                    self.current = if self.mode == GameMode::Retail {
                        MenuId::Read2
                    } else {
                        MenuId::Read1
                    };

                    self.item_on = 0;
                    self.sound(SFX_SWTCHN);
                    return true;
                }

                // Save
                KEY_F2 => {
                    self.start_control_panel();
                    self.sound(SFX_SWTCHN);
                    self.save_game(game);
                    return true;
                }

                // Load
                KEY_F3 => {
                    self.start_control_panel();
                    self.sound(SFX_SWTCHN);
                    self.load_game(game);
                    return true;
                }

                // Sound Volume
                KEY_F4 => {
                    self.start_control_panel();
                    self.current = MenuId::Sound;
                    self.item_on = SFX_VOL as usize;
                    self.sound(SFX_SWTCHN);
                    return true;
                }

                // Detail toggle
                KEY_F5 => {
                    self.change_detail(game);
                    self.sound(SFX_SWTCHN);
                    return true;
                }

                // Quicksave
                KEY_F6 => {
                    self.sound(SFX_SWTCHN);
                    self.quick_save(game);
                    return true;
                }

                // End game
                KEY_F7 => {
                    self.sound(SFX_SWTCHN);
                    self.end_game(game);
                    return true;
                }

                // Toggle messages
                KEY_F8 => {
                    self.change_messages(game);
                    self.sound(SFX_SWTCHN);
                    return true;
                }

                // Quickload
                KEY_F9 => {
                    self.sound(SFX_SWTCHN);
                    self.quick_load(game);
                    return true;
                }

                // Quit DOOM
                KEY_F10 => {
                    self.sound(SFX_SWTCHN);
                    self.quit_doom(game);
                    return true;
                }

                // gamma toggle
                KEY_F11 => {
                    self.usegamma += 1;
                    if self.usegamma > 4 {
                        self.usegamma = 0;
                    }
                    self.tell(game, GAMMAMSG[self.usegamma]);
                    self.requests.push(Request::Palette);
                    return true;
                }

                _ => {}
            }
        }

        // Pop-up menu?
        if !self.active {
            if ch == KEY_ESCAPE {
                self.start_control_panel();
                self.sound(SFX_SWTCHN);
                return true;
            }
            return false;
        }

        if self.current == MenuId::Waiting && (ch == KEY_ESCAPE || ch == KEY_BACKSPACE) {
            self.cancel();
            self.sound(SFX_SWTCHX);
            return true;
        }

        // Keys usable within menu
        let numitems = self.def().items.len();
        match ch {
            KEY_DOWNARROW => {
                loop {
                    if self.item_on + 1 > numitems - 1 {
                        self.item_on = 0;
                    } else {
                        self.item_on += 1;
                    }
                    self.sound(SFX_PSTOP);
                    if self.def().items[self.item_on].status != -1 {
                        break;
                    }
                }
                true
            }

            KEY_UPARROW => {
                loop {
                    if self.item_on == 0 {
                        self.item_on = numitems - 1;
                    } else {
                        self.item_on -= 1;
                    }
                    self.sound(SFX_PSTOP);
                    if self.def().items[self.item_on].status != -1 {
                        break;
                    }
                }
                true
            }

            KEY_LEFTARROW | KEY_RIGHTARROW => {
                let item = self.def().items[self.item_on];
                if item.routine != Routine::None && item.status == 2 {
                    self.sound(SFX_STNMOV);
                    self.run(game, item.routine, (ch == KEY_RIGHTARROW) as usize);
                }
                true
            }

            KEY_ENTER => {
                let item = self.def().items[self.item_on];
                if item.routine != Routine::None && item.status != 0 {
                    self.defs[self.current as usize].last_on = self.item_on;
                    if item.status == 2 {
                        // right arrow
                        self.run(game, item.routine, 1);
                        self.sound(SFX_STNMOV);
                    } else {
                        self.run(game, item.routine, self.item_on);
                        self.sound(SFX_PISTOL);
                    }
                }
                true
            }

            KEY_ESCAPE => {
                self.defs[self.current as usize].last_on = self.item_on;
                self.clear_menus();
                self.sound(SFX_SWTCHX);
                true
            }

            KEY_BACKSPACE => {
                self.defs[self.current as usize].last_on = self.item_on;
                if let Some(prev) = self.def().prev {
                    self.current = prev;
                    self.item_on = self.def().last_on;
                    self.sound(SFX_SWTCHN);
                }
                true
            }

            _ => {
                let key = |item: &MenuItem| item.alpha_key as usize == ch;
                let items = &self.def().items;
                let found = (self.item_on + 1..numitems)
                    .find(|&i| key(&items[i]))
                    .or_else(|| (0..=self.item_on).find(|&i| key(&items[i])));
                match found {
                    Some(i) => {
                        self.item_on = i;
                        self.sound(SFX_PSTOP);
                        true
                    }
                    None => false,
                }
            }
        }
    }

    /// `M_StartControlPanel`
    pub fn start_control_panel(&mut self) {
        // intro might call this repeatedly
        if self.active {
            return;
        }

        self.active = true;
        // JDC
        self.current = MenuId::Main;
        // JDC
        self.item_on = self.def().last_on;
    }

    /// `M_ClearMenus`
    pub fn clear_menus(&mut self) {
        self.active = false;
        // if (!netgame && usergame && paused)
        //       sendpause = true;
    }

    /// `M_SetupNextMenu`
    fn setup_next_menu(&mut self, menu: MenuId) {
        self.current = menu;
        self.item_on = self.def().last_on;
    }

    /// `M_Ticker`
    pub fn ticker(&mut self) {
        self.skull_anim_counter -= 1;
        if self.skull_anim_counter <= 0 {
            self.which_skull ^= 1;
            self.skull_anim_counter = 8;
        }
    }
}

/// What `D_ProcessEvents` does with an event: the menu has the first
/// go at it, and the game gets what the menu leaves. Returns whether
/// anyone took it.
pub fn process_event(menu: &mut Menu, game: &mut Game, ev: Event, time: i32) -> bool {
    menu.automapactive = game.automap.active;
    menu.chat_on = game.hud.chat_on;
    let eaten = menu.responder(game, ev, time);
    game.hud.show_messages = menu.show_messages != 0;
    game.input.controls.mouse_sensitivity = menu.mouse_sensitivity;
    if std::mem::take(&mut menu.message_important) {
        game.hud.message_important = true;
    }
    if eaten {
        // menu ate the event
        return true;
    }

    let eaten = game.responder(ev);
    if std::mem::take(&mut game.startmenu) {
        menu.start_control_panel();
        game.menuactive = menu.active;
    }
    eaten
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doom_ii_has_a_shorter_main_menu() {
        let menu = Menu::new(GameMode::Commercial);
        let main = &menu.defs[MenuId::Main as usize];
        assert_eq!(main.items.len(), 5);
        assert_eq!(main.items[READTHIS].routine, Routine::QuitDoom);
        assert_eq!(main.y, 72);
        assert_eq!(
            Menu::new(GameMode::Retail).defs[MenuId::Episode as usize]
                .items
                .len(),
            4
        );
        assert_eq!(
            Menu::new(GameMode::Registered).defs[MenuId::Episode as usize]
                .items
                .len(),
            3
        );
    }

    #[test]
    fn a_key_during_a_demo_brings_up_the_menu() {
        let mut game = Game::new(GameMode::Shareware);
        let mut menu = Menu::new(GameMode::Shareware);
        game.demoplayback = true;

        assert!(process_event(
            &mut menu,
            &mut game,
            Event::KeyDown(b'a' as usize),
            0
        ));
        assert!(menu.active);
        assert!(game.menuactive);
        assert_eq!(menu.position(), (MenuId::Main, 0));

        // Now the menu has the keys.
        assert!(process_event(
            &mut menu,
            &mut game,
            Event::KeyDown(KEY_DOWNARROW),
            0
        ));
        assert_eq!(menu.position(), (MenuId::Main, 1));
        assert!(process_event(
            &mut menu,
            &mut game,
            Event::KeyDown(KEY_ESCAPE),
            0
        ));
        assert!(!game.menuactive);
    }

    #[test]
    fn the_mouse_moves_the_skull_with_pauses() {
        let mut game = Game::new(GameMode::Shareware);
        let mut menu = Menu::new(GameMode::Shareware);
        menu.start_control_panel();
        let mouse = |buttons, y| Event::Mouse { buttons, x: 0, y };

        // Not far enough.
        assert!(!menu.responder(&mut game, mouse(0, -30), 10));
        // Now it is: one item down, and then the mouse is not heard
        // for five tics.
        assert!(menu.responder(&mut game, mouse(0, -1), 10));
        assert_eq!(menu.position(), (MenuId::Main, 1));
        assert!(!menu.responder(&mut game, mouse(0, -40), 15));
        assert_eq!(menu.position(), (MenuId::Main, 1));
        assert!(menu.responder(&mut game, mouse(0, -40), 16));
        assert_eq!(menu.position(), (MenuId::Main, 2));

        // The button chooses: the menu to load a game from.
        assert!(menu.responder(&mut game, mouse(1, 0), 30));
        assert_eq!(menu.position().0, MenuId::Load);
        // The other button goes back.
        assert!(menu.responder(&mut game, mouse(2, 0), 50));
        assert_eq!(menu.position(), (MenuId::Main, 2));
    }

    #[test]
    fn quitting_needs_a_yes() {
        let mut game = Game::new(GameMode::Shareware);
        let mut menu = Menu::new(GameMode::Shareware);
        let key = |c: u8| Event::KeyDown(c as usize);

        assert!(menu.responder(&mut game, Event::KeyDown(KEY_F10), 0));
        assert!(menu.message_shown());
        // Any other key is not for the message.
        assert!(!menu.responder(&mut game, key(b'q'), 0));
        assert!(menu.responder(&mut game, key(b'n'), 0));
        assert!(!menu.message_shown());
        assert!(!game.quit);

        assert!(menu.responder(&mut game, Event::KeyDown(KEY_F10), 0));
        assert!(menu.responder(&mut game, key(b'y'), 0));
        assert!(game.quit);
        assert_eq!(menu.requests, [Request::Quit]);
        assert_eq!(
            menu.sounds,
            [SFX_SWTCHN, SFX_SWTCHX, SFX_SWTCHN, SFX_PLDETH, SFX_SWTCHX]
        );
    }
}
