//! What the items of the menus do.

use super::defs::{Routine, LOAD_END, NIGHTMARE_ITEM};
use super::multiplayer::Field;
use super::text::*;
use super::{Answer, Menu, MenuId, Request, SAVESTRINGSIZE};
use crate::game::{save_game_name, Game, GameState};
use crate::info::*;
use crate::misc::read_file;
use crate::play::{GameMode, Skill};

/// Not one of the original's, which has nothing to say here.
const LOADFAILED: &str = "the game could not be loaded!\n\npress a key.";

/// Nor this one: there a network game ends with the program.
const LEAVENET: &str = "do you want to leave the others?\n\npress y or n.";

/// The most that is read of a saved game: room for some 70,000 things.
const MAXSAVE: u64 = 1 << 24;

/// `NUM_QUITMESSAGES`
const NUM_QUITMESSAGES: i32 = 22;

static QUITSOUNDS: [usize; 8] = [
    SFX_PLDETH, SFX_DMPAIN, SFX_POPAIN, SFX_SLOP, SFX_TELEPT, SFX_POSIT1, SFX_POSIT3, SFX_SGTATK,
];

static QUITSOUNDS2: [usize; 8] = [
    SFX_VILACT, SFX_GETPOW, SFX_BOSCUB, SFX_SLOP, SFX_SKESWG, SFX_KNTDTH, SFX_BSPACT, SFX_SGTATK,
];

impl Menu {
    /// `M_ReadSaveStrings`: read the strings from the savegame files
    pub(super) fn read_save_strings(&mut self) {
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

    /// `M_LoadSelect`: user wants to load this game
    pub(super) fn load_select(&mut self, game: &mut Game, choice: usize) {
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
    pub(super) fn load_game(&mut self, game: &Game) {
        if game.netgame {
            self.start_message(LOADNET.to_string(), Answer::None, false);
            return;
        }

        self.setup_next_menu(MenuId::Load);
        self.read_save_strings();
    }

    /// `M_DoSave`: M_Responder calls this when user is finished
    pub(super) fn do_save(&mut self, game: &mut Game, slot: usize) {
        game.save_game(slot as i32, &self.savegamestrings[slot]);
        self.clear_menus();

        // PICK QUICKSAVE SLOT YET?
        if self.quick_save_slot == -2 {
            self.quick_save_slot = slot as i32;
        }
    }

    /// `M_SaveSelect`: user wants to save. Start string input for
    /// M_Responder
    pub(super) fn save_select(&mut self, choice: usize) {
        // we are going to be intercepting all chars
        self.save_string_enter = true;

        self.save_slot = choice;
        self.save_old_string = self.savegamestrings[choice].clone();
        if self.savegamestrings[choice] == EMPTYSTRING {
            self.savegamestrings[choice].clear();
        }
    }

    /// `M_SaveGame`: selected from DOOM menu
    pub(super) fn save_game(&mut self, game: &Game) {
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
    pub(super) fn quick_save(&mut self, game: &Game) {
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
    pub(super) fn quick_load(&mut self, game: &Game) {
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

    /// `M_SfxVol`
    pub(super) fn sfx_vol(&mut self, choice: usize) {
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
    pub(super) fn music_vol(&mut self, choice: usize) {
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
    pub(super) fn new_game(&mut self, game: &Game) {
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

    /// The way to a game with others. There can be only one at a time.
    pub(super) fn multiplayer(&mut self, game: &Game) {
        if game.netgame && !game.demoplayback {
            self.start_message(NEWGAME.to_string(), Answer::None, false);
            return;
        }
        self.setup_next_menu(MenuId::Multiplayer);
    }

    /// `M_VerifyNightmare`
    pub(super) fn verify_nightmare(&mut self, game: &mut Game, ch: usize) {
        if ch != b'y' as usize {
            return;
        }

        game.defered_init_new(Skill::Nightmare, self.epi + 1, 1);
        self.clear_menus();
    }

    /// `M_ChooseSkill`
    pub(super) fn choose_skill(&mut self, game: &mut Game, choice: usize) {
        if choice == NIGHTMARE_ITEM {
            self.start_message(NIGHTMARE.to_string(), Answer::VerifyNightmare, true);
            return;
        }

        let skill = Skill::from_number(choice as i32).expect("the menu has five skills");
        game.defered_init_new(skill, self.epi + 1, 1);
        self.clear_menus();
    }

    /// `M_Episode`
    pub(super) fn episode(&mut self, mut choice: usize) {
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

    /// `M_ChangeMessages`: toggle messages on/off
    pub(super) fn change_messages(&mut self, game: &mut Game) {
        self.show_messages = 1 - self.show_messages;

        if self.show_messages == 0 {
            self.tell(game, MSGOFF);
        } else {
            self.tell(game, MSGON);
        }

        self.message_important = true;
    }

    /// `M_EndGameResponse`
    pub(super) fn end_game_response(&mut self, ch: usize) {
        if ch != b'y' as usize {
            return;
        }

        self.defs[self.current as usize].last_on = self.item_on;
        self.clear_menus();
        self.requests.push(Request::StartTitle);
    }

    /// `M_EndGame`
    pub(super) fn end_game(&mut self, game: &Game) {
        if !game.usergame {
            self.sound(SFX_OOF);
            return;
        }

        if game.netgame && self.multiplayer.playing {
            self.start_message(LEAVENET.to_string(), Answer::LeaveNet, true);
            return;
        }

        if game.netgame {
            self.start_message(NETEND.to_string(), Answer::None, false);
            return;
        }

        self.start_message(ENDGAME.to_string(), Answer::EndGame, true);
    }

    /// `M_QuitResponse`
    pub(super) fn quit_response(&mut self, game: &mut Game, ch: usize) {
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
    pub(super) fn quit_doom(&mut self, game: &Game) {
        // We pick index 0 which is language sensitive,
        //  or one at random, between 1 and maximum number.
        let which = (game.gametic % (NUM_QUITMESSAGES - 2)) + 1;
        let endstring = format!("{}\n\n{}", ENDMSG[which as usize], DOSY);

        self.start_message(endstring, Answer::Quit, true);
    }

    /// `M_ChangeSensitivity`
    pub(super) fn change_sensitivity(&mut self, choice: usize) {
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
    pub(super) fn change_detail(&mut self, game: &mut Game) {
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
    pub(super) fn size_display(&mut self, choice: usize) {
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
    pub(super) fn run(&mut self, game: &mut Game, routine: Routine, choice: usize) {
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
            Routine::SmoothMotion => self.smooth = !self.smooth,
            Routine::SizeDisplay => self.size_display(choice),
            Routine::Sound => self.setup_next_menu(MenuId::Sound),
            Routine::FinishReadThis => self.setup_next_menu(MenuId::Main),
            Routine::LoadSelect => self.load_select(game, choice),
            Routine::SaveSelect => self.save_select(choice),
            Routine::Multiplayer => self.multiplayer(game),
            Routine::EditName => self.edit(Field::Name),
            Routine::HostMenu => self.setup_next_menu(MenuId::Host),
            Routine::ChangeLine => self.change(self.item_on, choice == 1),
            Routine::EditPort => self.edit(Field::Port),
            Routine::Host => self.host(),
            Routine::JoinMenu => self.join_menu(),
            Routine::EditAddress => self.edit(Field::Address),
            Routine::Join => self.join(choice),
            Routine::Cancel => self.cancel(),
        }
    }
}
