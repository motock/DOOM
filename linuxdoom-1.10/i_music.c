// Emacs style mode select   -*- C++ -*-
//-----------------------------------------------------------------------------
//
// This source is available for distribution and/or modification
// only under the terms of the DOOM Source Code License as
// published by id Software. All rights reserved.
//
// The source is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// FITNESS FOR A PARTICULAR PURPOSE. See the DOOM Source Code License
// for more details.
//
// DESCRIPTION:
//	System interface for music.
//	DOOM keeps its music in the MUS format. A song is converted
//	to a standard MIDI file in memory and played by SDL2_mixer,
//	on the audio device it shares with the sound effects,
//	which uses the MIDI synthesizer of the operating system where
//	there is one (macOS, Windows) and a software one elsewhere.
//
//	Built without SDL2_mixer (HAVE_SDL_MIXER undefined),
//	the music calls do nothing.
//
//-----------------------------------------------------------------------------

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "doomdef.h"
#include "doomstat.h"
#include "i_sound.h"
#include "m_argv.h"


#ifdef HAVE_SDL_MIXER

#include <SDL.h>
#include <SDL_mixer.h>


//
// MUS TO MIDI
//

// MUS event types, bits 4-6 of the first byte of an event.
enum
{
    mus_releasenote,
    mus_playnote,
    mus_pitchwheel,
    mus_systemevent,
    mus_controller,
    mus_endofmeasure,
    mus_scoreend,
    mus_unused
};

// MUS time runs at 140 ticks a second. With the MIDI default tempo
//  of half a second to a quarter note, that is 70 ticks to the quarter.
#define MIDI_DIVISION		70

#define MUS_PERCUSSION		15
#define MIDI_PERCUSSION		9

// MIDI controller for each MUS controller.
// MUS controller 0 is a program change and is handled apart.
static const byte	controllermap[15] =
{
    0,		// 0: program change
    0,		// 1: bank select
    1,		// 2: modulation
    7,		// 3: volume
    10,		// 4: pan
    11,		// 5: expression
    91,		// 6: reverb depth
    93,		// 7: chorus depth
    64,		// 8: sustain pedal
    67,		// 9: soft pedal
    120,	// 10: all sounds off
    123,	// 11: all notes off
    126,	// 12: mono
    127,	// 13: poly
    121		// 14: reset all controllers
};

// A MIDI file being written.
typedef struct
{
    byte*	data;
    int		length;
    int		size;
    boolean	failed;
} midibuffer_t;


static void MidiByte(midibuffer_t* midi, int value)
{
    byte*	grown;

    if (midi->failed)
	return;

    if (midi->length == midi->size)
    {
	midi->size = midi->size ? midi->size*2 : 16384;
	grown = realloc(midi->data, midi->size);
	if (!grown)
	{
	    midi->failed = true;
	    return;
	}
	midi->data = grown;
    }

    midi->data[midi->length++] = (byte)value;
}

// A MIDI variable length number: 7 bits to the byte, high bits first,
//  all bytes but the last flagged with 0x80.
static void MidiVarLen(midibuffer_t* midi, unsigned int value)
{
    unsigned int	buffer;

    buffer = value & 0x7f;
    while ( (value >>= 7) )
	buffer = (buffer << 8) | 0x80 | (value & 0x7f);

    for (;;)
    {
	MidiByte(midi, buffer & 0xff);
	if (!(buffer & 0x80))
	    break;
	buffer >>= 8;
    }
}

// One channel event of two data bytes, after a delay in ticks.
static void
MidiEvent
( midibuffer_t*	midi,
  unsigned int	delay,
  int		status,
  int		data1,
  int		data2 )
{
    MidiVarLen(midi, delay);
    MidiByte(midi, status);
    MidiByte(midi, data1 & 0x7f);
    MidiByte(midi, data2 & 0x7f);
}


//
// Converts a MUS song to a type 0 MIDI file.
// Returns memory from malloc and its length, or NULL.
//
static byte* I_MusToMidi(const byte* mus, int* midilength)
{
    static const byte	header[] =
    {
	'M','T','h','d', 0,0,0,6,
	0,0,			// format 0
	0,1,			// one track
	0,MIDI_DIVISION,
	'M','T','r','k', 0,0,0,0	// track length, filled in at the end
    };
    // Half a second to the quarter note, spelled out.
    static const byte	tempo[] = { 0, 0xff, 0x51, 3, 0x07, 0xa1, 0x20 };
    static const byte	endoftrack[] = { 0xff, 0x2f, 0 };

    midibuffer_t	midi;
    const byte*		p;
    const byte*		end;
    int			scorelength;
    int			scorestart;
    int			velocity[16];
    unsigned int	delay;
    int			event;
    int			channel;
    int			value;
    int			control;
    int			tracklength;
    int			i;
    boolean		done;

    scorelength = mus[4] | (mus[5]<<8);
    scorestart = mus[6] | (mus[7]<<8);
    p = mus + scorestart;
    end = p + scorelength;

    memset(&midi, 0, sizeof(midi));
    for (i=0 ; i<(int)sizeof(header) ; i++)
	MidiByte(&midi, header[i]);
    for (i=0 ; i<(int)sizeof(tempo) ; i++)
	MidiByte(&midi, tempo[i]);

    for (i=0 ; i<16 ; i++)
	velocity[i] = 127;

    delay = 0;
    done = false;

    while (!done && p < end)
    {
	event = *p++;
	channel = event & 15;

	// MUS keeps percussion on its last channel, MIDI on channel 9.
	if (channel == MUS_PERCUSSION)
	    channel = MIDI_PERCUSSION;
	else if (channel >= MIDI_PERCUSSION)
	    channel++;

	switch ((event >> 4) & 7)
	{
	  case mus_releasenote:
	    if (p >= end) { done = true; break; }
	    MidiEvent(&midi, delay, 0x80 | channel, *p++, 0);
	    delay = 0;
	    break;

	  case mus_playnote:
	    if (p >= end) { done = true; break; }
	    value = *p++;
	    // The volume is only given when it changes.
	    if (value & 0x80)
	    {
		if (p >= end) { done = true; break; }
		velocity[channel] = *p++ & 0x7f;
	    }
	    MidiEvent(&midi, delay, 0x90 | channel, value, velocity[channel]);
	    delay = 0;
	    break;

	  case mus_pitchwheel:
	    if (p >= end) { done = true; break; }
	    // 0..255 with 128 for no bend, against MIDI's 14 bits.
	    value = *p++ << 6;
	    MidiEvent(&midi, delay, 0xe0 | channel, value, value >> 7);
	    delay = 0;
	    break;

	  case mus_systemevent:
	    if (p >= end) { done = true; break; }
	    control = *p++ & 0x7f;
	    if (control >= 10 && control <= 14)
	    {
		MidiEvent(&midi, delay, 0xb0 | channel,
			  controllermap[control], 0);
		delay = 0;
	    }
	    break;

	  case mus_controller:
	    if (p + 1 >= end) { done = true; break; }
	    control = *p++ & 0x7f;
	    value = *p++;
	    if (value > 127)
		value = 127;
	    if (control == 0)
	    {
		// Program change, which has one data byte only.
		MidiVarLen(&midi, delay);
		MidiByte(&midi, 0xc0 | channel);
		MidiByte(&midi, value);
		delay = 0;
	    }
	    else if (control <= 9)
	    {
		MidiEvent(&midi, delay, 0xb0 | channel,
			  controllermap[control], value);
		delay = 0;
	    }
	    break;

	  case mus_endofmeasure:
	    break;

	  case mus_scoreend:
	    done = true;
	    break;

	  case mus_unused:
	    p++;
	    break;
	}

	// The last event of a group is followed by the time to wait
	//  before the next group, in the same 7 bit pieces MIDI uses.
	if (!done && (event & 0x80))
	{
	    unsigned int	ticks = 0;

	    while (p < end)
	    {
		value = *p++;
		ticks = (ticks << 7) | (value & 0x7f);
		if (!(value & 0x80))
		    break;
	    }
	    delay += ticks;
	}
    }

    MidiVarLen(&midi, delay);
    for (i=0 ; i<(int)sizeof(endoftrack) ; i++)
	MidiByte(&midi, endoftrack[i]);

    if (midi.failed)
    {
	free(midi.data);
	return NULL;
    }

    tracklength = midi.length - (int)sizeof(header);
    midi.data[sizeof(header)-4] = (tracklength >> 24) & 0xff;
    midi.data[sizeof(header)-3] = (tracklength >> 16) & 0xff;
    midi.data[sizeof(header)-2] = (tracklength >> 8) & 0xff;
    midi.data[sizeof(header)-1] = tracklength & 0xff;

    *midilength = midi.length;
    return midi.data;
}


//
// The size of a MIDI file, worked out from its chunks.
// Add-on WADs sometimes hold MIDI files in place of MUS songs.
//
static int I_MidiFileLength(const byte* data)
{
    int		tracks;
    int		length;
    int		i;

    tracks = (data[10]<<8) | data[11];
    length = 14;

    for (i=0 ; i<tracks ; i++)
    {
	if (memcmp(data + length, "MTrk", 4))
	    break;
	length += 8 + ( (data[length+4]<<24) | (data[length+5]<<16)
			| (data[length+6]<<8) | data[length+7] );
    }

    return length;
}



//
// MUSIC API
//

static boolean		musicup;
static boolean		musictried;

// The one registered song.
static Mix_Music*	song;
static byte*		songdata;

#define SONG_HANDLE	1


void I_InitMusic(void)
{
    if (musictried)
	return;
    musictried = true;

    if (M_CheckParm("-nomusic") || M_CheckParm("-nosound"))
	return;

    // The audio device is opened with the sound effects, in i_sound.c.
    if (!I_MixerOpen())
	return;

    musicup = true;
    I_SetMusicVolume(snd_MusicVolume);

    fprintf(stderr, "I_InitMusic: music ready\n");
}

void I_ShutdownMusic(void)
{
    if (!musicup)
	return;

    I_UnRegisterSong(SONG_HANDLE);

    musicup = false;
}

void I_SetMusicVolume(int volume)
{
    // Internal state variable.
    snd_MusicVolume = volume;

    if (!musicup)
	return;

    // The game's range is 0..15.
    if (volume < 0)
	volume = 0;
    if (volume > 15)
	volume = 15;

    Mix_VolumeMusic(volume * MIX_MAX_VOLUME / 15);
}

void I_PlaySong(int handle, int looping)
{
    if (!musicup || !song || handle != SONG_HANDLE)
	return;

    if (Mix_PlayMusic(song, looping ? -1 : 1) < 0)
	fprintf(stderr, "I_PlaySong: %s\n", Mix_GetError());
}

void I_PauseSong (int handle)
{
    if (musicup)
	Mix_PauseMusic();
}

void I_ResumeSong (int handle)
{
    if (musicup)
	Mix_ResumeMusic();
}

void I_StopSong(int handle)
{
    if (musicup)
	Mix_HaltMusic();
}

void I_UnRegisterSong(int handle)
{
    if (!musicup)
	return;

    if (song)
    {
	Mix_HaltMusic();
	Mix_FreeMusic(song);
	song = NULL;
    }

    free(songdata);
    songdata = NULL;
}

//
// Takes a music lump from the WAD.
// Only one song is registered at a time, which is all the game asks for.
//
int I_RegisterSong(void* data)
{
    const byte*	lump = data;
    SDL_RWops*	rw;
    int		length;

    I_InitMusic();
    if (!musicup || !lump)
	return 0;

    I_UnRegisterSong(SONG_HANDLE);

    if (!memcmp(lump, "MUS\x1a", 4))
    {
	songdata = I_MusToMidi(lump, &length);
    }
    else if (!memcmp(lump, "MThd", 4))
    {
	length = I_MidiFileLength(lump);
	songdata = malloc(length);
	if (songdata)
	    memcpy(songdata, lump, length);
    }
    else
    {
	fprintf(stderr, "I_RegisterSong: not a MUS or MIDI song\n");
	return 0;
    }

    if (!songdata)
	return 0;

    rw = SDL_RWFromConstMem(songdata, length);
    if (rw)
	song = Mix_LoadMUS_RW(rw, 1);

    if (!song)
    {
	fprintf(stderr, "I_RegisterSong: cannot play this song: %s\n",
		Mix_GetError());
	free(songdata);
	songdata = NULL;
	return 0;
    }

    return SONG_HANDLE;
}

// Is the song playing?
int I_QrySongPlaying(int handle)
{
    return musicup && Mix_PlayingMusic();
}


#else	// !HAVE_SDL_MIXER


//
// MUSIC API, without a music library: dummies.
//
void I_InitMusic(void)		{ }
void I_ShutdownMusic(void)	{ }

void I_SetMusicVolume(int volume)
{
    // Internal state variable.
    snd_MusicVolume = volume;
}

void I_PlaySong(int handle, int looping)	{ }
void I_PauseSong (int handle)			{ }
void I_ResumeSong (int handle)			{ }
void I_StopSong(int handle)			{ }
void I_UnRegisterSong(int handle)		{ }

int I_RegisterSong(void* data)
{
    return 1;
}

// Is the song playing?
int I_QrySongPlaying(int handle)
{
    return 0;
}


#endif	// HAVE_SDL_MIXER
