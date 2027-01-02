//! DOOM selection menu, options, episode etc., after `m_menu.c`.
//! Sliders and icons. Kinda widget stuff.
//!
//! The menu and the game are two things here, as they are two files
//! in the original: the menu is handed the game to look at and to
//! give its orders to. What it wants of the rest of the program
//! (quitting, the title screen, the size of the view, the volumes,
//! the brightness) is put in `requests`, and its sounds in `sounds`.

use crate::game::{
    save_game_name, Event, Game, GameState, KEY_DOWNARROW, KEY_LEFTARROW, KEY_RIGHTARROW,
    KEY_UPARROW,
};
use crate::info::*;
use crate::misc::read_file;
use crate::play::{GameMode, Skill};
use crate::render::SCREENWIDTH;
use crate::video::{draw_patch, Patch};
use crate::wad::{Wad, WadError};
use std::path::PathBuf;

/// The words, which the build takes from the C game's `d_englsh.h`
/// and `dstrings.c`.
mod text {
    include!(concat!(env!("OUT_DIR"), "/menu_text.rs"));
}
use text::*;

/// Not one of the original's, which has nothing to say here.
const LOADFAILED: &str = "the game could not be loaded!\n\npress a key.";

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
/// The most that is read of a saved game: room for some 70,000 things.
const MAXSAVE: u64 = 1 << 24;

const SKULLXOFF: i32 = -32;
const LINEHEIGHT: i32 = 16;

/// `NUM_QUITMESSAGES`
const NUM_QUITMESSAGES: i32 = 22;

static GAMMAMSG: [&str; 5] = [GAMMALVL0, GAMMALVL1, GAMMALVL2, GAMMALVL3, GAMMALVL4];

static SKULLNAME: [&str; 2] = ["M_SKULL1", "M_SKULL2"];

static DETAILNAMES: [&str; 2] = ["M_GDHIGH", "M_GDLOW"];
static MSGNAMES: [&str; 2] = ["M_MSGOFF", "M_MSGON"];

static QUITSOUNDS: [usize; 8] = [
    SFX_PLDETH, SFX_DMPAIN, SFX_POPAIN, SFX_SLOP, SFX_TELEPT, SFX_POSIT1, SFX_POSIT3, SFX_SGTATK,
];

static QUITSOUNDS2: [usize; 8] = [
    SFX_VILACT, SFX_GETPOW, SFX_BOSCUB, SFX_SLOP, SFX_SKESWG, SFX_KNTDTH, SFX_BSPACT, SFX_SGTATK,
];

/// What choosing a menu item does (`menuitem_t.routine`).
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Routine {
    None,
    NewGame,
    Episode,
    ChooseSkill,
    LoadGame,
    SaveGame,
    Options,
    EndGame,
    ReadThis,
    ReadThis2,
    QuitDoom,
    ChangeMessages,
    ChangeSensitivity,
    SfxVol,
    MusicVol,
    ChangeDetail,
    SizeDisplay,
    Sound,
    FinishReadThis,
    LoadSelect,
    SaveSelect,
}

/// What the answer to a message is given to (`messageRoutine`).
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Answer {
    None,
    QuickSave,
    QuickLoad,
    VerifyNightmare,
    EndGame,
    Quit,
}

/// `menuitem_t`
#[derive(Copy, Clone, Debug)]
struct MenuItem {
    /// 0 = no cursor here, 1 = ok, 2 = arrows ok
    status: i16,
    name: &'static str,
    /// choice = menu item #. if status = 2, choice=0:leftarrow,
    /// 1:rightarrow
    routine: Routine,
    /// hotkey in menu
    alpha_key: u8,
}

const fn item(status: i16, name: &'static str, routine: Routine, alpha_key: u8) -> MenuItem {
    MenuItem {
        status,
        name,
        routine,
        alpha_key,
    }
}

const GAP: MenuItem = item(-1, "", Routine::None, 0);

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
}

/// `menu_t`
#[derive(Clone, Debug)]
struct MenuDef {
    /// previous menu
    prev: Option<MenuId>,
    /// menu items
    items: Vec<MenuItem>,
    /// x,y of menu
    x: i32,
    y: i32,
    /// last item user was on in menu
    last_on: usize,
}

// main_e
const READTHIS: usize = 4;
const QUITDOOM: usize = 5;
// newgame_e
const HURTME: usize = 2;
const NIGHTMARE_ITEM: usize = 4;
// options_e
const MESSAGES: i32 = 1;
const DETAIL: i32 = 2;
const SCRNSIZE: i32 = 3;
const MOUSESENS: i32 = 5;
// sound_e
const SFX_VOL: i32 = 0;
const MUSIC_VOL: i32 = 2;
// load_e
const LOAD_END: usize = 6;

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
    defs: [MenuDef; 9],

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

    /// Sounds that were started, by their numbers in the sound table.
    pub sounds: Vec<usize>,
    pub requests: Vec<Request>,
}

fn defs() -> [MenuDef; 9] {
    use Routine as R;
    let load = |routine| {
        (b'1'..=b'6')
            .map(|key| item(1, "", routine, key))
            .collect::<Vec<_>>()
    };
    [
        // DOOM MENU
        MenuDef {
            prev: None,
            items: vec![
                item(1, "M_NGAME", R::NewGame, b'n'),
                item(1, "M_OPTION", R::Options, b'o'),
                item(1, "M_LOADG", R::LoadGame, b'l'),
                item(1, "M_SAVEG", R::SaveGame, b's'),
                // Another hickup with Special edition.
                item(1, "M_RDTHIS", R::ReadThis, b'r'),
                item(1, "M_QUITG", R::QuitDoom, b'q'),
            ],
            x: 97,
            y: 64,
            last_on: 0,
        },
        // EPISODE SELECT
        MenuDef {
            prev: Some(MenuId::Main),
            items: vec![
                item(1, "M_EPI1", R::Episode, b'k'),
                item(1, "M_EPI2", R::Episode, b't'),
                item(1, "M_EPI3", R::Episode, b'i'),
                item(1, "M_EPI4", R::Episode, b't'),
            ],
            x: 48,
            y: 63,
            last_on: 0,
        },
        // NEW GAME
        MenuDef {
            prev: Some(MenuId::Episode),
            items: vec![
                item(1, "M_JKILL", R::ChooseSkill, b'i'),
                item(1, "M_ROUGH", R::ChooseSkill, b'h'),
                item(1, "M_HURT", R::ChooseSkill, b'h'),
                item(1, "M_ULTRA", R::ChooseSkill, b'u'),
                item(1, "M_NMARE", R::ChooseSkill, b'n'),
            ],
            x: 48,
            y: 63,
            last_on: HURTME,
        },
        // OPTIONS MENU
        MenuDef {
            prev: Some(MenuId::Main),
            items: vec![
                item(1, "M_ENDGAM", R::EndGame, b'e'),
                item(1, "M_MESSG", R::ChangeMessages, b'm'),
                item(1, "M_DETAIL", R::ChangeDetail, b'g'),
                item(2, "M_SCRNSZ", R::SizeDisplay, b's'),
                GAP,
                item(2, "M_MSENS", R::ChangeSensitivity, b'm'),
                GAP,
                item(1, "M_SVOL", R::Sound, b's'),
            ],
            x: 60,
            y: 37,
            last_on: 0,
        },
        // Read This! MENU 1 & 2
        MenuDef {
            prev: Some(MenuId::Main),
            items: vec![item(1, "", R::ReadThis2, 0)],
            x: 280,
            y: 185,
            last_on: 0,
        },
        MenuDef {
            prev: Some(MenuId::Read1),
            items: vec![item(1, "", R::FinishReadThis, 0)],
            x: 330,
            y: 175,
            last_on: 0,
        },
        // SOUND VOLUME MENU
        MenuDef {
            prev: Some(MenuId::Options),
            items: vec![
                item(2, "M_SFXVOL", R::SfxVol, b's'),
                GAP,
                item(2, "M_MUSVOL", R::MusicVol, b'm'),
                GAP,
            ],
            x: 80,
            y: 64,
            last_on: 0,
        },
        // LOAD GAME MENU
        MenuDef {
            prev: Some(MenuId::Main),
            items: load(R::LoadSelect),
            x: 80,
            y: 54,
            last_on: 0,
        },
        // SAVE GAME MENU
        MenuDef {
            prev: Some(MenuId::Main),
            items: load(R::SaveSelect),
            x: 80,
            y: 54,
            last_on: 0,
        },
    ]
}

/// The picture of a letter, or `None` for one that is drawn as a gap.
fn letter<'a>(wad: &'a Wad, c: u8) -> Result<Option<Patch<'a>>, WadError> {
    let c = c.to_ascii_uppercase() as i32 - HU_FONTSTART;
    if !(0..HU_FONTSIZE).contains(&c) {
        return Ok(None);
    }
    let name = format!("STCFN{:03}", c + HU_FONTSTART);
    Ok(Some(Patch(wad.lump_by_name(&name)?)))
}

/// `M_StringWidth`: find string width from hu_font chars
pub fn string_width(wad: &Wad, string: &str) -> Result<i32, WadError> {
    let mut w = 0;
    for &c in string.as_bytes() {
        w += match letter(wad, c)? {
            Some(patch) => patch.width(),
            None => 4,
        };
    }
    Ok(w)
}

/// The height of the font.
fn font_height(wad: &Wad) -> Result<i32, WadError> {
    Ok(Patch(wad.lump_by_name("STCFN033")?).height())
}

/// `M_StringHeight`: find string height from hu_font chars
pub fn string_height(wad: &Wad, string: &str) -> Result<i32, WadError> {
    let height = font_height(wad)?;
    Ok(height + height * string.bytes().filter(|&c| c == b'\n').count() as i32)
}

/// `M_WriteText`: write a string using the hu_font
pub fn write_text(
    wad: &Wad,
    screen: &mut [u8],
    x: i32,
    y: i32,
    string: &str,
) -> Result<(), WadError> {
    let mut cx = x;
    let mut cy = y;

    for &c in string.as_bytes() {
        if c == b'\n' {
            cx = x;
            cy += 12;
            continue;
        }

        let Some(patch) = letter(wad, c)? else {
            cx += 4;
            continue;
        };

        let w = patch.width();
        if cx + w > SCREENWIDTH as i32 {
            break;
        }
        draw_patch(screen, cx, cy, patch);
        cx += w;
    }
    Ok(())
}

fn draw_named(wad: &Wad, screen: &mut [u8], x: i32, y: i32, name: &str) -> Result<(), WadError> {
    draw_patch(screen, x, y, Patch(wad.lump_by_name(name)?));
    Ok(())
}

/// `M_DrawSaveLoadBorder`: draw border for the savegame description
fn draw_save_load_border(wad: &Wad, screen: &mut [u8], mut x: i32, y: i32) -> Result<(), WadError> {
    draw_named(wad, screen, x - 8, y + 7, "M_LSLEFT")?;

    for _ in 0..24 {
        draw_named(wad, screen, x, y + 7, "M_LSCNTR")?;
        x += 8;
    }

    draw_named(wad, screen, x, y + 7, "M_LSRGHT")
}

/// `M_DrawThermo`
fn draw_thermo(
    wad: &Wad,
    screen: &mut [u8],
    x: i32,
    y: i32,
    therm_width: i32,
    therm_dot: i32,
) -> Result<(), WadError> {
    let mut xx = x;
    draw_named(wad, screen, xx, y, "M_THERML")?;
    xx += 8;
    for _ in 0..therm_width {
        draw_named(wad, screen, xx, y, "M_THERMM")?;
        xx += 8;
    }
    draw_named(wad, screen, xx, y, "M_THERMR")?;

    draw_named(wad, screen, (x + 8) + therm_dot * 8, y, "M_THERMO")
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

    /// `M_ReadSaveStrings`: read the strings from the savegame files
    fn read_save_strings(&mut self) {
        for i in 0..LOAD_END {
            let name = self.save_dir.join(save_game_name(i as i32));
            match read_file(&name, SAVESTRINGSIZE as u64) {
                Err(_) => {
                    self.savegamestrings[i] = EMPTYSTRING.to_string();
                    self.defs[MenuId::Load as usize].items[i].status = 0;
                }
                Ok(text) => {
                    let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
                    self.savegamestrings[i] = String::from_utf8_lossy(&text[..end]).into_owned();
                    self.defs[MenuId::Load as usize].items[i].status = 1;
                }
            }
        }
    }

    /// `M_DrawLoad`
    fn draw_load(&self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        draw_named(wad, screen, 72, 28, "M_LOADG")?;
        self.draw_slots(wad, screen)
    }

    fn draw_slots(&self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        let load = &self.defs[MenuId::Load as usize];
        for i in 0..LOAD_END {
            let y = load.y + LINEHEIGHT * i as i32;
            draw_save_load_border(wad, screen, load.x, y)?;
            write_text(wad, screen, load.x, y, &self.savegamestrings[i])?;
        }
        Ok(())
    }

    /// `M_LoadSelect`: user wants to load this game
    fn load_select(&mut self, game: &mut Game, choice: usize) {
        let name = self.save_dir.join(save_game_name(choice as i32));
        let save = read_file(&name, MAXSAVE);
        self.clear_menus();
        // (The original stops with an error when the file cannot be
        // read; here the message of a failed load is shown.)
        match save {
            Ok(save) => game.load_game(save),
            Err(err) => {
                eprintln!("could not read {}: {err}", name.display());
                self.load_failed();
            }
        }
    }

    /// Says that the game that was selected is not loaded. Unlike a
    /// message to the player this is seen without a game too.
    pub fn load_failed(&mut self) {
        self.start_message(LOADFAILED.to_string(), Answer::None, false);
    }

    /// `M_LoadGame`: selected from DOOM menu
    fn load_game(&mut self, game: &Game) {
        if game.netgame {
            self.start_message(LOADNET.to_string(), Answer::None, false);
            return;
        }

        self.setup_next_menu(MenuId::Load);
        self.read_save_strings();
    }

    /// `M_DrawSave`
    fn draw_save(&self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        draw_named(wad, screen, 72, 28, "M_SAVEG")?;
        self.draw_slots(wad, screen)?;

        if self.save_string_enter {
            let load = &self.defs[MenuId::Load as usize];
            let i = string_width(wad, &self.savegamestrings[self.save_slot])?;
            let y = load.y + LINEHEIGHT * self.save_slot as i32;
            write_text(wad, screen, load.x + i, y, "_")?;
        }
        Ok(())
    }

    /// `M_DoSave`: M_Responder calls this when user is finished
    fn do_save(&mut self, game: &mut Game, slot: usize) {
        game.save_game(slot as i32, &self.savegamestrings[slot]);
        self.clear_menus();

        // PICK QUICKSAVE SLOT YET?
        if self.quick_save_slot == -2 {
            self.quick_save_slot = slot as i32;
        }
    }

    /// `M_SaveSelect`: user wants to save. Start string input for
    /// M_Responder
    fn save_select(&mut self, choice: usize) {
        // we are going to be intercepting all chars
        self.save_string_enter = true;

        self.save_slot = choice;
        self.save_old_string = self.savegamestrings[choice].clone();
        if self.savegamestrings[choice] == EMPTYSTRING {
            self.savegamestrings[choice].clear();
        }
    }

    /// `M_SaveGame`: selected from DOOM menu
    fn save_game(&mut self, game: &Game) {
        if !game.usergame {
            self.start_message(SAVEDEAD.to_string(), Answer::None, false);
            return;
        }

        if game.state != GameState::Level {
            return;
        }

        self.setup_next_menu(MenuId::Save);
        self.read_save_strings();
    }

    /// `M_QuickSave`
    fn quick_save(&mut self, game: &Game) {
        if !game.usergame {
            self.sound(SFX_OOF);
            return;
        }

        if game.state != GameState::Level {
            return;
        }

        if self.quick_save_slot < 0 {
            self.start_control_panel();
            self.read_save_strings();
            self.setup_next_menu(MenuId::Save);
            // means to pick a slot now
            self.quick_save_slot = -2;
            return;
        }
        let name = &self.savegamestrings[self.quick_save_slot as usize];
        let prompt = QSPROMPT.replacen("%s", name, 1);
        self.start_message(prompt, Answer::QuickSave, true);
    }

    /// `M_QuickLoad`
    fn quick_load(&mut self, game: &Game) {
        if game.netgame {
            self.start_message(QLOADNET.to_string(), Answer::None, false);
            return;
        }

        if self.quick_save_slot < 0 {
            self.start_message(QSAVESPOT.to_string(), Answer::None, false);
            return;
        }
        let name = &self.savegamestrings[self.quick_save_slot as usize];
        let prompt = QLPROMPT.replacen("%s", name, 1);
        self.start_message(prompt, Answer::QuickLoad, true);
    }

    /// `M_DrawReadThis1`: had a "quick hack to fix romero bug"
    fn draw_read_this1(&mut self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        self.inhelpscreens = true;
        let name = match self.mode {
            GameMode::Commercial => "HELP",
            _ => "HELP1",
        };
        draw_named(wad, screen, 0, 0, name)
    }

    /// `M_DrawReadThis2`: read This Menus - optional second page.
    fn draw_read_this2(&mut self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        self.inhelpscreens = true;
        let name = match self.mode {
            // This hack keeps us from having to change menus.
            GameMode::Retail | GameMode::Commercial => "CREDIT",
            GameMode::Shareware | GameMode::Registered => "HELP2",
        };
        draw_named(wad, screen, 0, 0, name)
    }

    /// `M_DrawSound`: change Sfx & Music volumes
    fn draw_sound(&self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        draw_named(wad, screen, 60, 38, "M_SVOL")?;

        let sound = &self.defs[MenuId::Sound as usize];
        let (x, y) = (sound.x, sound.y);
        draw_thermo(
            wad,
            screen,
            x,
            y + LINEHEIGHT * (SFX_VOL + 1),
            16,
            self.sfx_volume,
        )?;

        draw_thermo(
            wad,
            screen,
            x,
            y + LINEHEIGHT * (MUSIC_VOL + 1),
            16,
            self.music_volume,
        )
    }

    /// `M_SfxVol`
    fn sfx_vol(&mut self, choice: usize) {
        match choice {
            0 => {
                if self.sfx_volume != 0 {
                    self.sfx_volume -= 1;
                }
            }
            1 => {
                if self.sfx_volume < 15 {
                    self.sfx_volume += 1;
                }
            }
            _ => {}
        }

        self.requests.push(Request::SfxVolume);
    }

    /// `M_MusicVol`
    fn music_vol(&mut self, choice: usize) {
        match choice {
            0 => {
                if self.music_volume != 0 {
                    self.music_volume -= 1;
                }
            }
            1 => {
                if self.music_volume < 15 {
                    self.music_volume += 1;
                }
            }
            _ => {}
        }

        self.requests.push(Request::MusicVolume);
    }

    /// `M_NewGame`
    fn new_game(&mut self, game: &Game) {
        if game.netgame && !game.demoplayback {
            self.start_message(NEWGAME.to_string(), Answer::None, false);
            return;
        }

        if self.mode == GameMode::Commercial {
            self.setup_next_menu(MenuId::NewGame);
        } else {
            self.setup_next_menu(MenuId::Episode);
        }
    }

    /// `M_VerifyNightmare`
    fn verify_nightmare(&mut self, game: &mut Game, ch: usize) {
        if ch != b'y' as usize {
            return;
        }

        game.defered_init_new(Skill::Nightmare, self.epi + 1, 1);
        self.clear_menus();
    }

    /// `M_ChooseSkill`
    fn choose_skill(&mut self, game: &mut Game, choice: usize) {
        if choice == NIGHTMARE_ITEM {
            self.start_message(NIGHTMARE.to_string(), Answer::VerifyNightmare, true);
            return;
        }

        let skill = Skill::from_number(choice as i32).expect("the menu has five skills");
        game.defered_init_new(skill, self.epi + 1, 1);
        self.clear_menus();
    }

    /// `M_Episode`
    fn episode(&mut self, mut choice: usize) {
        if self.mode == GameMode::Shareware && choice != 0 {
            self.start_message(SWSTRING.to_string(), Answer::None, false);
            self.setup_next_menu(MenuId::Read1);
            return;
        }

        // Yet another hack...
        if self.mode == GameMode::Registered && choice > 2 {
            // M_Episode: 4th episode requires UltimateDOOM
            choice = 0;
        }

        self.epi = choice as i32;
        self.setup_next_menu(MenuId::NewGame);
    }

    /// `M_DrawOptions`
    fn draw_options(&self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        draw_named(wad, screen, 108, 15, "M_OPTTTL")?;

        let options = &self.defs[MenuId::Options as usize];
        let (x, y) = (options.x, options.y);
        let detail = DETAILNAMES[self.detail_level as usize];
        draw_named(wad, screen, x + 175, y + LINEHEIGHT * DETAIL, detail)?;

        let messages = MSGNAMES[self.show_messages as usize];
        draw_named(wad, screen, x + 120, y + LINEHEIGHT * MESSAGES, messages)?;

        let sensitivity = self.mouse_sensitivity;
        draw_thermo(
            wad,
            screen,
            x,
            y + LINEHEIGHT * (MOUSESENS + 1),
            10,
            sensitivity,
        )?;

        draw_thermo(
            wad,
            screen,
            x,
            y + LINEHEIGHT * (SCRNSIZE + 1),
            9,
            self.screen_size,
        )
    }

    /// `M_ChangeMessages`: toggle messages on/off
    fn change_messages(&mut self, game: &mut Game) {
        self.show_messages = 1 - self.show_messages;

        if self.show_messages == 0 {
            self.tell(game, MSGOFF);
        } else {
            self.tell(game, MSGON);
        }

        self.message_important = true;
    }

    /// `M_EndGameResponse`
    fn end_game_response(&mut self, ch: usize) {
        if ch != b'y' as usize {
            return;
        }

        self.defs[self.current as usize].last_on = self.item_on;
        self.clear_menus();
        self.requests.push(Request::StartTitle);
    }

    /// `M_EndGame`
    fn end_game(&mut self, game: &Game) {
        if !game.usergame {
            self.sound(SFX_OOF);
            return;
        }

        if game.netgame {
            self.start_message(NETEND.to_string(), Answer::None, false);
            return;
        }

        self.start_message(ENDGAME.to_string(), Answer::EndGame, true);
    }

    /// `M_QuitResponse`
    fn quit_response(&mut self, game: &mut Game, ch: usize) {
        if ch != b'y' as usize {
            return;
        }
        if !game.netgame {
            let which = ((game.gametic >> 2) & 7) as usize;
            if self.mode == GameMode::Commercial {
                self.sound(QUITSOUNDS2[which]);
            } else {
                self.sound(QUITSOUNDS[which]);
            }
            // (The sound is given three seconds.)
        }
        self.requests.push(Request::Quit);
        game.quit = true;
    }

    /// `M_QuitDOOM`
    fn quit_doom(&mut self, game: &Game) {
        // We pick index 0 which is language sensitive,
        //  or one at random, between 1 and maximum number.
        let which = (game.gametic % (NUM_QUITMESSAGES - 2)) + 1;
        let endstring = format!("{}\n\n{}", ENDMSG[which as usize], DOSY);

        self.start_message(endstring, Answer::Quit, true);
    }

    /// `M_ChangeSensitivity`
    fn change_sensitivity(&mut self, choice: usize) {
        match choice {
            0 => {
                if self.mouse_sensitivity != 0 {
                    self.mouse_sensitivity -= 1;
                }
            }
            1 => {
                if self.mouse_sensitivity < 9 {
                    self.mouse_sensitivity += 1;
                }
            }
            _ => {}
        }
    }

    /// `M_ChangeDetail`
    fn change_detail(&mut self, game: &mut Game) {
        self.detail_level = 1 - self.detail_level;
        self.requests.push(Request::SetViewSize);
        self.tell(
            game,
            if self.detail_level == 0 {
                DETAILHI
            } else {
                DETAILLO
            },
        );
    }

    /// `M_SizeDisplay`
    fn size_display(&mut self, choice: usize) {
        match choice {
            0 => {
                if self.screen_size > 0 {
                    self.screenblocks -= 1;
                    self.screen_size -= 1;
                }
            }
            1 => {
                if self.screen_size < 8 {
                    self.screenblocks += 1;
                    self.screen_size += 1;
                }
            }
            _ => {}
        }

        self.requests.push(Request::SetViewSize);
    }

    /// Runs what a menu item stands for.
    fn run(&mut self, game: &mut Game, routine: Routine, choice: usize) {
        match routine {
            Routine::None => {}
            Routine::NewGame => self.new_game(game),
            Routine::Episode => self.episode(choice),
            Routine::ChooseSkill => self.choose_skill(game, choice),
            Routine::LoadGame => self.load_game(game),
            Routine::SaveGame => self.save_game(game),
            Routine::Options => self.setup_next_menu(MenuId::Options),
            Routine::EndGame => self.end_game(game),
            Routine::ReadThis => self.setup_next_menu(MenuId::Read1),
            Routine::ReadThis2 => self.setup_next_menu(MenuId::Read2),
            Routine::QuitDoom => self.quit_doom(game),
            Routine::ChangeMessages => self.change_messages(game),
            Routine::ChangeSensitivity => self.change_sensitivity(choice),
            Routine::SfxVol => self.sfx_vol(choice),
            Routine::MusicVol => self.music_vol(choice),
            Routine::ChangeDetail => self.change_detail(game),
            Routine::SizeDisplay => self.size_display(choice),
            Routine::Sound => self.setup_next_menu(MenuId::Sound),
            Routine::FinishReadThis => self.setup_next_menu(MenuId::Main),
            Routine::LoadSelect => self.load_select(game, choice),
            Routine::SaveSelect => self.save_select(choice),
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
            match ch {
                KEY_BACKSPACE => {
                    self.savegamestrings[self.save_slot].pop();
                }
                KEY_ESCAPE => {
                    self.save_string_enter = false;
                    self.savegamestrings[self.save_slot] = self.save_old_string.clone();
                }
                KEY_ENTER => {
                    self.save_string_enter = false;
                    if !self.savegamestrings[self.save_slot].is_empty() {
                        self.do_save(game, self.save_slot);
                    }
                }
                _ => {
                    let ch = if ch < 128 {
                        (ch as u8).to_ascii_uppercase() as i32
                    } else {
                        ch as i32
                    };
                    let known = (0..HU_FONTSIZE).contains(&(ch - HU_FONTSTART));
                    if (ch == 32 || known) && (32..=127).contains(&ch) {
                        // The width is what the letters known so far
                        // take up. Without the pictures of the font
                        // there is no telling, and eight to a letter
                        // is taken, which is the most there is.
                        let string = &mut self.savegamestrings[self.save_slot];
                        let width = self
                            .font_widths
                            .as_ref()
                            .map_or(string.len() as i32 * 8, |widths| {
                                string.bytes().map(|c| widths.width(c)).sum()
                            });
                        if string.len() < SAVESTRINGSIZE - 1
                            && width < (SAVESTRINGSIZE as i32 - 2) * 8
                        {
                            string.push(ch as u8 as char);
                        }
                    }
                }
            }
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

    /// `M_Drawer`: called after the view has been rendered, but before
    /// it has been blitted.
    pub fn drawer(&mut self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        self.inhelpscreens = false;

        // The widths of the letters are kept for the typing of a
        // description.
        if self.font_widths.is_none() {
            self.font_widths = Some(FontWidths::new(wad)?);
        }

        // Horiz. & Vertically center string and print it.
        if self.message_to_print {
            let mut y = 100 - string_height(wad, &self.message_string)? / 2;
            let height = font_height(wad)?;
            for line in self.message_string.split('\n') {
                // A line is cut to what fits the original's 80 bytes.
                let line = &line[..line.len().min(79)];
                let x = 160 - string_width(wad, line)? / 2;
                write_text(wad, screen, x, y, line)?;
                y += height;
            }
            return Ok(());
        }

        if !self.active {
            return Ok(());
        }

        // call Draw routine
        match self.current {
            MenuId::Main => draw_named(wad, screen, 94, 2, "M_DOOM")?,
            MenuId::Episode => draw_named(wad, screen, 54, 38, "M_EPISOD")?,
            MenuId::NewGame => {
                draw_named(wad, screen, 96, 14, "M_NEWG")?;
                draw_named(wad, screen, 54, 38, "M_SKILL")?;
            }
            MenuId::Options => self.draw_options(wad, screen)?,
            MenuId::Read1 => self.draw_read_this1(wad, screen)?,
            MenuId::Read2 => self.draw_read_this2(wad, screen)?,
            MenuId::Sound => self.draw_sound(wad, screen)?,
            MenuId::Load => self.draw_load(wad, screen)?,
            MenuId::Save => self.draw_save(wad, screen)?,
        }

        // DRAW MENU
        let def = self.def();
        let x = def.x;
        let mut y = def.y;

        for item in &def.items {
            if !item.name.is_empty() {
                draw_named(wad, screen, x, y, item.name)?;
            }
            y += LINEHEIGHT;
        }

        // DRAW SKULL
        draw_named(
            wad,
            screen,
            x + SKULLXOFF,
            def.y - 5 + self.item_on as i32 * LINEHEIGHT,
            SKULLNAME[self.which_skull],
        )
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

/// The widths of the letters of the font.
#[derive(Clone, Debug)]
struct FontWidths([i32; HU_FONTSIZE as usize]);

impl FontWidths {
    fn new(wad: &Wad) -> Result<FontWidths, WadError> {
        let mut widths = [0; HU_FONTSIZE as usize];
        for (i, width) in widths.iter_mut().enumerate() {
            let name = format!("STCFN{:03}", i as i32 + HU_FONTSTART);
            *width = Patch(wad.lump_by_name(&name)?).width();
        }
        Ok(FontWidths(widths))
    }

    fn width(&self, c: u8) -> i32 {
        let c = c.to_ascii_uppercase() as i32 - HU_FONTSTART;
        if (0..HU_FONTSIZE).contains(&c) {
            self.0[c as usize]
        } else {
            4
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
