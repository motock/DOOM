//! The music, after the music half of `s_sound.c`: which song plays,
//! and whether it is held by a pause. What makes it heard is behind
//! [`MusicBackend`]: the game and everything in this crate know only
//! that, so that another player of music can take the place of the
//! one in use without a change here.

pub mod mus;

use crate::play::sound::SoundEvent;
use crate::sounds::S_MUSIC;
use crate::wad::Wad;

/// A piece of music as it is in the WAD file.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Song<'a> {
    /// The name of its lump, as `D_E1M1`.
    pub name: &'a str,
    /// The bytes of the lump: DOOM's own MUS format, or a MIDI file in
    /// some add-on WADs. They have not been looked at.
    pub data: &'a [u8],
}

/// Something that can play music (the `I_` calls of `i_music.c`).
///
/// At most one song is there at a time. A song that can not be played
/// is an error of `play` and leaves silence; no call may panic for
/// what is in a song.
pub trait MusicBackend {
    /// `I_RegisterSong` and `I_PlaySong`: plays a song from its start,
    /// once or over and over. Whatever played is stopped already.
    fn play(&mut self, song: Song, looping: bool) -> Result<(), String>;
    /// `I_StopSong` and `I_UnRegisterSong`
    fn stop(&mut self);
    /// `I_PauseSong`
    fn pause(&mut self);
    /// `I_ResumeSong`
    fn resume(&mut self);
    /// `I_SetMusicVolume`: 0 (silent) to 15.
    fn set_volume(&mut self, volume: i32);
}

/// Plays nothing.
#[derive(Copy, Clone, Debug, Default)]
pub struct NullMusic;

impl MusicBackend for NullMusic {
    fn play(&mut self, _: Song, _: bool) -> Result<(), String> {
        Ok(())
    }
    fn stop(&mut self) {}
    fn pause(&mut self) {}
    fn resume(&mut self) {}
    fn set_volume(&mut self, _: i32) {}
}

/// Takes the game's wishes for music to a backend.
pub struct MusicPlayer {
    backend: Box<dyn MusicBackend>,
    /// music currently being played (`mus_playing`)
    playing: Option<usize>,
    /// whether songs are mus_paused
    paused: bool,
}

impl MusicPlayer {
    pub fn new(mut backend: Box<dyn MusicBackend>, volume: i32) -> MusicPlayer {
        backend.set_volume(volume);
        MusicPlayer {
            backend,
            playing: None,
            paused: false,
        }
    }

    /// Takes what the game left in its list of sounds. An error says
    /// why a song can not be heard; the game goes on without it.
    pub fn event(&mut self, event: &SoundEvent, wad: &Wad) -> Result<(), String> {
        match *event {
            SoundEvent::ChangeMusic { music, looping } => self.change(music, looping, wad)?,
            SoundEvent::PauseMusic => {
                if self.playing.is_some() && !self.paused {
                    self.backend.pause();
                    self.paused = true;
                }
            }
            SoundEvent::ResumeMusic => {
                if self.playing.is_some() && self.paused {
                    self.backend.resume();
                    self.paused = false;
                }
            }
            SoundEvent::MusicVolume(volume) => self.backend.set_volume(volume),
            // `S_Start` also forgets a pause.
            SoundEvent::StopAll => self.paused = false,
            SoundEvent::Start { .. } | SoundEvent::Stop { .. } => {}
        }
        Ok(())
    }

    /// `S_ChangeMusic`
    fn change(&mut self, music: usize, looping: bool, wad: &Wad) -> Result<(), String> {
        if self.playing == Some(music) {
            return Ok(());
        }

        // shutdown old music
        self.stop();

        // load & register it, and play it
        self.playing = Some(music);
        let name = format!("D_{}", S_MUSIC[music].to_uppercase());
        let data = wad.lump_by_name(&name).map_err(|err| err.to_string())?;
        self.backend
            .play(Song { name: &name, data }, looping)
            .map_err(|err| format!("{name}: {err}"))
    }

    /// `S_StopMusic`. As in the original, a pause is not forgotten.
    pub fn stop(&mut self) {
        if self.playing.take().is_some() {
            if self.paused {
                self.backend.resume();
            }
            self.backend.stop();
        }
    }
}
