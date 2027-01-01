//! Turns a song in DOOM's MUS format into a standard MIDI file, as
//! `I_MusToMidi` in `i_music.c` does. Unlike the original this never
//! reads past the lump: a song whose header points outside it is
//! refused.

/// MUS time runs at 140 ticks a second. With the MIDI default tempo
///  of half a second to a quarter note, that is 70 ticks to the quarter.
const MIDI_DIVISION: u8 = 70;

const MUS_PERCUSSION: u8 = 15;
const MIDI_PERCUSSION: u8 = 9;

const MUS_HEADERSIZE: usize = 8;

/// MIDI controller for each MUS controller.
/// MUS controller 0 is a program change and is handled apart.
const CONTROLLERMAP: [u8; 15] = [
    0,   // 0: program change
    0,   // 1: bank select
    1,   // 2: modulation
    7,   // 3: volume
    10,  // 4: pan
    11,  // 5: expression
    91,  // 6: reverb depth
    93,  // 7: chorus depth
    64,  // 8: sustain pedal
    67,  // 9: soft pedal
    120, // 10: all sounds off
    123, // 11: all notes off
    126, // 12: mono
    127, // 13: poly
    121, // 14: reset all controllers
];

/// A MIDI variable length number: 7 bits to the byte, high bits first,
///  all bytes but the last flagged with 0x80.
fn var_len(midi: &mut Vec<u8>, mut value: u32) {
    let mut buffer = value & 0x7f;
    loop {
        value >>= 7;
        if value == 0 {
            break;
        }
        buffer = (buffer << 8) | 0x80 | (value & 0x7f);
    }
    loop {
        midi.push(buffer as u8);
        if buffer & 0x80 == 0 {
            break;
        }
        buffer >>= 8;
    }
}

/// One channel event of two data bytes, after a delay in ticks.
fn midi_event(midi: &mut Vec<u8>, delay: u32, status: u8, data1: u8, data2: u8) {
    var_len(midi, delay);
    midi.extend([status, data1 & 0x7f, data2 & 0x7f]);
}

/// Converts a MUS song to a type 0 MIDI file.
pub fn mus_to_midi(mus: &[u8]) -> Result<Vec<u8>, String> {
    if mus.len() < MUS_HEADERSIZE || mus[..4] != *b"MUS\x1a" {
        return Err("not a MUS song".to_string());
    }
    let scorelength = u16::from_le_bytes([mus[4], mus[5]]) as usize;
    let scorestart = u16::from_le_bytes([mus[6], mus[7]]) as usize;
    let mut score = mus
        .get(scorestart..scorestart + scorelength)
        .ok_or("the score of the song goes past its end")?
        .iter()
        .copied();

    let mut midi = Vec::with_capacity(2 * mus.len());
    midi.extend(*b"MThd\0\0\0\x06");
    // format 0, one track
    midi.extend([0, 0, 0, 1, 0, MIDI_DIVISION]);
    // track length, filled in at the end
    midi.extend(*b"MTrk\0\0\0\0");
    let track = midi.len();
    // Half a second to the quarter note, spelled out.
    midi.extend([0, 0xff, 0x51, 3, 0x07, 0xa1, 0x20]);

    let mut velocity = [127u8; 16];
    let mut delay: u32 = 0;

    while let Some(event) = score.next() {
        // MUS keeps percussion on its last channel, MIDI on channel 9.
        let channel = match event & 15 {
            MUS_PERCUSSION => MIDI_PERCUSSION,
            channel if channel >= MIDI_PERCUSSION => channel + 1,
            channel => channel,
        };

        // A score that ends inside an event ends before it.
        match (event >> 4) & 7 {
            // release note
            0 => {
                let Some(note) = score.next() else { break };
                midi_event(&mut midi, delay, 0x80 | channel, note, 0);
                delay = 0;
            }
            // play note
            1 => {
                let Some(note) = score.next() else { break };
                // The volume is only given when it changes.
                if note & 0x80 != 0 {
                    let Some(volume) = score.next() else { break };
                    velocity[channel as usize] = volume & 0x7f;
                }
                let volume = velocity[channel as usize];
                midi_event(&mut midi, delay, 0x90 | channel, note, volume);
                delay = 0;
            }
            // pitch wheel
            2 => {
                let Some(bend) = score.next() else { break };
                // 0..255 with 128 for no bend, against MIDI's 14 bits.
                let value = (bend as u32) << 6;
                let high = (value >> 7) as u8;
                midi_event(&mut midi, delay, 0xe0 | channel, value as u8, high);
                delay = 0;
            }
            // system event
            3 => {
                let Some(control) = score.next() else { break };
                let control = control & 0x7f;
                if (10..=14).contains(&control) {
                    let control = CONTROLLERMAP[control as usize];
                    midi_event(&mut midi, delay, 0xb0 | channel, control, 0);
                    delay = 0;
                }
            }
            // controller
            4 => {
                let (Some(control), Some(value)) = (score.next(), score.next()) else {
                    break;
                };
                let control = control & 0x7f;
                let value = value.min(127);
                if control == 0 {
                    // Program change, which has one data byte only.
                    var_len(&mut midi, delay);
                    midi.extend([0xc0 | channel, value]);
                    delay = 0;
                } else if control <= 9 {
                    let control = CONTROLLERMAP[control as usize];
                    midi_event(&mut midi, delay, 0xb0 | channel, control, value);
                    delay = 0;
                }
            }
            // end of measure
            5 => {}
            // end of the score
            6 => break,
            // unused, with a byte of data
            _ => {
                score.next();
            }
        }

        // The last event of a group is followed by the time to wait
        //  before the next group, in the same 7 bit pieces MIDI uses.
        if event & 0x80 != 0 {
            let mut ticks: u32 = 0;
            for value in score.by_ref() {
                ticks = (ticks << 7) | (value & 0x7f) as u32;
                if value & 0x80 == 0 {
                    break;
                }
            }
            delay = delay.wrapping_add(ticks);
        }
    }

    var_len(&mut midi, delay);
    // end of track
    midi.extend([0xff, 0x2f, 0]);

    let length = (midi.len() - track) as u32;
    midi[track - 4..track].copy_from_slice(&length.to_be_bytes());
    Ok(midi)
}
