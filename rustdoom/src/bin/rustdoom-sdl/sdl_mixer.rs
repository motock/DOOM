//! Plays the music through SDL2_mixer, after `i_music.c`. This is one
//! [`MusicBackend`]; it has a device of its own, so that it and the
//! sound effects know nothing of each other.

use std::ffi::{c_char, c_int, c_void, CStr};
use std::ptr::{null, null_mut};

use rustdoom::music::mus::mus_to_midi;
use rustdoom::music::{MusicBackend, Song};

const OUTPUTRATE: c_int = 44100;
const SAMPLECOUNT: c_int = 1024;

/// `AUDIO_S16SYS`: signed 16 bit samples in the machine's own order.
const AUDIO_S16SYS: u16 = if cfg!(target_endian = "big") {
    0x9010
} else {
    0x8010
};
const MIX_MAX_VOLUME: i32 = 128;

#[link(name = "SDL2")]
extern "C" {
    fn SDL_RWFromConstMem(mem: *const c_void, size: c_int) -> *mut c_void;
    // `Mix_GetError` is a macro for this.
    fn SDL_GetError() -> *const c_char;
}

#[link(name = "SDL2_mixer")]
extern "C" {
    fn Mix_OpenAudioDevice(
        frequency: c_int,
        format: u16,
        channels: c_int,
        chunksize: c_int,
        device: *const c_char,
        allowed_changes: c_int,
    ) -> c_int;
    fn Mix_CloseAudio();
    fn Mix_LoadMUS_RW(src: *mut c_void, freesrc: c_int) -> *mut c_void;
    fn Mix_FreeMusic(music: *mut c_void);
    fn Mix_PlayMusic(music: *mut c_void, loops: c_int) -> c_int;
    fn Mix_HaltMusic() -> c_int;
    fn Mix_PauseMusic();
    fn Mix_ResumeMusic();
    fn Mix_VolumeMusic(volume: c_int) -> c_int;
}

fn mix_error() -> String {
    // SAFETY: SDL_GetError gives a string that ends with a 0 and stays
    // until the next call of SDL on this thread.
    unsafe { CStr::from_ptr(SDL_GetError()) }
        .to_string_lossy()
        .into_owned()
}

/// SDL2_mixer, started until it is dropped.
pub struct SdlMixer {
    /// The one registered song, or null.
    song: *mut c_void,
    /// The MIDI file the song is read from as it plays.
    songdata: Vec<u8>,
}

impl SdlMixer {
    /// `I_InitMusic`
    pub fn open() -> Result<SdlMixer, String> {
        // SAFETY: as declared in SDL_mixer.h; no device is named.
        // This starts SDL's audio if it has to.
        let opened =
            unsafe { Mix_OpenAudioDevice(OUTPUTRATE, AUDIO_S16SYS, 2, SAMPLECOUNT, null(), 0) };
        if opened < 0 {
            return Err(mix_error());
        }
        Ok(SdlMixer {
            song: null_mut(),
            songdata: Vec::new(),
        })
    }
}

impl MusicBackend for SdlMixer {
    fn play(&mut self, song: Song, looping: bool) -> Result<(), String> {
        self.stop();
        self.songdata = if song.data.starts_with(b"MThd") {
            song.data.to_vec()
        } else {
            mus_to_midi(song.data)?
        };
        let length = c_int::try_from(self.songdata.len()).map_err(|err| err.to_string())?;
        // SAFETY: songdata is not touched until `stop` has freed the
        // song that reads from it. Mix_LoadMUS_RW frees the reader, also
        // when it fails.
        unsafe {
            let rw = SDL_RWFromConstMem(self.songdata.as_ptr().cast(), length);
            if rw.is_null() {
                return Err(mix_error());
            }
            self.song = Mix_LoadMUS_RW(rw, 1);
            if self.song.is_null() {
                return Err(mix_error());
            }
            if Mix_PlayMusic(self.song, if looping { -1 } else { 1 }) < 0 {
                let err = mix_error();
                self.stop();
                return Err(err);
            }
        }
        Ok(())
    }

    fn stop(&mut self) {
        // SAFETY: the song was made by Mix_LoadMUS_RW and is freed once.
        unsafe {
            Mix_HaltMusic();
            if !self.song.is_null() {
                Mix_FreeMusic(self.song);
                self.song = null_mut();
            }
        }
    }

    fn pause(&mut self) {
        // SAFETY: the mixer is open.
        unsafe { Mix_PauseMusic() };
    }

    fn resume(&mut self) {
        // SAFETY: the mixer is open.
        unsafe { Mix_ResumeMusic() };
    }

    fn set_volume(&mut self, volume: i32) {
        // SAFETY: the mixer is open. The game's range is 0..15.
        unsafe { Mix_VolumeMusic(volume.clamp(0, 15) * MIX_MAX_VOLUME / 15) };
    }
}

impl Drop for SdlMixer {
    /// `I_ShutdownMusic`
    fn drop(&mut self) {
        self.stop();
        // SAFETY: opened once and closed once.
        unsafe { Mix_CloseAudio() };
    }
}
