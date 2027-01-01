//! Mixes the sound effects, after `i_sound.c` of the C game in this
//! repository: the samples of the WAD file are played at the pitch and
//! the volume asked for and added up. Nothing here knows of an audio
//! device; whoever has one calls [`Mixer::mix`] when it wants more.

use std::sync::Arc;

use crate::info::{NUMSFX, SFX_PISTOL, SFX_SAWFUL, SFX_SAWHIT, SFX_SAWIDL, SFX_SAWUP, SFX_STNMOV};
use crate::sounds::S_SFX;
use crate::wad::{Wad, WadError};

/// The number of internal mixing channels.
const NUM_CHANNELS: usize = 8;
/// The samplerate of the sound effects in the WAD.
pub const SAMPLERATE: u32 = 11025;

/// The game passes volumes of 0..15.
/// The lookup tables of the original cover 0..127.
const VOLUME_SCALE: i32 = 4;

/// Bytes before the samples in a sound lump:
///  format, samplerate, sample count.
const SFX_HEADERSIZE: usize = 8;

/// The samples of a sound effect, unsigned, and their rate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sfx {
    pub samples: Arc<[u8]>,
    pub rate: u32,
}

impl Sfx {
    /// The part of `I_LoadSfx` that reads the lump: little endian, a
    /// 16 bit samplerate, then a 32 bit sample count.
    pub fn parse(lump: &[u8]) -> Sfx {
        if lump.len() <= SFX_HEADERSIZE {
            return Sfx {
                samples: Arc::from([]),
                rate: SAMPLERATE,
            };
        }
        let rate = match u16::from_le_bytes([lump[2], lump[3]]) {
            0 => SAMPLERATE,
            rate => rate as u32,
        };
        let size = lump.len() - SFX_HEADERSIZE;
        let count = i32::from_le_bytes([lump[4], lump[5], lump[6], lump[7]]);
        let count = match usize::try_from(count) {
            Ok(count) if count != 0 && count <= size => count,
            _ => size,
        };
        Sfx {
            samples: Arc::from(&lump[SFX_HEADERSIZE..SFX_HEADERSIZE + count]),
            rate,
        }
    }
}

/// One playing sound (`mixchannel_t`).
#[derive(Clone, Debug)]
struct Channel {
    samples: Arc<[u8]>,
    /// Current position in the samples.
    position: usize,
    /// Advance per output sample, in 16.16 fixed point,
    step: u32,
    ///  and the fraction left over from the last step.
    stepremainder: u32,
    leftvol: i32,
    rightvol: i32,
    /// gametic that the channel started playing, used to determine
    /// oldest, which automatically has lowest priority.
    start: i32,
    /// Given out by `start`, used to stop or modify the sound.
    handle: i32,
    /// SFX id of the playing sound effect.
    /// Used to catch duplicates (like chainsaw).
    id: usize,
}

/// What a channel is doing, for a test or a debugger to look at.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Playing {
    pub id: usize,
    pub handle: i32,
    pub leftvol: i32,
    pub rightvol: i32,
    pub step: u32,
    /// Samples left.
    pub left: usize,
    pub start: i32,
}

/// The sound effects of the WAD and the eight channels that play them.
pub struct Mixer {
    /// The sounds by their numbers, `NUMSFX` of them.
    sfx: Vec<Sfx>,
    /// Pitch to stepping lookup.
    steptable: [u32; 256],
    outputrate: u32,
    channels: [Option<Channel>; NUM_CHANNELS],
    handlenums: i32,
}

/// The entry of `vol_lookup` for a volume of 0..127: also turns an
/// unsigned sample into a signed one.
fn scaled(volume: i32, sample: u8) -> i32 {
    volume * (sample as i32 - 128) * 256 / 127
}

/// `I_SetChannelVolume`: the left and right volume, 0..127, for a
/// volume of 0..15 and a separation of 0..255.
fn channel_volume(volume: i32, separation: i32) -> (i32, i32) {
    // The arithmetic wraps like the ints of the C game, so that a
    // volume or separation out of range gives what C gives, not a panic.
    let volume = volume.wrapping_mul(VOLUME_SCALE);

    // Separation, that is, orientation/stereo.
    //  range is: 1 - 256
    let separation = separation.wrapping_add(1);

    // Per left/right channel.
    //  x^2 seperation,
    //  adjust volume properly.
    let side = |separation: i32| {
        volume.wrapping_sub(volume.wrapping_mul(separation).wrapping_mul(separation) >> 16)
    };
    let left = side(separation);
    let right = side(separation.wrapping_sub(257));

    // Sanity check, clamp volume.
    (left.clamp(0, 127), right.clamp(0, 127))
}

impl Mixer {
    /// `I_SetChannels` and the loading part of `I_InitSound`, for a
    /// device that takes `outputrate` samples a second.
    ///
    /// # Panics
    ///
    /// If `outputrate` is 0: there is no step for a sound at that rate.
    pub fn new(wad: &Wad, outputrate: u32) -> Result<Mixer, WadError> {
        let mut sfx: Vec<Sfx> = Vec::with_capacity(NUMSFX);
        for (i, info) in S_SFX.iter().enumerate() {
            sfx.push(match info.link {
                _ if i == 0 => Sfx::parse(&[]),
                // Alias? Example is the chaingun sound linked to pistol.
                Some(link) => sfx[link].clone(),
                // Sounds from DOOM II are requested even with DOOM
                // shareware. Use a default sound for replacement.
                None => {
                    let lump = wad
                        .lump_by_name(&format!("DS{}", info.name.to_uppercase()))
                        .or_else(|_| wad.lump_by_name("DSPISTOL"))?;
                    Sfx::parse(lump)
                }
            });
        }
        Ok(Mixer::with_sounds(sfx, outputrate))
    }

    fn with_sounds(sfx: Vec<Sfx>, outputrate: u32) -> Mixer {
        assert!(outputrate > 0, "a mixer needs an output rate above 0");
        // This table provides step widths for pitch parameters.
        let steptable = std::array::from_fn(|pitch| {
            (2f64.powf((pitch as f64 - 128.0) / 64.0) * 65536.0) as u32
        });
        Mixer {
            sfx,
            steptable,
            outputrate,
            channels: Default::default(),
            handlenums: 0,
        }
    }

    /// `I_StepForPitch`: the stepping for a sound effect at a given
    /// pitch (128 is unchanged), allowing for the rate the effect was
    /// recorded at.
    fn step_for_pitch(&self, id: usize, pitch: i32) -> u32 {
        let step = self.steptable[pitch.clamp(0, 255) as usize] as u64;
        (step * self.sfx[id].rate as u64 / self.outputrate as u64) as u32
    }

    fn channel(&mut self, handle: i32) -> Option<&mut Channel> {
        self.channels
            .iter_mut()
            .flatten()
            .find(|channel| channel.handle == handle)
    }

    /// `I_StartSound` with `addsfx`: adds a sound to the ones playing.
    /// Returns a handle for the other calls, 0 for a sound that has no
    /// samples.
    pub fn start(&mut self, id: usize, volume: i32, sep: i32, pitch: i32, gametic: i32) -> i32 {
        if self.sfx.get(id).is_none_or(|sfx| sfx.samples.is_empty()) {
            return 0;
        }

        // Chainsaw troubles.
        // Play these sound effects only one at a time.
        if matches!(
            id,
            SFX_SAWUP | SFX_SAWIDL | SFX_SAWFUL | SFX_SAWHIT | SFX_STNMOV | SFX_PISTOL
        ) {
            let same = |channel: &&mut Option<Channel>| {
                channel.as_ref().is_some_and(|channel| channel.id == id)
            };
            if let Some(channel) = self.channels.iter_mut().find(same) {
                *channel = None;
            }
        }

        // If we found a channel, fine.
        // If not, we simply overwrite the oldest one.
        let slot = self.channels.iter().position(Option::is_none);
        let slot = slot.unwrap_or_else(|| {
            let mut oldest = gametic;
            let mut oldestnum = 0;
            for (i, channel) in self.channels.iter().flatten().enumerate() {
                if channel.start < oldest {
                    oldestnum = i;
                    oldest = channel.start;
                }
            }
            oldestnum
        });

        // Handles start at 1 and stay positive.
        self.handlenums = self.handlenums.checked_add(1).unwrap_or(1);

        let (leftvol, rightvol) = channel_volume(volume, sep);
        self.channels[slot] = Some(Channel {
            samples: self.sfx[id].samples.clone(),
            position: 0,
            step: self.step_for_pitch(id, pitch),
            stepremainder: 0,
            leftvol,
            rightvol,
            start: gametic,
            handle: self.handlenums,
            id,
        });
        self.handlenums
    }

    /// `I_StopSound`
    pub fn stop(&mut self, handle: i32) {
        for channel in &mut self.channels {
            if channel.as_ref().is_some_and(|c| c.handle == handle) {
                *channel = None;
            }
        }
    }

    /// `I_SoundIsPlaying`
    pub fn is_playing(&self, handle: i32) -> bool {
        self.channels.iter().flatten().any(|c| c.handle == handle)
    }

    /// `I_UpdateSoundParams`
    pub fn update(&mut self, handle: i32, volume: i32, sep: i32, pitch: i32) {
        let Some(id) = self.channel(handle).map(|channel| channel.id) else {
            return;
        };
        let step = self.step_for_pitch(id, pitch);
        let (leftvol, rightvol) = channel_volume(volume, sep);
        if let Some(channel) = self.channel(handle) {
            channel.leftvol = leftvol;
            channel.rightvol = rightvol;
            channel.step = step;
        }
    }

    /// The channels, in order.
    pub fn playing(&self) -> impl Iterator<Item = Option<Playing>> + '_ {
        self.channels.iter().map(|channel| {
            channel.as_ref().map(|c| Playing {
                id: c.id,
                handle: c.handle,
                leftvol: c.leftvol,
                rightvol: c.rightvol,
                step: c.step,
                left: c.samples.len() - c.position,
                start: c.start,
            })
        })
    }

    /// `I_MixAudio`: adds the sounds to what is in the buffer, pairs
    /// of left and right, clamping it to the allowed range.
    pub fn mix(&mut self, buffer: &mut [i16]) {
        for out in buffer.as_chunks_mut::<2>().0 {
            // Start from what is there.
            let mut dl = out[0] as i32;
            let mut dr = out[1] as i32;

            for slot in &mut self.channels {
                let Some(channel) = slot else { continue };
                let sample = channel.samples[channel.position];
                // Add left and right part for this channel (sound) to
                // the current data. Adjust volume accordingly.
                dl += scaled(channel.leftvol, sample);
                dr += scaled(channel.rightvol, sample);
                // Increment index
                channel.stepremainder += channel.step;
                // MSB is next sample
                channel.position += (channel.stepremainder >> 16) as usize;
                // Limit to LSB
                channel.stepremainder &= 65536 - 1;

                // Check whether we are done.
                if channel.position >= channel.samples.len() {
                    *slot = None;
                }
            }

            // Clamp to range.
            out[0] = dl.clamp(-0x8000, 0x7fff) as i16;
            out[1] = dr.clamp(-0x8000, 0x7fff) as i16;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::info::{SFX_CHGUN, SFX_SHOTGN};

    /// A mixer with one sound, number 1, at the rate of its output.
    fn mixer(samples: &[u8]) -> Mixer {
        let sfx = |samples: &[u8]| Sfx {
            samples: Arc::from(samples),
            rate: SAMPLERATE,
        };
        Mixer::with_sounds(vec![sfx(&[]), sfx(samples)], SAMPLERATE)
    }

    #[test]
    fn samples_are_scaled_by_the_volume() {
        // Volume 15 from straight ahead is 45 of 127 on both sides.
        let mut mixer = mixer(&[255, 0, 128]);
        mixer.start(1, 15, 128, 128, 0);
        let mut buffer = [0; 8];
        mixer.mix(&mut buffer);
        assert_eq!(buffer, [11520, 11520, -11610, -11610, 0, 0, 0, 0]);
    }

    #[test]
    fn a_sum_out_of_range_is_clamped() {
        let mut mixer = mixer(&[255, 0]);
        mixer.start(1, 15, 128, 128, 0);
        let mut buffer = [30000, 30000, -30000, -30000];
        mixer.mix(&mut buffer);
        assert_eq!(buffer, [32767, 32767, -32768, -32768]);
    }

    #[test]
    fn a_sound_is_added_to_what_is_in_the_buffer() {
        let mut mixer = mixer(&[255]);
        mixer.start(1, 15, 128, 128, 0);
        let mut buffer = [100, -100, 7, 8];
        mixer.mix(&mut buffer);
        assert_eq!(buffer, [11620, 11420, 7, 8]);
    }

    #[test]
    fn an_octave_up_takes_every_second_sample() {
        let mut mixer = mixer(&[255, 0, 255, 0]);
        mixer.start(1, 15, 128, 192, 0);
        let mut buffer = [0; 6];
        mixer.mix(&mut buffer);
        assert_eq!(buffer, [11520, 11520, 11520, 11520, 0, 0]);
    }

    #[test]
    fn a_sound_that_has_ended_or_was_stopped_is_not_playing() {
        let mut mixer = mixer(&[255]);
        let ended = mixer.start(1, 15, 128, 128, 0);
        assert!(mixer.is_playing(ended));
        mixer.mix(&mut [0; 2]);
        assert!(!mixer.is_playing(ended));

        let stopped = mixer.start(1, 15, 128, 128, 0);
        mixer.stop(stopped);
        assert!(!mixer.is_playing(stopped));
    }

    #[test]
    fn a_sound_without_samples_is_not_started() {
        let mut mixer = mixer(&[255]);
        assert_eq!(mixer.start(0, 15, 128, 128, 0), 0);
        assert_eq!(mixer.start(NUMSFX, 15, 128, 128, 0), 0);
        assert_eq!(mixer.playing().flatten().count(), 0);
    }

    #[test]
    fn a_lump_says_its_rate_and_how_many_samples_it_has() {
        let sfx = Sfx::parse(&[3, 0, 0x22, 0x56, 2, 0, 0, 0, 1, 2, 3]);
        assert_eq!((sfx.rate, &sfx.samples[..]), (22050, &[1, 2][..]));
    }

    #[test]
    fn a_lump_that_says_too_much_is_read_to_its_end() {
        let sfx = Sfx::parse(&[3, 0, 0, 0, 9, 0, 0, 0, 1, 2, 3]);
        assert_eq!((sfx.rate, &sfx.samples[..]), (SAMPLERATE, &[1, 2, 3][..]));
    }

    #[test]
    fn a_lump_that_is_cut_short_has_no_samples() {
        assert!(Sfx::parse(&[]).samples.is_empty());
        assert!(Sfx::parse(&[3, 0, 0x11, 0x2b, 1, 0, 0, 0])
            .samples
            .is_empty());
    }

    /// A mixer that has every sound, each the same `samples`.
    fn full_mixer(samples: &[u8]) -> Mixer {
        let sfx = Sfx {
            samples: Arc::from(samples),
            rate: SAMPLERATE,
        };
        Mixer::with_sounds(vec![sfx; NUMSFX], SAMPLERATE)
    }

    fn ids(mixer: &Mixer) -> Vec<Option<usize>> {
        mixer.playing().map(|p| p.map(|p| p.id)).collect()
    }

    #[test]
    fn a_separation_of_0_is_all_left_and_255_all_right() {
        assert_eq!(channel_volume(15, 0), (60, 0));
        assert_eq!(channel_volume(15, 255), (0, 60));
        assert_eq!(channel_volume(15, 128), (45, 45));
    }

    #[test]
    fn a_volume_out_of_range_is_clamped_after_the_separation() {
        assert_eq!(channel_volume(40, 128), (120, 120));
        assert_eq!(channel_volume(100, 128), (127, 127));
        assert_eq!(channel_volume(-5, 128), (0, 0));
    }

    #[test]
    fn a_separation_out_of_range_gives_what_c_gives() {
        // 60 - 60*1001*1001/65536 and 60 - 60*744*744/65536, clamped.
        assert_eq!(channel_volume(15, 1000), (0, 0));
        // Too big for the ints of C: no panic, whatever the result.
        let (left, right) = channel_volume(i32::MAX, i32::MAX);
        assert!((0..=127).contains(&left) && (0..=127).contains(&right));
    }

    #[test]
    fn a_sound_starts_with_its_volume_separation_and_pitch() {
        let mut mixer = full_mixer(&[128; 4]);
        let handle = mixer.start(SFX_SHOTGN, 15, 0, 192, 7);
        let playing = mixer.playing().next().flatten();
        assert_eq!(
            playing,
            Some(Playing {
                id: SFX_SHOTGN,
                handle,
                leftvol: 60,
                rightvol: 0,
                step: 0x20000,
                left: 4,
                start: 7,
            })
        );
    }

    #[test]
    fn handles_start_at_1_and_count_up() {
        let mut mixer = full_mixer(&[128]);
        assert_eq!(mixer.start(SFX_SHOTGN, 15, 128, 128, 0), 1);
        assert_eq!(mixer.start(SFX_SHOTGN, 15, 128, 128, 0), 2);
    }

    #[test]
    fn the_chainsaw_plays_one_at_a_time() {
        let mut mixer = full_mixer(&[128]);
        mixer.start(SFX_SHOTGN, 15, 128, 128, 0);
        let first = mixer.start(SFX_SAWIDL, 15, 128, 128, 0);
        mixer.start(SFX_SHOTGN, 15, 128, 128, 0);
        let second = mixer.start(SFX_SAWIDL, 15, 128, 128, 1);
        // The second takes the channel the first is thrown out of.
        assert!(!mixer.is_playing(first));
        assert!(mixer.is_playing(second));
        let mut expected = vec![None; NUM_CHANNELS];
        expected[..3].copy_from_slice(&[Some(SFX_SHOTGN), Some(SFX_SAWIDL), Some(SFX_SHOTGN)]);
        assert_eq!(ids(&mixer), expected);
    }

    #[test]
    fn each_sound_played_one_at_a_time_replaces_only_itself() {
        for id in [
            SFX_SAWUP, SFX_SAWIDL, SFX_SAWFUL, SFX_SAWHIT, SFX_STNMOV, SFX_PISTOL,
        ] {
            let mut mixer = full_mixer(&[128]);
            mixer.start(id, 15, 128, 128, 0);
            // Another sound played one at a time is not the same sound.
            let other = if id == SFX_SAWUP {
                SFX_SAWIDL
            } else {
                SFX_SAWUP
            };
            mixer.start(other, 15, 128, 128, 0);
            mixer.start(id, 15, 128, 128, 0);
            assert_eq!(mixer.playing().flatten().count(), 2, "sound {id}");
        }
    }

    #[test]
    fn other_sounds_play_over_each_other() {
        let mut mixer = full_mixer(&[128]);
        let first = mixer.start(SFX_SHOTGN, 15, 128, 128, 0);
        let second = mixer.start(SFX_SHOTGN, 15, 128, 128, 0);
        assert!(mixer.is_playing(first) && mixer.is_playing(second));
    }

    #[test]
    fn with_all_channels_taken_the_oldest_is_given_up() {
        let mut mixer = full_mixer(&[128]);
        let mut handles = Vec::new();
        for start in [5, 3, 7, 3, 9, 4, 8, 6] {
            handles.push(mixer.start(SFX_SHOTGN, 15, 128, 128, start));
        }
        let newest = mixer.start(SFX_SHOTGN, 15, 128, 128, 10);
        // The first of the two that started at 3.
        assert!(!mixer.is_playing(handles[1]));
        assert!(mixer.is_playing(handles[3]));
        let starts: Vec<i32> = mixer.playing().flatten().map(|p| p.start).collect();
        assert_eq!(starts, [5, 10, 7, 3, 9, 4, 8, 6]);
        assert_eq!(
            mixer.playing().nth(1).flatten().map(|p| p.handle),
            Some(newest)
        );
    }

    #[test]
    fn with_no_channel_older_than_now_the_first_is_given_up() {
        let mut mixer = full_mixer(&[128]);
        for _ in 0..NUM_CHANNELS {
            mixer.start(SFX_SHOTGN, 15, 128, 128, 10);
        }
        let newest = mixer.start(SFX_SHOTGN, 15, 128, 128, 10);
        let handles: Vec<i32> = mixer.playing().flatten().map(|p| p.handle).collect();
        assert_eq!(handles, [newest, 2, 3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn update_changes_the_volume_separation_and_pitch() {
        let mut mixer = full_mixer(&[128]);
        let handle = mixer.start(SFX_SHOTGN, 15, 128, 128, 0);
        mixer.update(handle, 10, 255, 64);
        let playing = mixer.playing().next().flatten().unwrap();
        // 2^((64 - 128) / 64) of 65536.
        assert_eq!(
            (playing.leftvol, playing.rightvol, playing.step),
            (0, 40, 0x8000)
        );
    }

    #[test]
    fn update_and_stop_leave_the_others_alone() {
        let mut mixer = full_mixer(&[128]);
        let handle = mixer.start(SFX_SHOTGN, 15, 128, 128, 0);
        let before: Vec<_> = mixer.playing().collect();
        for other in [0, handle + 1, -1] {
            mixer.update(other, 1, 0, 255);
            mixer.stop(other);
        }
        assert_eq!(mixer.playing().collect::<Vec<_>>(), before);
        assert!(mixer.is_playing(handle));
    }

    #[test]
    #[should_panic(expected = "output rate")]
    fn an_output_rate_of_0_is_refused() {
        Mixer::with_sounds(vec![], 0);
    }

    /// A WAD of the given lumps, each a sound at 11025 Hz.
    fn wad(lumps: &[(&str, &[u8])]) -> Wad {
        let mut data = Vec::new();
        let mut directory = Vec::new();
        for (name, samples) in lumps {
            let position = 12 + data.len();
            data.extend_from_slice(&[3, 0, 0x11, 0x2b]);
            data.extend_from_slice(&(samples.len() as i32).to_le_bytes());
            data.extend_from_slice(samples);
            directory.extend_from_slice(&(position as i32).to_le_bytes());
            directory.extend_from_slice(&((data.len() + 12 - position) as i32).to_le_bytes());
            let mut name8 = [0u8; 8];
            name8[..name.len()].copy_from_slice(name.as_bytes());
            directory.extend_from_slice(&name8);
        }
        let mut file = b"IWAD".to_vec();
        file.extend_from_slice(&(lumps.len() as i32).to_le_bytes());
        file.extend_from_slice(&((12 + data.len()) as i32).to_le_bytes());
        file.extend_from_slice(&data);
        file.extend_from_slice(&directory);
        let mut wad = Wad::new();
        wad.add_wad(file, "test.wad").unwrap();
        wad
    }

    #[test]
    fn new_reads_the_sounds_of_the_wad() {
        let wad = wad(&[("DSPISTOL", &[1, 2]), ("DSSHOTGN", &[3])]);
        let mixer = Mixer::new(&wad, SAMPLERATE).unwrap();
        assert_eq!(mixer.sfx.len(), NUMSFX);
        assert!(mixer.sfx[0].samples.is_empty());
        assert_eq!(&mixer.sfx[SFX_PISTOL].samples[..], &[1, 2]);
        assert_eq!(&mixer.sfx[SFX_SHOTGN].samples[..], &[3]);
        assert_eq!(mixer.sfx[SFX_SHOTGN].rate, SAMPLERATE);
    }

    #[test]
    fn a_linked_sound_shares_the_samples_of_its_link() {
        let wad = wad(&[("DSPISTOL", &[1, 2]), ("DSSHOTGN", &[3])]);
        let mixer = Mixer::new(&wad, SAMPLERATE).unwrap();
        assert_eq!(S_SFX[SFX_CHGUN].link, Some(SFX_PISTOL));
        assert!(Arc::ptr_eq(
            &mixer.sfx[SFX_CHGUN].samples,
            &mixer.sfx[SFX_PISTOL].samples
        ));
    }

    #[test]
    fn a_sound_missing_from_the_wad_is_the_pistol() {
        let wad = wad(&[("DSPISTOL", &[1, 2]), ("DSSHOTGN", &[3])]);
        let mixer = Mixer::new(&wad, SAMPLERATE).unwrap();
        assert_eq!(&mixer.sfx[SFX_SAWUP].samples[..], &[1, 2]);
    }

    #[test]
    fn a_wad_without_the_pistol_is_refused() {
        let wad = wad(&[("DSSHOTGN", &[3])]);
        assert!(matches!(
            Mixer::new(&wad, SAMPLERATE),
            Err(WadError::LumpNotFound(_))
        ));
    }
}
