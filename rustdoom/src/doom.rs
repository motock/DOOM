//! The game as a whole, after `d_main.c`: the events, one tic of
//! everything, the drawing of a frame (`D_Display`) and the title
//! pictures and demos that play when nobody does. With it go the
//! border round a small view from `r_draw.c`.
//!
//! What is left to the program around it is small: hand over the keys
//! and the mouse, call [`Doom::tick`] 35 times a second and
//! [`Doom::display`] after it, and show [`Doom::screen`] in the
//! colours of [`Doom::colors`]. With [`Doom::display_at`] it can draw
//! more frames than there are tics.

use std::collections::VecDeque;

use crate::fixed::Fixed;
use crate::game::{Controls, Event, Game, GameAction, GameState};
use crate::hud::View;
use crate::menu::{process_event, Menu, Request};
use crate::misc::settings::Settings;
use crate::misc::write_file;
use crate::play::player::{PlayerState, TicCmd, MAXPLAYERS};
use crate::play::sound::SoundEvent;
use crate::play::{GameMode, Skill};
use crate::rdata::{Pictures, RenderData};
use crate::render::{Renderer, SCREENHEIGHT, SCREENWIDTH};
use crate::video::pcx::pcx_file;
use crate::video::{draw_patch, Patch, GAMMATABLE};
use crate::wad::{Wad, WadError};
use crate::wipe::Melt;

mod between;

use between::Motion;

const SBARHEIGHT: usize = 32;

/// The whole game.
pub struct Doom<'a> {
    pub wad: &'a Wad,
    pub data: RenderData,
    pub game: Game,
    pub menu: Menu,
    pub renderer: Renderer,

    /// The picture: 320 by 200 numbers of colours, in rows
    /// (`screens[0]`).
    pub screen: Vec<u8>,
    /// The border round a small view (`screens[1]`).
    background: Vec<u8>,

    /// The 256 colours to show the picture in, as red, green and
    /// blue, with the brightness setting worked in (`I_SetPalette`).
    pub colors: [[u8; 3]; 256],
    /// The number of the palette the colours were made from.
    pub palette: i32,

    /// The program is to end (`I_Quit`).
    pub quit: bool,

    /// The time in tics, for the menu's handling of the mouse. It
    /// counts the tics run unless the program sets it.
    pub time: i32,

    events: VecDeque<Event>,

    // DEMO LOOP
    demosequence: i32,
    pagename: &'static str,

    // What D_Display keeps from one frame to the next.
    viewactivestate: bool,
    menuactivestate: bool,
    inhelpscreensstate: bool,
    fullscreen: bool,
    oldgamestate: Option<GameState>,
    borderdrawcount: i32,
    /// `R_SetViewSize` was called: the size of the view changes with
    /// the next frame.
    setsizeneeded: bool,
    /// The state of the game in the last frame drawn
    /// (`wipegamestate`). When it differs from the state now, one
    /// screen melts into the other. `None` forces that with the next
    /// frame.
    pub wipegamestate: Option<GameState>,
    /// A melt under way: see [`Doom::wipe`].
    melt: Option<Melt>,
    /// What was before the last tic, for the frames after it.
    motion: Motion,
}

impl<'a> Doom<'a> {
    /// `D_DoomMain`, as far as it sets the game up: everything is
    /// made, and the title is to come up with the first tic.
    pub fn new(wad: &'a Wad, mode: GameMode) -> Result<Doom<'a>, WadError> {
        let data = RenderData::new(wad)?;
        let renderer = Renderer::new(wad, &data)?;
        let mut doom = Doom {
            wad,
            data,
            game: Game::new(mode),
            menu: Menu::new(mode),
            renderer,
            screen: vec![0; SCREENWIDTH * SCREENHEIGHT],
            background: vec![0; SCREENWIDTH * SCREENHEIGHT],
            colors: [[0; 3]; 256],
            palette: 0,
            quit: false,
            time: 0,
            events: VecDeque::new(),
            demosequence: 0,
            pagename: "TITLEPIC",
            viewactivestate: false,
            menuactivestate: false,
            inhelpscreensstate: false,
            fullscreen: false,
            oldgamestate: None,
            borderdrawcount: 0,
            // R_Init sets the size of the view
            setsizeneeded: true,
            wipegamestate: Some(GameState::DemoScreen),
            melt: None,
            motion: Motion::default(),
        };
        doom.set_palette(0)?;
        doom.start_title();
        Ok(doom)
    }

    /// Makes the settings of the last run those of this one, as
    /// `M_LoadDefaults` does before anything is set up.
    pub fn apply_settings(&mut self, settings: &Settings) -> Result<(), WadError> {
        let number = |name| settings.number(name);
        let key = |name| settings.number(name) as usize;

        self.menu.sfx_volume = number("sfx_volume");
        self.menu.music_volume = number("music_volume");
        self.menu.show_messages = number("show_messages");
        self.menu.mouse_sensitivity = number("mouse_sensitivity");
        self.menu.detail_level = number("detaillevel");
        self.menu.set_screenblocks(number("screenblocks"));
        self.menu.usegamma = key("usegamma");

        self.game.set_sfx_volume(self.menu.sfx_volume);
        self.game.hud.show_messages = self.menu.show_messages != 0;
        for (text, kept) in self
            .game
            .hud
            .chat_macros
            .iter_mut()
            .zip(&settings.chat_macros)
        {
            // Every message of the game stays for the whole run.
            if text.as_bytes() != kept {
                *text = String::from_utf8_lossy(kept).into_owned().leak();
            }
        }
        self.game.input.controls = Controls {
            key_right: key("key_right"),
            key_left: key("key_left"),
            key_up: key("key_up"),
            key_down: key("key_down"),
            key_strafeleft: key("key_strafeleft"),
            key_straferight: key("key_straferight"),
            key_fire: key("key_fire"),
            key_use: key("key_use"),
            key_strafe: key("key_strafe"),
            key_speed: key("key_speed"),
            key_up2: key("key_up2"),
            key_down2: key("key_down2"),
            key_strafeleft2: key("key_strafeleft2"),
            key_straferight2: key("key_straferight2"),
            key_use2: key("key_use2"),
            mouse_move: number("mouse_move") != 0,
            mousebfire: number("mouseb_fire"),
            mousebstrafe: number("mouseb_strafe"),
            mousebforward: number("mouseb_forward"),
            joybfire: number("joyb_fire"),
            joybstrafe: number("joyb_strafe"),
            joybuse: number("joyb_use"),
            joybspeed: number("joyb_speed"),
            mouse_sensitivity: number("mouse_sensitivity"),
        };

        self.setsizeneeded = true;
        self.set_palette(0)
    }

    /// Writes what the menu can change into the settings, to be kept
    /// for the next run.
    pub fn store_settings(&self, settings: &mut Settings) {
        for (name, value) in [
            ("sfx_volume", self.menu.sfx_volume),
            ("music_volume", self.menu.music_volume),
            ("show_messages", self.menu.show_messages),
            ("mouse_sensitivity", self.menu.mouse_sensitivity),
            ("detaillevel", self.menu.detail_level),
            ("screenblocks", self.menu.screenblocks),
            ("usegamma", self.menu.usegamma as i32),
        ] {
            let taken = settings.set_number(name, value);
            debug_assert!(taken, "{name} {value}");
        }
    }

    /// `I_SetPalette` with one of the palettes of the PLAYPAL lump.
    fn set_palette(&mut self, palette: i32) -> Result<(), WadError> {
        let playpal = self.wad.lump_by_name("PLAYPAL")?;
        let colors = playpal
            .get(palette as usize * 768..palette as usize * 768 + 768)
            .ok_or_else(|| WadError::BadLump("PLAYPAL is too short".to_string()))?;
        let gamma = &GAMMATABLE[self.menu.usegamma];
        for (color, rgb) in self.colors.iter_mut().zip(colors.chunks_exact(3)) {
            *color = [
                gamma[rgb[0] as usize],
                gamma[rgb[1] as usize],
                gamma[rgb[2] as usize],
            ];
        }
        self.palette = palette;
        Ok(())
    }

    /// `D_PostEvent`: called by the I/O functions when input is
    /// detected.
    pub fn post_event(&mut self, ev: Event) {
        self.events.push_back(ev);
    }

    /// `D_StartTitle`
    pub fn start_title(&mut self) {
        self.game.action = GameAction::Nothing;
        self.demosequence = -1;
        // D_AdvanceDemo
        self.game.advancedemo = true;
    }

    /// Starts a game at once, as the `-warp` and `-skill` options do,
    /// in place of the title.
    pub fn start_game(&mut self, skill: Skill, episode: i32, map: i32) {
        self.game.advancedemo = false;
        self.game.defered_init_new(skill, episode, map);
    }

    /// Puts a game in place of the one that is there, as it is when the
    /// program has started. What the settings say stays, and what was
    /// heard of the old one stops.
    pub(crate) fn start_over(&mut self) {
        let new = Game::new(self.game.mode);
        let old = std::mem::replace(&mut self.game, new);
        let game = &mut self.game;
        game.input.controls = old.input.controls;
        game.hud.show_messages = old.hud.show_messages;
        game.hud.chat_macros = old.hud.chat_macros;
        game.set_sfx_volume(self.menu.sfx_volume);
        if old.paused {
            game.sounds.push(SoundEvent::ResumeMusic);
        }
        game.sounds.push(SoundEvent::StopAll);
        // These were for the old one.
        self.events.clear();
        self.menu.clear_menus();
        self.motion.forget();
    }

    /// Plays a demo lump in place of the title, as `-playdemo` does:
    /// the program ends with the demo.
    pub fn play_demo(&mut self, name: &str) -> Result<(), WadError> {
        self.game.advancedemo = false;
        self.game.singledemo = true;
        self.game
            .defered_play_demo(self.wad.lump_by_name(name)?.to_vec());
        Ok(())
    }

    /// `D_DoAdvanceDemo`: this cycles through the demo sequences.
    fn do_advance_demo(&mut self) -> Result<(), WadError> {
        let game = &mut self.game;
        if let Some(world) = game.world.as_mut() {
            // not reborn
            world.players[game.consoleplayer].playerstate = PlayerState::Live;
        }
        game.advancedemo = false;
        game.usergame = false; // no save / end game here
        game.paused = false;
        game.action = GameAction::Nothing;

        let commercial = game.mode == GameMode::Commercial;
        let retail = game.mode == GameMode::Retail;
        self.demosequence = (self.demosequence + 1) % if retail { 7 } else { 6 };

        let mut demo = None;
        match self.demosequence {
            0 => {
                game.pagetic = if commercial { 35 * 11 } else { 170 };
                game.state = GameState::DemoScreen;
                self.pagename = "TITLEPIC";
                game.change_music(if commercial { "dm2ttl" } else { "intro" }, false);
            }
            1 => demo = Some("DEMO1"),
            2 => {
                game.pagetic = 200;
                game.state = GameState::DemoScreen;
                self.pagename = "CREDIT";
            }
            3 => demo = Some("DEMO2"),
            4 => {
                game.state = GameState::DemoScreen;
                if commercial {
                    game.pagetic = 35 * 11;
                    self.pagename = "TITLEPIC";
                    game.change_music("dm2ttl", false);
                } else {
                    game.pagetic = 200;
                    self.pagename = if retail { "CREDIT" } else { "HELP2" };
                }
            }
            5 => demo = Some("DEMO3"),
            // THE DEFINITIVE DOOM Special Edition demo
            _ => demo = Some("DEMO4"),
        }
        if let Some(name) = demo {
            game.defered_play_demo(self.wad.lump_by_name(name)?.to_vec());
        }
        Ok(())
    }

    /// Puts a message at the top of the screen.
    fn tell(&mut self, message: &'static str) {
        if let Some(world) = self.game.world.as_mut() {
            world.players[self.game.consoleplayer].message = Some(message);
        }
    }

    /// `M_ScreenShot`: writes the picture that is on the screen to the
    /// first of `DOOM00.pcx` to `DOOM99.pcx` that is not there, next to
    /// the saved games. The original ends the program when it can not.
    fn screen_shot(&mut self) -> Result<(), WadError> {
        let playpal = self.wad.lump_by_name("PLAYPAL")?;
        let palette = playpal
            .first_chunk::<768>()
            .ok_or_else(|| WadError::BadLump("PLAYPAL is too short".to_string()))?;
        let name = (0..=99)
            .map(|i| self.menu.save_dir.join(format!("DOOM{i:02}.pcx")))
            .find(|name| !name.exists());
        let Some(name) = name else {
            self.tell("no room for another screen shot!");
            return Ok(());
        };
        let pcx = pcx_file(&self.screen, SCREENWIDTH, SCREENHEIGHT, palette);
        if let Err(err) = write_file(&name, &pcx) {
            eprintln!("could not write {}: {err}", name.display());
            self.tell("the screen shot could not be written!");
        }
        Ok(())
    }

    /// Carries out what the menu and the game have asked for.
    pub(crate) fn requests(&mut self) -> Result<(), WadError> {
        // The sounds first: a slider clicks before it moves.
        for sfx in std::mem::take(&mut self.menu.sounds) {
            self.game.start_sound(sfx);
        }

        for request in std::mem::take(&mut self.menu.requests) {
            match request {
                Request::Quit => self.quit = true,
                Request::StartTitle => self.start_title(),
                Request::SetViewSize => self.setsizeneeded = true,
                Request::Palette => self.set_palette(0)?,
                Request::SfxVolume => self.game.set_sfx_volume(self.menu.sfx_volume),
                Request::MusicVolume => {
                    let volume = self.menu.music_volume;
                    self.game.sounds.push(SoundEvent::MusicVolume(volume));
                }
            }
        }

        if let Some(err) = self.game.load_error.take() {
            eprintln!("could not load the game: {err}");
            self.menu.load_failed();
        }

        if let Some((slot, save)) = self.game.saved.take() {
            let name = self.menu.save_dir.join(crate::game::save_game_name(slot));
            if let Err(err) = write_file(&name, &save) {
                // The game goes on, and what was saved there before is
                // still there.
                eprintln!("could not write {}: {err}", name.display());
                self.tell("the game could not be saved!");
            }
        }

        if std::mem::take(&mut self.game.screenshot) {
            self.screen_shot()?;
        }

        if self.game.quit {
            self.quit = true;
        }

        // The game has started these itself.
        self.game.hud.sounds.clear();
        self.game.intermission.sounds.clear();
        self.game.finale.sounds.clear();
        Ok(())
    }

    /// One tic of everything, as an iteration of `D_DoomLoop` runs it:
    /// the events go to the menu and the game, the player's keys are
    /// made into a command, and the menu and the game have their tic.
    ///
    /// The sounds and the music it starts are left in `game.sounds`
    /// until the next tic.
    pub fn tick(&mut self) -> Result<(), WadError> {
        self.game.sounds.clear();
        self.process_events()?;

        let mut cmds = [TicCmd::default(); MAXPLAYERS];
        cmds[self.game.consoleplayer] = self.game.build_ticcmd();
        self.run_tic(&cmds)
    }

    /// `D_ProcessEvents`: send all the events of the given timestamp
    /// down the responder chain
    pub(crate) fn process_events(&mut self) -> Result<(), WadError> {
        while let Some(ev) = self.events.pop_front() {
            process_event(&mut self.menu, &mut self.game, ev, self.time);
            self.requests()?;
        }
        Ok(())
    }

    /// The tic itself: the menu and the game have theirs.
    pub(crate) fn run_tic(&mut self, cmds: &[TicCmd; MAXPLAYERS]) -> Result<(), WadError> {
        if self.game.advancedemo {
            self.do_advance_demo()?;
        }
        self.menu.ticker();
        let pictures = Pictures {
            wad: self.wad,
            data: &self.data,
        };
        self.motion.note(&self.game);
        self.game.ticker(self.wad, &pictures, cmds)?;
        self.motion.ran(&self.game);

        // The animated pictures of walls and floors, which the level's
        // tic sets from the time it started with.
        if let Some(world) = &self.game.world {
            if self.game.state == GameState::Level && world.leveltime > 0 {
                self.data.animate(world.leveltime - 1);
            }
        }
        self.time += 1;

        self.requests()
    }

    /// `R_FillBackScreen`: fills the back screen with a pattern for
    /// variable screen sizes. Also draws a beveled edge.
    fn fill_back_screen(&mut self) -> Result<(), WadError> {
        let (x0, y0, width, height) = self.renderer.view_window();
        if width == SCREENWIDTH {
            return Ok(());
        }
        let (x0, y0, width, height) = (x0 as i32, y0 as i32, width as i32, height as i32);
        let wad = self.wad;

        // DOOM border patch, or DOOM II border patch.
        let name = if self.game.mode == GameMode::Commercial {
            "GRNROCK"
        } else {
            "FLOOR7_2"
        };
        let src = wad.lump_by_name(name)?;
        if src.len() < 4096 {
            return Err(WadError::BadLump(format!("{name} is not a flat")));
        }

        for y in 0..SCREENHEIGHT - SBARHEIGHT {
            let row = &src[(y & 63) << 6..((y & 63) << 6) + 64];
            for x in (0..SCREENWIDTH).step_by(64) {
                let dest = y * SCREENWIDTH + x;
                self.background[dest..dest + 64].copy_from_slice(row);
            }
        }

        let dest = &mut self.background;
        let patch = |name: &str| wad.lump_by_name(name).map(Patch);

        for x in (0..width).step_by(8) {
            draw_patch(dest, x0 + x, y0 - 8, patch("BRDR_T")?);
        }
        for x in (0..width).step_by(8) {
            draw_patch(dest, x0 + x, y0 + height, patch("BRDR_B")?);
        }
        for y in (0..height).step_by(8) {
            draw_patch(dest, x0 - 8, y0 + y, patch("BRDR_L")?);
        }
        for y in (0..height).step_by(8) {
            draw_patch(dest, x0 + width, y0 + y, patch("BRDR_R")?);
        }

        // Draw beveled edge.
        draw_patch(dest, x0 - 8, y0 - 8, patch("BRDR_TL")?);
        draw_patch(dest, x0 + width, y0 - 8, patch("BRDR_TR")?);
        draw_patch(dest, x0 - 8, y0 + height, patch("BRDR_BL")?);
        draw_patch(dest, x0 + width, y0 + height, patch("BRDR_BR")?);
        Ok(())
    }

    /// `R_VideoErase`: copy a screen buffer.
    fn video_erase(&mut self, ofs: usize, count: usize) {
        self.screen[ofs..ofs + count].copy_from_slice(&self.background[ofs..ofs + count]);
    }

    /// `R_DrawViewBorder`: draws the border around the view for
    /// different size windows?
    fn draw_view_border(&mut self) {
        let (_, _, width, height) = self.renderer.view_window();
        if width == SCREENWIDTH {
            return;
        }

        let top = ((SCREENHEIGHT - SBARHEIGHT) - height) / 2;
        let mut side = (SCREENWIDTH - width) / 2;

        // copy top and one line of left side
        self.video_erase(0, top * SCREENWIDTH + side);

        // copy one line of right side and bottom
        let ofs = (height + top) * SCREENWIDTH - side;
        self.video_erase(ofs, top * SCREENWIDTH + side);

        // copy sides using wraparound
        let mut ofs = top * SCREENWIDTH + SCREENWIDTH - side;
        side <<= 1;

        for _ in 1..height {
            self.video_erase(ofs, side);
            ofs += SCREENWIDTH;
        }
    }

    /// `D_Display`: draw current display, possibly wiping it from the
    /// previous.
    pub fn display(&mut self) -> Result<(), WadError> {
        self.draw(None)
    }

    /// Draws a frame, after a tic or, with a fraction, between two.
    fn draw(&mut self, fraction: Option<Fixed>) -> Result<(), WadError> {
        let wad = self.wad;
        let mut redrawsbar = false;

        // change the view size if needed
        if self.setsizeneeded {
            // R_ExecuteSetViewSize
            self.setsizeneeded = false;
            self.renderer
                .set_view_size(self.menu.screenblocks, self.menu.detail_level as u32);
            self.oldgamestate = None; // force background redraw
            self.borderdrawcount = 3;
        }

        let state = self.game.state;
        let level = state == GameState::Level && self.game.gametic != 0;
        let automap = self.game.automap.active;
        let (viewwindowx, viewwindowy, scaledviewwidth, viewheight) = self.renderer.view_window();

        // save the current screen if about to wipe
        let wipe = Some(state) != self.wipegamestate;
        let wipe_scr_start = wipe.then(|| self.screen.clone());

        if level {
            let view = View::new(
                viewwindowx as i32,
                viewwindowy as i32,
                scaledviewwidth as i32,
                viewheight as i32,
            );
            self.game
                .hud
                .erase(&mut self.screen, &self.background, view, automap);
        }

        // do buffered drawing
        match state {
            GameState::Level => {
                if level {
                    if automap {
                        self.game
                            .automap
                            .drawer(wad, &self.game, &mut self.screen)?;
                    }
                    if wipe || (viewheight != 200 && self.fullscreen) {
                        redrawsbar = true;
                    }
                    if self.inhelpscreensstate && !self.menu.inhelpscreens {
                        redrawsbar = true; // just put away the help screen
                    }
                    let world = self.game.world.as_ref().expect("a level is being played");
                    let plyr = &world.players[self.game.consoleplayer];
                    self.game.status_bar.drawer(
                        wad,
                        plyr,
                        &mut self.screen,
                        viewheight == 200,
                        redrawsbar,
                        automap,
                    )?;
                    self.fullscreen = viewheight == 200;
                }
            }
            GameState::Intermission => self.game.intermission.drawer(wad, &mut self.screen)?,
            GameState::Finale => {
                self.game
                    .finale
                    .drawer(wad, &self.data, &self.renderer, &mut self.screen)?;
            }
            GameState::DemoScreen => {
                // D_PageDrawer
                let page = Patch(wad.lump_by_name(self.pagename)?);
                draw_patch(&mut self.screen, 0, 0, page);
            }
        }
        if let Some(palette) = self.game.status_bar.set_palette.take() {
            self.set_palette(palette)?;
        }

        // draw the view directly
        if level && !automap {
            let player = self.game.displayplayer;
            let world = self.game.world.as_mut().expect("a level is being played");
            let view = self
                .motion
                .look(world, player, fraction, &mut self.renderer);
            self.renderer.render_player_view(
                &mut world.level,
                wad,
                &mut self.data,
                &view,
                &self.motion.scene,
                &mut self.screen,
            );
        }

        if level {
            self.game.hud.drawer(wad, &mut self.screen, automap)?;
        }

        // clean up border stuff
        if Some(state) != self.oldgamestate && state != GameState::Level {
            self.set_palette(0)?;
        }

        // see if the border needs to be initially drawn
        if state == GameState::Level && self.oldgamestate != Some(GameState::Level) {
            self.viewactivestate = false; // view was not active
            self.fill_back_screen()?; // draw the pattern into the back screen
        }

        // see if the border needs to be updated to the screen
        if state == GameState::Level && !automap && scaledviewwidth != 320 {
            if self.game.menuactive || self.menuactivestate || !self.viewactivestate {
                self.borderdrawcount = 3;
            }
            if self.borderdrawcount != 0 {
                self.draw_view_border(); // erase old menu stuff
                self.borderdrawcount -= 1;
            }
        }

        self.menuactivestate = self.game.menuactive;
        self.viewactivestate = self.game.viewactive;
        self.inhelpscreensstate = self.menu.inhelpscreens;
        self.oldgamestate = Some(state);
        self.wipegamestate = Some(state);

        // draw pause pic
        if self.game.paused {
            let y = if automap { 4 } else { viewwindowy as i32 + 4 };
            let x = viewwindowx as i32 + (scaledviewwidth as i32 - 68) / 2;
            draw_patch(&mut self.screen, x, y, Patch(wad.lump_by_name("M_PAUSE")?));
        }

        // menus go directly to the screen
        self.menu.drawer(wad, &mut self.screen)?; // menu is drawn even on top of everything

        // normal update, or wipe update
        if let Some(start) = wipe_scr_start {
            let end = self.screen.clone();
            let game = &mut self.game;
            self.melt = Some(Melt::new(&start, &end, &mut self.screen, || {
                game.m_random()
            }));
        }
        Ok(())
    }

    /// True while one screen melts into the next. The frame that
    /// [`Doom::display`] has left is then the old one, and not to be
    /// shown: in place of tics and frames, [`Doom::wipe`] is to be
    /// called with the tics gone by, each time at least one has, and
    /// its frames shown, until this is false again.
    pub fn wiping(&self) -> bool {
        self.melt.is_some()
    }

    /// One turn of the loop at the end of `D_Display`: moves the melt
    /// on by some tics and draws the menu over it.
    pub fn wipe(&mut self, tics: i32) -> Result<(), WadError> {
        if let Some(melt) = self.melt.as_mut() {
            if melt.step(&mut self.screen, tics) {
                self.melt = None;
            }
        }
        // menu is drawn even on top of wipes
        self.menu.drawer(self.wad, &mut self.screen)
    }
}
