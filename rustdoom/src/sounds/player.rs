//! Takes what the game starts to where it is heard: the sounds to the
//! channels and the mixer, the music to its backend. The program
//! around the game calls [`SoundPlayer::tick`] after each tic and
//! [`SoundPlayer::update`] before each frame, and has its audio device
//! take the samples from the same mixer.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::channels::Channels;
use super::mixer::Mixer;
use crate::doom::Doom;
use crate::music::MusicPlayer;

/// The mixer as it is shared with the thread of an audio device.
pub type SharedMixer = Arc<Mutex<Mixer>>;

/// The mixer, also after a thread that held it has panicked: what it
/// holds is sound at any time.
pub fn lock(mixer: &Mutex<Mixer>) -> MutexGuard<'_, Mixer> {
    mixer.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct SoundPlayer {
    channels: Channels,
    mixer: SharedMixer,
    music: MusicPlayer,
}

impl SoundPlayer {
    /// `S_Init`: `channels` is the setting `snd_channels`.
    pub fn new(mixer: SharedMixer, channels: usize, music: MusicPlayer) -> SoundPlayer {
        SoundPlayer {
            channels: Channels::new(channels),
            mixer,
            music,
        }
    }

    /// Starts and stops what the game did in its last tic. An error
    /// says why a piece of music can not be heard; everything else has
    /// been done.
    pub fn tick(&mut self, doom: &Doom) -> Result<(), String> {
        let mut result = Ok(());
        let mut mixer = lock(&self.mixer);
        // The game has counted its tics on already.
        let gametic = doom.game.gametic - 1;
        for event in &doom.game.sounds {
            self.channels.event(event, &mut mixer, gametic);
            let music = self.music.event(event, doom.wad);
            result = result.and(music);
        }
        result
    }

    /// `S_UpdateSounds`: move positional sounds.
    pub fn update(&mut self, doom: &Doom) {
        let volume = doom.menu.sfx_volume;
        let world = doom.game.world.as_ref();
        self.channels.update(world, volume, &mut lock(&self.mixer));
    }
}
