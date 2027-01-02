//! The game in a window, through SDL2: the part `i_video.c` and the
//! main loop of `d_main.c` play in the C program.
//!
//!     rustdoom-sdl [-iwad file.wad] [-file maps.wad...]
//!                  [-1|-2|-3|-4] [-fullscreen]
//!                  [-skill 1-5] [-warp episode map]
//!                  [-playdemo lump] [-frames count] [-nosound] [-nomusic]
//!                  [-config file] [-nomouse] [-devparm]
//!                  [-net player other... [-port number] [-dup tics]
//!                   [-extratic] [-deathmatch | -altdeath]
//!                   [-nomonsters] [-respawn]]
//!
//! Without `-iwad` the WAD file is looked for in the directory named
//! by DOOMWADDIR, or else in the current one. `-file` adds maps of other
//! WAD files, which take the place of the game's. The digit options set
//! how many times the window is larger than the picture (3 to begin
//! with). `-frames` ends the program after that many frames, for
//! trying it out. `-nosound` plays no sounds and no music,
//! `-nomusic` no music. The settings are read from the file `-config`
//! names, or `.doomrc` in the home directory as for the C game, and
//! written there at the end. `-nomouse` leaves the mouse alone.
//! `-devparm` lets F1 write a picture of the screen, `DOOM00.pcx`.
//!
//! `-net` plays with the computers it names, over UDP, as the player of
//! that number. The first player says what is played; the C game can be
//! among them. See the README for the options that go with it. Without
//! it, the menu "Multiplayer" hosts and joins games.
//!
//! SDL2 is called directly, with the few declarations below, so that
//! the crate needs no others. Build with `--features sdl2`, or with
//! `--features sdl2-mixer` to have music, which needs SDL2_mixer too.

use std::ffi::{c_char, c_int, c_void, CStr};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex};

#[path = "rustdoom-sdl/audio.rs"]
mod audio;
#[path = "rustdoom-sdl/net.rs"]
mod net;
#[path = "rustdoom-sdl/options.rs"]
mod options;
#[cfg(feature = "sdl2-mixer")]
#[path = "rustdoom-sdl/sdl_mixer.rs"]
mod sdl_mixer;

use audio::AudioDevice;
use options::Options;
use rustdoom::addons::add_maps;
use rustdoom::automap::KEY_TAB;
use rustdoom::doom::Doom;
use rustdoom::game::{
    Event, KEY_DOWNARROW, KEY_F12, KEY_LEFTARROW, KEY_PAUSE, KEY_RALT, KEY_RCTRL, KEY_RIGHTARROW,
    KEY_RSHIFT, KEY_UPARROW,
};
use rustdoom::menu::{
    KEY_BACKSPACE, KEY_ENTER, KEY_EQUALS, KEY_ESCAPE, KEY_F1, KEY_F11, KEY_MINUS,
};
use rustdoom::misc::net_settings::NetSettings;
use rustdoom::misc::settings::Settings;
use rustdoom::misc::write_file;
use rustdoom::music::{MusicBackend, MusicPlayer, NullMusic};
use rustdoom::net::lobby::who::WadId;
use rustdoom::net::running::Running;
use rustdoom::net::session::{Places, Session};
use rustdoom::net::setup::NetStart;
use rustdoom::play::{GameMode, Skill};
use rustdoom::rdata::RenderData;
use rustdoom::render::{SCREENHEIGHT, SCREENWIDTH};
use rustdoom::sounds::mixer::Mixer;
use rustdoom::sounds::player::SoundPlayer;
use rustdoom::wad::Wad;

// The declarations of SDL2 that are used, from its headers.

const SDL_INIT_VIDEO: u32 = 0x20;
const SDL_WINDOWPOS_CENTERED: c_int = 0x2fff_0000;
const SDL_WINDOW_RESIZABLE: u32 = 0x20;
const SDL_WINDOW_ALLOW_HIGHDPI: u32 = 0x2000;
const SDL_WINDOW_FULLSCREEN_DESKTOP: u32 = 0x1001;
const SDL_PIXELFORMAT_ARGB8888: u32 = 0x1636_2004;
const SDL_TEXTUREACCESS_STREAMING: c_int = 1;
const SDL_TEXTUREACCESS_TARGET: c_int = 2;

const SDL_QUIT: u32 = 0x100;
const SDL_KEYDOWN: u32 = 0x300;
const SDL_KEYUP: u32 = 0x301;
const SDL_MOUSEMOTION: u32 = 0x400;
const SDL_MOUSEBUTTONDOWN: u32 = 0x401;
const SDL_MOUSEBUTTONUP: u32 = 0x402;

const SDLK_BACKSPACE: i32 = 0x8;
const SDLK_DELETE: i32 = 0x7f;
const SDLK_F1: i32 = 0x4000_003a;
const SDLK_F10: i32 = 0x4000_0043;
const SDLK_F11: i32 = 0x4000_0044;
const SDLK_F12: i32 = 0x4000_0045;
const SDLK_PAUSE: i32 = 0x4000_0048;
const SDLK_RIGHT: i32 = 0x4000_004f;
const SDLK_LEFT: i32 = 0x4000_0050;
const SDLK_DOWN: i32 = 0x4000_0051;
const SDLK_UP: i32 = 0x4000_0052;
const SDLK_KP_MINUS: i32 = 0x4000_0056;
const SDLK_KP_PLUS: i32 = 0x4000_0057;
const SDLK_KP_ENTER: i32 = 0x4000_0058;
const SDLK_KP_EQUALS: i32 = 0x4000_0067;
const SDLK_LCTRL: i32 = 0x4000_00e0;
const SDLK_LSHIFT: i32 = 0x4000_00e1;
const SDLK_LALT: i32 = 0x4000_00e2;
const SDLK_RCTRL: i32 = 0x4000_00e4;
const SDLK_RSHIFT: i32 = 0x4000_00e5;
const SDLK_RALT: i32 = 0x4000_00e6;

const SDL_BUTTON_LEFT: u8 = 1;
const SDL_BUTTON_MIDDLE: u8 = 2;
const SDL_BUTTON_RIGHT: u8 = 3;

/// `SDL_Event`: 56 bytes, of which a few are read.
#[repr(C, align(8))]
struct SdlEvent([u8; 56]);

impl SdlEvent {
    fn kind(&self) -> u32 {
        u32::from_ne_bytes(self.0[0..4].try_into().unwrap())
    }

    fn int(&self, at: usize) -> i32 {
        i32::from_ne_bytes(self.0[at..at + 4].try_into().unwrap())
    }

    /// `key.repeat`
    fn key_repeat(&self) -> bool {
        self.0[13] != 0
    }

    /// `key.keysym.sym`
    fn key_sym(&self) -> i32 {
        self.int(20)
    }

    /// `button.button`
    fn button(&self) -> u8 {
        self.0[16]
    }

    /// `motion.xrel` and `motion.yrel`
    fn motion(&self) -> (i32, i32) {
        (self.int(28), self.int(32))
    }
}

#[link(name = "SDL2")]
extern "C" {
    fn SDL_Init(flags: u32) -> c_int;
    fn SDL_Quit();
    fn SDL_GetError() -> *const c_char;
    fn SDL_CreateWindow(
        title: *const c_char,
        x: c_int,
        y: c_int,
        w: c_int,
        h: c_int,
        flags: u32,
    ) -> *mut c_void;
    fn SDL_CreateRenderer(window: *mut c_void, index: c_int, flags: u32) -> *mut c_void;
    fn SDL_RenderSetLogicalSize(renderer: *mut c_void, w: c_int, h: c_int) -> c_int;
    fn SDL_SetHint(name: *const c_char, value: *const c_char) -> c_int;
    fn SDL_CreateTexture(
        renderer: *mut c_void,
        format: u32,
        access: c_int,
        w: c_int,
        h: c_int,
    ) -> *mut c_void;
    fn SDL_UpdateTexture(
        texture: *mut c_void,
        rect: *const c_void,
        pixels: *const c_void,
        pitch: c_int,
    ) -> c_int;
    fn SDL_SetRenderDrawColor(renderer: *mut c_void, r: u8, g: u8, b: u8, a: u8) -> c_int;
    fn SDL_RenderClear(renderer: *mut c_void) -> c_int;
    fn SDL_SetRenderTarget(renderer: *mut c_void, texture: *mut c_void) -> c_int;
    fn SDL_RenderCopy(
        renderer: *mut c_void,
        texture: *mut c_void,
        src: *const c_void,
        dst: *const c_void,
    ) -> c_int;
    fn SDL_RenderPresent(renderer: *mut c_void);
    fn SDL_PollEvent(event: *mut SdlEvent) -> c_int;
    fn SDL_GetTicks() -> u32;
    fn SDL_Delay(ms: u32);
    fn SDL_SetRelativeMouseMode(enabled: c_int) -> c_int;
    fn SDL_DestroyTexture(texture: *mut c_void);
    fn SDL_DestroyRenderer(renderer: *mut c_void);
    fn SDL_DestroyWindow(window: *mut c_void);
}

fn sdl_error(what: &str) -> String {
    // SAFETY: SDL_GetError returns a string that ends with a zero and
    // stays until the next call into SDL.
    let text = unsafe { CStr::from_ptr(SDL_GetError()) };
    format!("{what}: {}", text.to_string_lossy())
}

// The picture keeps DOOM's 320x200, but is shown at 4:3 as it was on
// the monitors of its day.
const ASPECT_WIDTH: c_int = 320;
const ASPECT_HEIGHT: c_int = 240;

/// `xlatekey`: translates the key of an SDL event into a DOOM key.
fn xlatekey(sym: i32) -> usize {
    match sym {
        SDLK_LEFT => KEY_LEFTARROW,
        SDLK_RIGHT => KEY_RIGHTARROW,
        SDLK_DOWN => KEY_DOWNARROW,
        SDLK_UP => KEY_UPARROW,
        0x1b => KEY_ESCAPE,
        0x0d | SDLK_KP_ENTER => KEY_ENTER,
        0x09 => KEY_TAB,
        SDLK_F1..=SDLK_F10 => KEY_F1 + (sym - SDLK_F1) as usize,
        SDLK_F11 => KEY_F11,
        SDLK_F12 => KEY_F12,

        SDLK_BACKSPACE | SDLK_DELETE => KEY_BACKSPACE,

        SDLK_PAUSE => KEY_PAUSE,

        SDLK_KP_EQUALS | SDLK_KP_PLUS => KEY_EQUALS,
        SDLK_KP_MINUS => KEY_MINUS,

        SDLK_LSHIFT | SDLK_RSHIFT => KEY_RSHIFT,
        SDLK_LCTRL | SDLK_RCTRL => KEY_RCTRL,
        SDLK_LALT | SDLK_RALT => KEY_RALT,

        // The printable keys are the ASCII characters, in lower case.
        0x20..=0x7e => (sym as u8).to_ascii_lowercase() as usize,
        _ => 0,
    }
}

/// `I_MouseButtonBit`
fn mouse_button_bit(button: u8) -> i32 {
    match button {
        SDL_BUTTON_LEFT => 1,
        SDL_BUTTON_RIGHT => 2,
        SDL_BUTTON_MIDDLE => 4,
        _ => 0,
    }
}

/// The window and what is drawn into it.
struct Video {
    window: *mut c_void,
    renderer: *mut c_void,
    frametexture: *mut c_void,
    scaledtexture: *mut c_void,
    framepixels: Vec<u32>,
    mousebuttonstate: i32,
    /// Whether the mouse plays the game (`mouseactive`).
    mouseactive: bool,
}

impl Video {
    /// `I_InitGraphics`
    fn new(multiply: c_int, fullscreen: bool, grabmouse: bool) -> Result<Video, String> {
        // SAFETY: plain calls into SDL with strings that end with a
        // zero; every pointer that comes back is checked.
        unsafe {
            if SDL_Init(SDL_INIT_VIDEO) < 0 {
                return Err(sdl_error("Could not start SDL video"));
            }

            // Whatever has been made is closed again when one of the
            // next steps fails and this is dropped.
            let mut video = Video {
                window: null_mut(),
                renderer: null_mut(),
                frametexture: null_mut(),
                scaledtexture: null_mut(),
                framepixels: vec![0; SCREENWIDTH * SCREENHEIGHT],
                mousebuttonstate: 0,
                mouseactive: grabmouse,
            };

            let mut flags = SDL_WINDOW_RESIZABLE | SDL_WINDOW_ALLOW_HIGHDPI;
            if fullscreen {
                flags |= SDL_WINDOW_FULLSCREEN_DESKTOP;
            }
            video.window = SDL_CreateWindow(
                c"DOOM".as_ptr(),
                SDL_WINDOWPOS_CENTERED,
                SDL_WINDOWPOS_CENTERED,
                ASPECT_WIDTH * multiply,
                ASPECT_HEIGHT * multiply,
                flags,
            );
            if video.window.is_null() {
                return Err(sdl_error("Could not create a window"));
            }

            video.renderer = SDL_CreateRenderer(video.window, -1, 0);
            if video.renderer.is_null() {
                return Err(sdl_error("Could not create a renderer"));
            }

            // Whatever the size of the window, keep 4:3 with black bars.
            SDL_RenderSetLogicalSize(video.renderer, ASPECT_WIDTH, ASPECT_HEIGHT);

            let quality = c"SDL_RENDER_SCALE_QUALITY".as_ptr();
            SDL_SetHint(quality, c"nearest".as_ptr());
            video.frametexture = SDL_CreateTexture(
                video.renderer,
                SDL_PIXELFORMAT_ARGB8888,
                SDL_TEXTUREACCESS_STREAMING,
                SCREENWIDTH as c_int,
                SCREENHEIGHT as c_int,
            );
            if video.frametexture.is_null() {
                return Err(sdl_error("Could not create the frame texture"));
            }

            // The frame is first made larger with sharp pixels, and
            // that is then fitted to the window smoothly. Done without
            // where the renderer can not draw into a texture.
            SDL_SetHint(quality, c"linear".as_ptr());
            video.scaledtexture = SDL_CreateTexture(
                video.renderer,
                SDL_PIXELFORMAT_ARGB8888,
                SDL_TEXTUREACCESS_TARGET,
                SCREENWIDTH as c_int * 5,
                SCREENHEIGHT as c_int * 6,
            );

            if grabmouse {
                SDL_SetRelativeMouseMode(1);
            }

            Ok(video)
        }
    }

    /// `I_StartTic`: collects everything SDL has queued since the last
    /// tic and passes it on as DOOM events.
    fn start_tic(&mut self, doom: &mut Doom) {
        let mut sdlevent = SdlEvent([0; 56]);
        let mut mousedx = 0i32;
        let mut mousedy = 0i32;
        let mut mousechanged = false;

        // SAFETY: SDL_PollEvent fills the 56 bytes of an SDL_Event.
        while unsafe { SDL_PollEvent(&mut sdlevent) } != 0 {
            match sdlevent.kind() {
                SDL_QUIT => doom.quit = true,
                SDL_KEYDOWN => {
                    // The game tracks held keys itself.
                    if sdlevent.key_repeat() {
                        continue;
                    }
                    let key = xlatekey(sdlevent.key_sym());
                    if key != 0 {
                        doom.post_event(Event::KeyDown(key));
                    }
                }
                SDL_KEYUP => {
                    let key = xlatekey(sdlevent.key_sym());
                    if key != 0 {
                        doom.post_event(Event::KeyUp(key));
                    }
                }
                SDL_MOUSEBUTTONDOWN => {
                    self.mousebuttonstate |= mouse_button_bit(sdlevent.button());
                    mousechanged = true;
                }
                SDL_MOUSEBUTTONUP => {
                    self.mousebuttonstate &= !mouse_button_bit(sdlevent.button());
                    mousechanged = true;
                }
                SDL_MOUSEMOTION => {
                    let (x, y) = sdlevent.motion();
                    mousedx = mousedx.wrapping_add(x);
                    mousedy = mousedy.wrapping_add(y);
                    mousechanged = true;
                }
                _ => {}
            }
        }

        // The game keeps only the latest mouse event of a tic, so all
        // motion since the last tic goes out as one event.
        if mousechanged && self.mouseactive {
            doom.post_event(Event::Mouse {
                buttons: self.mousebuttonstate,
                x: mousedx.wrapping_shl(2),
                y: mousedy.wrapping_neg().wrapping_shl(2),
            });
        }
    }

    /// `I_FinishUpdate`
    fn finish_update(&mut self, doom: &Doom) -> Result<(), String> {
        // The game draws with a palette; the window wants real colors.
        let mut palette32 = [0u32; 256];
        for (color, &[r, g, b]) in palette32.iter_mut().zip(&doom.colors) {
            *color = 0xff00_0000 | (r as u32) << 16 | (g as u32) << 8 | b as u32;
        }
        for (pixel, &index) in self.framepixels.iter_mut().zip(&doom.screen) {
            *pixel = palette32[index as usize];
        }

        // SAFETY: the pixels are 320 by 200 of four bytes, as the
        // texture was made; the pointers were checked when made.
        unsafe {
            if SDL_UpdateTexture(
                self.frametexture,
                null(),
                self.framepixels.as_ptr().cast(),
                (SCREENWIDTH * 4) as c_int,
            ) < 0
            {
                return Err(sdl_error("Could not update the frame"));
            }

            SDL_SetRenderDrawColor(self.renderer, 0, 0, 0, 255);
            SDL_RenderClear(self.renderer);

            if !self.scaledtexture.is_null()
                && SDL_SetRenderTarget(self.renderer, self.scaledtexture) == 0
            {
                SDL_RenderCopy(self.renderer, self.frametexture, null(), null());
                SDL_SetRenderTarget(self.renderer, null_mut());
                SDL_RenderCopy(self.renderer, self.scaledtexture, null(), null());
            } else {
                SDL_RenderCopy(self.renderer, self.frametexture, null(), null());
            }

            SDL_RenderPresent(self.renderer);
        }
        Ok(())
    }
}

impl Drop for Video {
    /// `I_ShutdownGraphics`
    fn drop(&mut self) {
        // SAFETY: SDL is started; each of these was made by it, if it
        // is there, and is destroyed once.
        unsafe {
            SDL_SetRelativeMouseMode(0);
            for texture in [self.scaledtexture, self.frametexture] {
                if !texture.is_null() {
                    SDL_DestroyTexture(texture);
                }
            }
            if !self.renderer.is_null() {
                SDL_DestroyRenderer(self.renderer);
            }
            if !self.window.is_null() {
                SDL_DestroyWindow(self.window);
            }
            SDL_Quit();
        }
    }
}

/// `I_GetTime`: returns time in 1/35 second tics.
fn get_time() -> i32 {
    // SAFETY: SDL is started.
    let ms = unsafe { SDL_GetTicks() } as u64;
    (ms * 35 / 1000) as i32
}

/// The WAD file to play, as `IdentifyVersion` looks for one.
fn find_iwad(options: &Options) -> Result<PathBuf, String> {
    if let Some(file) = &options.iwad {
        return Ok(file.clone());
    }
    let dir = std::env::var_os("DOOMWADDIR").unwrap_or_else(|| ".".into());
    let dir = Path::new(&dir);
    ["doom2.wad", "doomu.wad", "doom.wad", "doom1.wad"]
        .iter()
        .map(|name| dir.join(name))
        .find(|file| file.exists())
        .ok_or(format!(
            "no WAD file in {}; name one with -iwad or set DOOMWADDIR",
            dir.display()
        ))
}

/// Which game a WAD file holds, by the maps in it.
fn game_mode(wad: &Wad) -> GameMode {
    if wad.check_num_for_name("MAP01").is_some() {
        GameMode::Commercial
    } else if wad.check_num_for_name("E4M1").is_some() {
        GameMode::Retail
    } else if wad.check_num_for_name("E2M1").is_some() {
        GameMode::Registered
    } else {
        GameMode::Shareware
    }
}

/// `M_LoadDefaults`: a file that is not there gives the settings to
/// begin with. One that can not be read does too, but is then not to be
/// written over, so that is an error.
fn load_settings(file: Option<&Path>) -> Result<Settings, String> {
    let Some(file) = file else {
        return Ok(Settings::default());
    };
    match std::fs::read(file) {
        Ok(bytes) => Ok(Settings::parse(&bytes)),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(Settings::default()),
        Err(err) => Err(format!("could not read {}: {err}", file.display())),
    }
}

/// What plays the music: the one place that knows which backends there
/// are. Music that can not be played leaves the sounds as they are.
fn open_music(options: &Options) -> Box<dyn MusicBackend> {
    if options.nomusic {
        return Box::new(NullMusic);
    }
    #[cfg(feature = "sdl2-mixer")]
    match sdl_mixer::SdlMixer::open() {
        Ok(mixer) => return Box::new(mixer),
        Err(err) => eprintln!("rustdoom-sdl: no music: {err}"),
    }
    Box::new(NullMusic)
}

/// `I_InitSound` and `S_Init`. Without a device the game goes on in
/// silence, as the original does.
fn open_sound(
    wad: &Wad,
    options: &Options,
    settings: &Settings,
) -> Result<(SoundPlayer, AudioDevice), String> {
    let mixer = Mixer::new(wad, audio::OUTPUTRATE).map_err(|err| err.to_string())?;
    let mixer = Arc::new(Mutex::new(mixer));
    // Before the music: where only one device can be open, the sounds
    // have it.
    let device = AudioDevice::open(mixer.clone())?;
    let music = MusicPlayer::new(open_music(options), settings.number("music_volume"));
    let channels = settings.number("snd_channels") as usize;
    Ok((SoundPlayer::new(mixer, channels, music), device))
}

/// Starts and stops the sounds and the music of the last tics.
fn play_sounds(sound: &mut Option<(SoundPlayer, AudioDevice)>, doom: &Doom) {
    if let Some((player, _)) = sound {
        if let Err(err) = player.tick(doom) {
            eprintln!("rustdoom-sdl: {err}");
        }
    }
}

/// `TryRunTics` for a network game: waits until the commands of the
/// others are there.
fn net_tics(
    net: &mut Running,
    doom: &mut Doom,
    video: &mut Video,
    sound: &mut Option<(SoundPlayer, AudioDevice)>,
) -> Result<(), String> {
    loop {
        // Once for each command, which takes one movement of the mouse.
        let time = get_time() - net.began;
        let command = Some(time / net.table.ticdup);
        if net.polled != command {
            net.polled = command;
            video.start_tic(doom);
        }
        let run = doom
            .net_tics(&mut net.game, time)
            .map_err(|err| err.to_string())?;
        play_sounds(sound, doom);
        if run || doom.quit {
            return Ok(());
        }
        // SAFETY: SDL is started.
        unsafe { SDL_Delay(1) };
    }
}

/// What the menus want of the network, and the tics of a game that was
/// started there. Returns whether there is one. What goes wrong ends
/// that game, not the program.
fn session_tics(
    session: &mut Session,
    doom: &mut Doom,
    video: &mut Video,
    sound: &mut Option<(SoundPlayer, AudioDevice)>,
) -> bool {
    // SAFETY: SDL is started.
    if session.turn(doom, unsafe { SDL_GetTicks() }) {
        play_sounds(sound, doom);
    }
    let Some(running) = session.running() else {
        return false;
    };
    if let Err(err) = net_tics(running, doom, video, sound) {
        session.end(doom, Some(&err));
        play_sounds(sound, doom);
    }
    true
}

fn run() -> Result<(), String> {
    let options = Options::parse(std::env::args().skip(1))?;
    let mut wad = Wad::new();
    let iwad = find_iwad(&options)?;
    wad.add_file(&iwad).map_err(|err| err.to_string())?;
    let mode = game_mode(&wad);
    if !options.files.is_empty() {
        let pictures = RenderData::new(&wad).map_err(|err| err.to_string())?;
        for file in &options.files {
            add_maps(&mut wad, &pictures, mode, file).map_err(|err| err.to_string())?;
        }
    }

    let file = options.settings_file(|name| std::env::var_os(name));
    let mut settings = load_settings(file.as_deref())?;

    let mut doom = Doom::new(&wad, mode).map_err(|err| err.to_string())?;
    doom.apply_settings(&settings)
        .map_err(|err| err.to_string())?;
    doom.menu.devparm = options.devparm;
    let skill = match options.skill.unwrap_or(3) {
        1 => Skill::Baby,
        2 => Skill::Easy,
        3 => Skill::Medium,
        4 => Skill::Hard,
        5 => Skill::Nightmare,
        _ => return Err("-skill takes 1 to 5".to_string()),
    };
    let (episode, map) = options.warp.unwrap_or((1, 1));
    let mut net = None;
    if let Some(demo) = &options.playdemo {
        doom.play_demo(demo).map_err(|err| err.to_string())?;
    } else if let Some(net_options) = &options.net {
        let start = NetStart {
            skill,
            episode,
            map,
            deathmatch: net_options.deathmatch,
            nomonsters: net_options.nomonsters,
            respawn: net_options.respawn,
        };
        let opened = net.insert(net::open(net_options, start)?);
        doom.start_net_game(&opened.table, &opened.start)
            .map_err(|err| err.to_string())?;
    } else if options.skill.is_some() || options.warp.is_some() {
        doom.start_game(skill, episode, map);
    }

    // The menus for it are there unless the command line has said what
    // is played with whom.
    let mut session = None;
    let mut net_settings = NetSettings::default();
    let net_file = file.as_deref().map(NetSettings::file);
    if options.net.is_none() && options.playdemo.is_none() {
        doom.menu.offer_multiplayer(&wad);
        if let Some(file) = &net_file {
            // One that can not be read is no reason not to play.
            net_settings = NetSettings::load(file).unwrap_or_else(|err| {
                eprintln!("rustdoom-sdl: could not read {}: {err}", file.display());
                NetSettings::default()
            });
        }
        doom.menu.apply_net_settings(&net_settings);
        net_settings = doom.menu.net_settings();
        let name = iwad.file_name().unwrap_or_default().to_string_lossy();
        let id = WadId::new(&wad, &name);
        session = Some(Session::new(id, Places::default()));
    }

    let mut video = Video::new(
        options.multiply.unwrap_or(3),
        options.fullscreen,
        settings.number("use_mouse") != 0 && !options.nomouse,
    )?;
    // After the window, so that it is closed before SDL is stopped.
    let mut sound = if options.nosound {
        None
    } else {
        open_sound(&wad, &options, &settings)
            .inspect_err(|err| eprintln!("rustdoom-sdl: no sound: {err}"))
            .ok()
    };

    // The music of the level a network game has started in.
    play_sounds(&mut sound, &doom);

    // D_DoomLoop, with TryRunTics for a game on one computer: run the
    // tics that the clock says are due, then draw a frame.
    let mut oldentertics = get_time();
    let mut frames = 0;
    'game: while !doom.quit {
        let mut counts = 0;
        let mut playing = net.is_some();
        if let Some(net) = net.as_mut() {
            net_tics(net, &mut doom, &mut video, &mut sound)?;
        }
        if let Some(session) = session.as_mut() {
            playing = session_tics(session, &mut doom, &mut video, &mut sound);
        }
        if playing {
            oldentertics = get_time();
        }
        while !playing {
            let entertic = get_time();
            counts = entertic - oldentertics;
            oldentertics = entertic;
            if counts >= 1 {
                break;
            }
            // SAFETY: SDL is started.
            unsafe { SDL_Delay(1) };
        }
        // After a long halt the game does not try to catch up.
        for _ in 0..counts.min(35) {
            video.start_tic(&mut doom);
            doom.tick().map_err(|err| err.to_string())?;
            play_sounds(&mut sound, &doom);
            if doom.quit {
                // I_WaitVBL (105), to let the sound of quitting be heard
                if sound.is_some() && doom.game.quit && options.playdemo.is_none() {
                    // SAFETY: SDL is started.
                    unsafe { SDL_Delay(1500) };
                }
                break 'game;
            }
        }

        // move positional sounds
        if let Some((player, _)) = sound.as_mut() {
            player.update(&doom);
        }

        // Update display, next frame, with current state.
        doom.display().map_err(|err| err.to_string())?;
        if doom.wiping() {
            // wipe update
            let mut wipestart = get_time() - 1;
            while doom.wiping() {
                let mut nowtime;
                loop {
                    nowtime = get_time();
                    if nowtime - wipestart > 0 {
                        break;
                    }
                    // SAFETY: SDL is started.
                    unsafe { SDL_Delay(1) };
                }
                doom.wipe(nowtime - wipestart)
                    .map_err(|err| err.to_string())?;
                wipestart = nowtime;
                video.finish_update(&doom)?; // page flip or blit buffer
            }
            // The game stood still for the melt.
            oldentertics = get_time();
        } else {
            video.finish_update(&doom)?;
        }

        frames += 1;
        if options.frames.is_some_and(|count| frames >= count) {
            break;
        }
    }

    // I_Quit: M_SaveDefaults
    if let Some(file) = file {
        doom.store_settings(&mut settings);
        if let Err(err) = write_file(&file, &settings.to_bytes()) {
            eprintln!("rustdoom-sdl: could not write {}: {err}", file.display());
        }
    }
    let typed = doom.menu.net_settings();
    if let Some(file) = net_file.filter(|_| session.is_some() && typed != net_settings) {
        if let Err(err) = typed.store(&file) {
            eprintln!("rustdoom-sdl: could not write {}: {err}", file.display());
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("rustdoom-sdl: {err}");
            ExitCode::FAILURE
        }
    }
}
