//! Where the level starts and stops its sounds, after the first half
//! of `S_StartSoundAtVolume` in `s_sound.c`: how loud a sound is and
//! from which side it comes are worked out at once, since things move
//! on, and its pitch is taken from the random numbers at once, since
//! others take from them too. What is left, finding a channel and
//! playing the sound, is for whoever takes [`World::sounds`].

use super::thinker::ThinkerId;
use super::World;
use crate::angle::ANGLETOFINESHIFT;
use crate::fixed::{Fixed, FRACBITS};
use crate::info::{SFX_ITEMUP, SFX_SAWHIT, SFX_SAWUP, SFX_TINK};
use crate::random::Random;
use crate::render::point_to_angle2;
use crate::sounds::S_SFX;
use crate::tables_data::FINESINE;

// when to clip out sounds
// Does not fit the large outdoor areas.
pub const S_CLIPPING_DIST: i32 = 1200 * 0x10000;

// Distance tp origin when sounds should be maxed out.
// This should relate to movement clipping resolution
// (see BLOCKMAP handling).
// Originally: (200*0x10000).
pub const S_CLOSE_DIST: i32 = 160 * 0x10000;

pub const S_ATTENUATOR: i32 = (S_CLIPPING_DIST - S_CLOSE_DIST) >> FRACBITS;

pub const NORM_PITCH: i32 = 128;
pub const NORM_SEP: i32 = 128;

const S_STEREO_SWING: i32 = 96 * 0x10000;

/// What a sound comes from: nothing in the level, a thing, or the
/// middle of a sector (its `soundorg`).
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum Origin {
    #[default]
    None,
    Mobj(ThinkerId),
    Sector(usize),
    /// A button springing back, by its place in the list of buttons.
    /// The original means the middle of the button's sector, but
    /// hands over the address of the pointer to it, so that what is
    /// read as the place is the memory after it: the time left of
    /// the next button in the list, and nothing. The sound comes
    /// from about the zero point of the map.
    Button(usize),
}

/// A sound started or stopped.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum SoundEvent {
    /// A sound to be played, which is heard: the number of the sound,
    /// how loud (up to the volume set), from where (0 left, 255 right)
    /// and how high (128 as recorded).
    Start {
        origin: Origin,
        sfx: usize,
        volume: i32,
        sep: i32,
        pitch: i32,
    },
    /// `S_StopSound`: what this was playing is cut off.
    Stop { origin: Origin },
    /// The first part of `S_Start`, at the start of a level: kill all
    /// playing sounds (trust me - a good idea).
    StopAll,
    /// `S_ChangeMusic`: a piece of music, by its number in the table,
    /// to be played once or over and over.
    ChangeMusic { music: usize, looping: bool },
    /// `S_PauseSound`: stop the music, during game PAUSE.
    PauseMusic,
    /// `S_ResumeSound`
    ResumeMusic,
    /// `S_SetMusicVolume`: how loud the music is, 0-15.
    MusicVolume(i32),
}

/// The part of `S_StartSoundAtVolume` for a sound's own settings and
/// its pitch: the volume and pitch to play a sound with, or nothing
/// for a quiet one. `placed` is the volume and pitch that
/// `S_AdjustSoundParams` gave, if the sound has a place, or nothing
/// if it can not be heard from there.
fn vary(
    rng: &mut Random,
    sfx_id: usize,
    snd_sfx_volume: i32,
    placed: impl FnOnce(i32) -> Option<(i32, i32)>,
) -> Option<(i32, i32, i32)> {
    let sfx = &S_SFX[sfx_id];
    let mut volume = snd_sfx_volume;

    // Initialize sound parameters
    let mut pitch = if sfx.link.is_some() {
        volume += sfx.volume;
        if volume < 1 {
            return None;
        }
        if volume > snd_sfx_volume {
            volume = snd_sfx_volume;
        }
        sfx.pitch
    } else {
        NORM_PITCH
    };

    // Check to see if it is audible, and if not, modify the params
    let (volume, sep) = placed(volume)?;

    // hacks to vary the sfx pitches
    if (SFX_SAWUP..=SFX_SAWHIT).contains(&sfx_id) {
        pitch += 8 - (rng.m_random() & 15);
        pitch = pitch.clamp(0, 255);
    } else if sfx_id != SFX_ITEMUP && sfx_id != SFX_TINK {
        pitch += 16 - (rng.m_random() & 31);
        pitch = pitch.clamp(0, 255);
    }
    Some((volume, sep, pitch))
}

/// A sound that comes from nowhere in the level, as those of the menu
/// do: the event to start it, if it is not too quiet to.
pub fn start_plain(rng: &mut Random, sfx: usize, snd_sfx_volume: i32) -> Option<SoundEvent> {
    let (volume, sep, pitch) = vary(rng, sfx, snd_sfx_volume, |volume| Some((volume, NORM_SEP)))?;
    Some(SoundEvent::Start {
        origin: Origin::None,
        sfx,
        volume,
        sep,
        pitch,
    })
}

impl World {
    /// Where a sound's origin is.
    pub fn origin_place(&self, origin: Origin) -> Option<(Fixed, Fixed)> {
        match origin {
            Origin::None => None,
            Origin::Mobj(id) => self.thinkers.get_mobj(id).map(|mobj| (mobj.x, mobj.y)),
            Origin::Sector(sector) => {
                let soundorg = &self.level.sectors[sector].soundorg;
                Some((soundorg.x, soundorg.y))
            }
            Origin::Button(i) => {
                // What lies after the last button is not known here.
                let x = self.buttonlist.get(i + 1).map_or(0, |next| next.btimer);
                Some((Fixed(x), Fixed::ZERO))
            }
        }
    }

    /// `S_AdjustSoundParams`: changes volume and stereo-separation
    /// from the norm of a sound effect to be played. If the sound is
    /// not audible, returns nothing.
    pub fn adjust_sound_params(
        &self,
        listener: ThinkerId,
        source: (Fixed, Fixed),
    ) -> Option<(i32, i32)> {
        let listener = self.thinkers.mobj(listener);
        let snd_sfx_volume = self.snd_sfx_volume;
        let gamemap = self.settings.map;

        // calculate the distance to sound origin
        //  and clip it if necessary
        let adx = listener.x.0.wrapping_sub(source.0 .0).wrapping_abs();
        let ady = listener.y.0.wrapping_sub(source.1 .0).wrapping_abs();

        // From _GG1_ p.428. Appox. eucledian distance fast.
        let mut approx_dist = adx
            .wrapping_add(ady)
            .wrapping_sub((if adx < ady { adx } else { ady }) >> 1);

        if gamemap != 8 && approx_dist > S_CLIPPING_DIST {
            return None;
        }

        // angle of source to listener
        let mut angle = point_to_angle2(listener.x, listener.y, source.0, source.1).0;

        if angle > listener.angle.0 {
            angle = angle.wrapping_sub(listener.angle.0);
        } else {
            angle = angle.wrapping_add(0xffff_ffffu32.wrapping_sub(listener.angle.0));
        }

        let fine = (angle >> ANGLETOFINESHIFT) as usize;

        // stereo separation
        let swing = ((S_STEREO_SWING as i64 * FINESINE[fine] as i64) >> FRACBITS) as i32;
        let sep = 128 - (swing >> FRACBITS);

        // volume calculation
        let vol = if approx_dist < S_CLOSE_DIST {
            snd_sfx_volume
        } else if gamemap == 8 {
            if approx_dist > S_CLIPPING_DIST {
                approx_dist = S_CLIPPING_DIST;
            }
            15 + ((snd_sfx_volume - 15) * ((S_CLIPPING_DIST - approx_dist) >> FRACBITS))
                / S_ATTENUATOR
        } else {
            // distance effect
            (snd_sfx_volume * ((S_CLIPPING_DIST - approx_dist) >> FRACBITS)) / S_ATTENUATOR
        };

        (vol > 0).then_some((vol, sep))
    }

    /// `S_StartSound`: start sound for thing at `origin` using the
    /// number of a sound from the table.
    pub fn start_sound(&mut self, origin: Origin, sfx: usize) {
        if !self.sound_starts {
            return;
        }
        let listener = self.players[self.settings.consoleplayer].mo;
        let place = self.origin_place(origin);
        let mut rng = self.rng;
        let params = vary(&mut rng, sfx, self.snd_sfx_volume, |volume| {
            let (Some(place), Some(listener)) = (place, listener) else {
                return Some((volume, NORM_SEP));
            };
            if origin == Origin::Mobj(listener) {
                return Some((volume, NORM_SEP));
            }
            let heard = self.adjust_sound_params(listener, place);
            let ears = self.thinkers.mobj(listener);
            if place == (ears.x, ears.y) {
                // With the sound where the listener is, it comes from
                // the middle.
                return heard.map(|(volume, _)| (volume, NORM_SEP));
            }
            heard
        });
        self.rng = rng;

        if let Some((volume, sep, pitch)) = params {
            self.sounds.push(SoundEvent::Start {
                origin,
                sfx,
                volume,
                sep,
                pitch,
            });
        }
    }

    /// `S_StartSound` for a thing.
    pub fn mobj_sound(&mut self, mobj: ThinkerId, sfx: usize) {
        self.start_sound(Origin::Mobj(mobj), sfx);
    }

    /// `S_StartSound` for the middle of a sector (its `soundorg`).
    pub fn sector_sound(&mut self, sector: usize, sfx: usize) {
        self.start_sound(Origin::Sector(sector), sfx);
    }

    /// `S_StopSound`: stop sound for thing at `origin`.
    pub fn stop_sound(&mut self, origin: Origin) {
        if self.sound_starts {
            self.sounds.push(SoundEvent::Stop { origin });
        }
    }
}
