//! The audio device, after `I_InitSound` and `I_ShutdownSound` of
//! `i_sound.c`. SDL runs [`callback`] on a thread of its own whenever
//! it wants more samples; all it touches is the mixer, and that under
//! its lock.

use std::ffi::{c_char, c_int, c_void};
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex};

use rustdoom::sounds::mixer::{Mixer, SAMPLERATE};
use rustdoom::sounds::player::{lock, SharedMixer};

use crate::sdl_error;

/// What is asked of the device. SDL converts for it if it has to, so
/// the output is always signed 16 bit stereo.
pub const OUTPUTRATE: u32 = SAMPLERATE;
const SAMPLECOUNT: u16 = 512;

const SDL_INIT_AUDIO: u32 = 0x10;
/// `AUDIO_S16SYS`: signed 16 bit samples in the machine's own order.
const AUDIO_S16SYS: u16 = if cfg!(target_endian = "big") {
    0x9010
} else {
    0x8010
};

type SdlAudioCallback = extern "C" fn(userdata: *mut c_void, stream: *mut u8, len: c_int);

/// `SDL_AudioSpec`
#[repr(C)]
struct SdlAudioSpec {
    freq: c_int,
    format: u16,
    channels: u8,
    silence: u8,
    samples: u16,
    padding: u16,
    size: u32,
    callback: Option<SdlAudioCallback>,
    userdata: *mut c_void,
}

#[link(name = "SDL2")]
extern "C" {
    fn SDL_InitSubSystem(flags: u32) -> c_int;
    fn SDL_QuitSubSystem(flags: u32);
    fn SDL_OpenAudioDevice(
        device: *const c_char,
        iscapture: c_int,
        desired: *const SdlAudioSpec,
        obtained: *mut SdlAudioSpec,
        allowed_changes: c_int,
    ) -> u32;
    fn SDL_PauseAudioDevice(dev: u32, pause_on: c_int);
    fn SDL_CloseAudioDevice(dev: u32);
}

/// `I_AudioCallback`
extern "C" fn callback(userdata: *mut c_void, stream: *mut u8, len: c_int) {
    // SAFETY: userdata is the mixer that the `AudioDevice` holds until
    // the device is closed, and closing waits for this to return. SDL
    // gives len bytes, aligned for the 16 bit samples asked for, to
    // this call alone; they are zeros or noise, and any bytes make an
    // i16.
    let (mixer, buffer) = unsafe {
        (
            &*userdata.cast::<Mutex<Mixer>>(),
            std::slice::from_raw_parts_mut(stream.cast::<i16>(), len as usize / 2),
        )
    };
    buffer.fill(0);
    lock(mixer).mix(buffer);
}

/// An audio device that plays what is in a mixer until it is dropped.
pub struct AudioDevice {
    id: u32,
    /// Keeps alive what the callback has a pointer to.
    _mixer: SharedMixer,
}

impl AudioDevice {
    /// `I_InitSound`
    pub fn open(mixer: SharedMixer) -> Result<AudioDevice, String> {
        let wanted = SdlAudioSpec {
            freq: OUTPUTRATE as c_int,
            format: AUDIO_S16SYS,
            channels: 2,
            silence: 0,
            samples: SAMPLECOUNT,
            padding: 0,
            size: 0,
            callback: Some(callback),
            userdata: Arc::as_ptr(&mixer).cast_mut().cast(),
        };
        // SAFETY: the spec is laid out as in SDL_audio.h and lives
        // through the call; its userdata outlives the device (see
        // `callback`).
        unsafe {
            if SDL_InitSubSystem(SDL_INIT_AUDIO) < 0 {
                return Err(sdl_error("SDL audio did not start"));
            }
            // No changes allowed: SDL converts for the device.
            let id = SDL_OpenAudioDevice(null(), 0, &wanted, null_mut(), 0);
            if id == 0 {
                let err = sdl_error("could not open a device");
                SDL_QuitSubSystem(SDL_INIT_AUDIO);
                return Err(err);
            }
            SDL_PauseAudioDevice(id, 0);
            Ok(AudioDevice { id, _mixer: mixer })
        }
    }
}

impl Drop for AudioDevice {
    /// `I_ShutdownSound`
    fn drop(&mut self) {
        // SAFETY: opened once and closed once. Closing waits for a
        // callback that runs, and none comes after.
        unsafe {
            SDL_CloseAudioDevice(self.id);
            SDL_QuitSubSystem(SDL_INIT_AUDIO);
        }
    }
}
