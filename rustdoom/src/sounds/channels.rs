//! Which sounds are heard, after the second half of `s_sound.c`: the
//! game has a few channels, which the sounds it starts take from each
//! other, and while a sound plays, its volume and side follow the
//! things on the map. What is to be heard goes to a [`Mixer`].

use crate::play::sound::{Origin, SoundEvent, NORM_PITCH};
use crate::play::World;
use crate::sounds::mixer::Mixer;
use crate::sounds::S_SFX;

/// A sound being played (`channel_t`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Channel {
    /// The number of the sound.
    pub sfx: usize,
    /// origin of sound
    pub origin: Origin,
    /// handle of the sound being played
    pub handle: i32,
}

/// The set of channels available.
#[derive(Clone, Debug)]
pub struct Channels {
    channels: Vec<Option<Channel>>,
}

impl Channels {
    /// `S_Init`, as far as the channels go: `count` is the setting
    /// `snd_channels`.
    pub fn new(count: usize) -> Channels {
        Channels {
            channels: vec![None; count],
        }
    }

    pub fn channels(&self) -> &[Option<Channel>] {
        &self.channels
    }

    /// Takes what the game left in its list of sounds. `gametic` is
    /// the tic they were started in.
    pub fn event(&mut self, event: &SoundEvent, mixer: &mut Mixer, gametic: i32) {
        match *event {
            SoundEvent::Start {
                origin,
                sfx,
                volume,
                sep,
                pitch,
            } => {
                // kill old sound
                self.stop_sound(origin, mixer);
                // try to find a channel
                if let Some(cnum) = self.get_channel(origin, sfx, mixer) {
                    self.channels[cnum] = Some(Channel {
                        sfx,
                        origin,
                        handle: mixer.start(sfx, volume, sep, pitch, gametic),
                    });
                }
            }
            SoundEvent::Stop { origin } => self.stop_sound(origin, mixer),
            SoundEvent::StopAll => {
                for cnum in 0..self.channels.len() {
                    self.stop_channel(cnum, mixer);
                }
            }
            // The rest is music, which is not played in channels.
            _ => {}
        }
    }

    /// `S_StopSound`
    fn stop_sound(&mut self, origin: Origin, mixer: &mut Mixer) {
        let playing = |channel: &Option<Channel>| channel.is_some_and(|c| c.origin == origin);
        if let Some(cnum) = self.channels.iter().position(playing) {
            self.stop_channel(cnum, mixer);
        }
    }

    /// `S_StopChannel`
    fn stop_channel(&mut self, cnum: usize, mixer: &mut Mixer) {
        if let Some(channel) = self.channels[cnum].take() {
            mixer.stop(channel.handle);
        }
    }

    /// `S_getChannel`: an open channel, or one whose sound gives way.
    fn get_channel(&mut self, origin: Origin, sfx: usize, mixer: &mut Mixer) -> Option<usize> {
        // Find an open channel
        let open = self.channels.iter().position(|channel| {
            channel.is_none_or(|c| origin != Origin::None && c.origin == origin)
        });
        // None available: look for lower priority, which is a higher
        // number.
        let cnum = open.or_else(|| {
            let priority = S_SFX[sfx].priority;
            self.channels
                .iter()
                .position(|channel| channel.is_some_and(|c| S_SFX[c.sfx].priority >= priority))
        })?;
        self.stop_channel(cnum, mixer);
        Some(cnum)
    }

    /// `S_UpdateSounds`: moves the sounds along with what they come
    /// from, and frees the channels of those that ended. Without a
    /// level there is nothing that moves.
    pub fn update(&mut self, world: Option<&World>, snd_sfx_volume: i32, mixer: &mut Mixer) {
        for cnum in 0..self.channels.len() {
            let Some(c) = self.channels[cnum] else {
                continue;
            };
            if !mixer.is_playing(c.handle) {
                // if channel is allocated but sound has stopped,
                //  free it
                self.stop_channel(cnum, mixer);
                continue;
            }

            // initialize parameters
            let sfx = &S_SFX[c.sfx];
            let mut pitch = NORM_PITCH;
            if sfx.link.is_some() {
                pitch = sfx.pitch;
                if snd_sfx_volume + sfx.volume < 1 {
                    self.stop_channel(cnum, mixer);
                    continue;
                }
            }

            // check non-local sounds for distance clipping
            //  or modify their params
            let Some(world) = world else { continue };
            let Some(listener) = world.players[world.settings.consoleplayer].mo else {
                continue;
            };
            if c.origin == Origin::None || c.origin == Origin::Mobj(listener) {
                continue;
            }
            let heard = world
                .origin_place(c.origin)
                .and_then(|place| world.adjust_sound_params(listener, place));
            match heard {
                Some((volume, sep)) => mixer.update(c.handle, volume, sep, pitch),
                None => self.stop_channel(cnum, mixer),
            }
        }
    }
}
