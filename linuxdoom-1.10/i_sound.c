// Emacs style mode select   -*- C++ -*-
//-----------------------------------------------------------------------------
//
// $Id:$
//
// Copyright (C) 1993-1996 by id Software, Inc.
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
// $Log:$
//
// DESCRIPTION:
//	System interface for sound, through SDL2.
//	Sound effects are mixed here, in the callback SDL runs
//	on its audio thread. Music is in i_music.c.
//
//-----------------------------------------------------------------------------

static const char
rcsid[] = "$Id: i_unix.c,v 1.5 1997/02/03 22:45:10 b1 Exp $";

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>

#include <SDL.h>
#ifdef HAVE_SDL_MIXER
#include <SDL_mixer.h>
#endif

#include "z_zone.h"

#include "i_system.h"
#include "i_sound.h"
#include "m_argv.h"
#include "m_misc.h"
#include "w_wad.h"

#include "doomdef.h"


// The number of internal mixing channels,
//  and the samplerate of the sound effects in the WAD.
#define NUM_CHANNELS		8
#define SAMPLERATE		11025	// Hz

// What is asked of the audio device. SDL converts for the device
//  if it has to, so the output is always signed 16 bit stereo.
// With SDL2_mixer the device is shared with the music,
//  which wants a better rate than the sound effects need.
#ifdef HAVE_SDL_MIXER
#define OUTPUTRATE		44100
#define SAMPLECOUNT		1024
#else
#define OUTPUTRATE		SAMPLERATE
#define SAMPLECOUNT		512
#endif

// The game passes volumes of 0..15.
// The lookup tables below cover 0..127.
#define VOLUME_SCALE		4

// Bytes before the samples in a sound lump:
//  format, samplerate, sample count.
#define SFX_HEADERSIZE		8


// The samples of each sound effect, their count, and their rate.
static unsigned char*	sfxdata[NUMSFX];
static int		lengths[NUMSFX];
static int		rates[NUMSFX];

// One playing sound.
// "data" is zero while the channel is free.
typedef struct
{
    // Current position and end of the raw, 8-bit unsigned samples.
    unsigned char*	data;
    unsigned char*	end;

    // Advance per output sample, in 16.16 fixed point,
    //  and the fraction left over from the last step.
    unsigned int	step;
    unsigned int	stepremainder;

    // Volume lookups for the left and right output.
    int*		leftvol_lookup;
    int*		rightvol_lookup;

    // Time/gametic that the channel started playing,
    //  used to determine oldest, which automatically
    //  has lowest priority.
    int			start;

    // Given out by I_StartSound, used to stop or modify the sound.
    int			handle;

    // SFX id of the playing sound effect.
    // Used to catch duplicates (like chainsaw).
    int			id;

} mixchannel_t;

// Shared with the audio thread: take sfxlock before touching it.
static mixchannel_t	channels[NUM_CHANNELS];
static SDL_mutex*	sfxlock;

// Pitch to stepping lookup.
static int		steptable[256];

// Volume lookups.
static int		vol_lookup[128*256];

#ifndef HAVE_SDL_MIXER
static SDL_AudioDeviceID	audiodevice;
#endif
static boolean			soundup;



//
// Works out the left and right volume lookups
//  for a volume of 0..15 and a separation of 0..255.
//
static void
I_SetChannelVolume
( mixchannel_t*	channel,
  int		volume,
  int		seperation )
{
    int		rightvol;
    int		leftvol;

    volume *= VOLUME_SCALE;

    // Separation, that is, orientation/stereo.
    //  range is: 1 - 256
    seperation += 1;

    // Per left/right channel.
    //  x^2 seperation,
    //  adjust volume properly.
    leftvol =
	volume - ((volume*seperation*seperation) >> 16); ///(256*256);
    seperation = seperation - 257;
    rightvol =
	volume - ((volume*seperation*seperation) >> 16);

    // Sanity check, clamp volume.
    if (rightvol < 0)
	rightvol = 0;
    if (rightvol > 127)
	rightvol = 127;
    if (leftvol < 0)
	leftvol = 0;
    if (leftvol > 127)
	leftvol = 127;

    // Get the proper lookup table piece
    //  for this volume level.
    channel->leftvol_lookup = &vol_lookup[leftvol*256];
    channel->rightvol_lookup = &vol_lookup[rightvol*256];
}


//
// The stepping for a sound effect at a given pitch (128 is unchanged),
//  allowing for the rate the effect was recorded at.
//
static unsigned int I_StepForPitch(int sfxid, int pitch)
{
    if (pitch < 0)
	pitch = 0;
    if (pitch > 255)
	pitch = 255;

    return (unsigned int)
	((Uint64)steptable[pitch] * rates[sfxid] / OUTPUTRATE);
}


//
// This function loads the sound data from the WAD lump,
//  for single sound.
//
static void I_LoadSfx(int sfxid)
{
    unsigned char*      sfx;
    int                 size;
    int                 samples;
    char                name[20];
    int                 sfxlump;


    // Get the sound data from the WAD, allocate lump
    //  in zone memory.
    sprintf(name, "ds%s", S_sfx[sfxid].name);

    // Now, there is a severe problem with the
    //  sound handling, in it is not (yet/anymore)
    //  gamemode aware. That means, sounds from
    //  DOOM II will be requested even with DOOM
    //  shareware.
    // The sound list is wired into sounds.c,
    //  which sets the external variable.
    // I do not do runtime patches to that
    //  variable. Instead, we will use a
    //  default sound for replacement.
    if ( W_CheckNumForName(name) == -1 )
      sfxlump = W_GetNumForName("dspistol");
    else
      sfxlump = W_GetNumForName(name);

    size = W_LumpLength( sfxlump );

    // The lump stays cached for the whole run.
    sfx = (unsigned char*)W_CacheLumpNum( sfxlump, PU_STATIC );

    sfxdata[sfxid] = NULL;
    lengths[sfxid] = 0;
    rates[sfxid] = SAMPLERATE;

    if (size <= SFX_HEADERSIZE)
	return;

    // Little endian: 16 bit samplerate, then 32 bit sample count.
    rates[sfxid] = sfx[2] | (sfx[3]<<8);
    if (rates[sfxid] <= 0)
	rates[sfxid] = SAMPLERATE;

    samples = sfx[4] | (sfx[5]<<8) | (sfx[6]<<16) | (sfx[7]<<24);
    if (samples <= 0 || samples > size - SFX_HEADERSIZE)
	samples = size - SFX_HEADERSIZE;

    sfxdata[sfxid] = sfx + SFX_HEADERSIZE;
    lengths[sfxid] = samples;
}





//
// This function adds a sound to the
//  list of currently active sounds,
//  which is maintained as a given number
//  (eight, usually) of internal channels.
// Returns a handle.
// Call with sfxlock held.
//
static int
addsfx
( int		sfxid,
  int		volume,
  int		pitch,
  int		seperation )
{
    static int	handlenums = 0;

    int		i;

    int		oldest = gametic;
    int		oldestnum = 0;
    int		slot;

    mixchannel_t*	channel;

    // Chainsaw troubles.
    // Play these sound effects only one at a time.
    if ( sfxid == sfx_sawup
	 || sfxid == sfx_sawidl
	 || sfxid == sfx_sawful
	 || sfxid == sfx_sawhit
	 || sfxid == sfx_stnmov
	 || sfxid == sfx_pistol	 )
    {
	// Loop all channels, check.
	for (i=0 ; i<NUM_CHANNELS ; i++)
	{
	    // Active, and using the same SFX?
	    if ( (channels[i].data)
		 && (channels[i].id == sfxid) )
	    {
		// Reset.
		channels[i].data = 0;
		// We are sure that iff,
		//  there will only be one.
		break;
	    }
	}
    }

    // Loop all channels to find oldest SFX.
    for (i=0; (i<NUM_CHANNELS) && (channels[i].data); i++)
    {
	if (channels[i].start < oldest)
	{
	    oldestnum = i;
	    oldest = channels[i].start;
	}
    }

    // Tales from the cryptic.
    // If we found a channel, fine.
    // If not, we simply overwrite the oldest one.
    if (i == NUM_CHANNELS)
	slot = oldestnum;
    else
	slot = i;

    channel = &channels[slot];

    // Handles start at 1 and stay positive.
    if (++handlenums <= 0)
	handlenums = 1;
    channel->handle = handlenums;

    // Okay, in the less recent channel,
    //  we will handle the new SFX.
    // Set pointer to raw data, and to its end.
    channel->data = sfxdata[sfxid];
    channel->end = channel->data + lengths[sfxid];

    channel->step = I_StepForPitch(sfxid, pitch);
    channel->stepremainder = 0;

    // Should be gametic, I presume.
    channel->start = gametic;

    I_SetChannelVolume(channel, volume, seperation);

    // Preserve sound SFX id,
    //  e.g. for avoiding duplicates of chainsaw.
    channel->id = sfxid;

    return channel->handle;
}


// Call with sfxlock held.
static mixchannel_t* I_ChannelForHandle(int handle)
{
    int		i;

    for (i=0 ; i<NUM_CHANNELS ; i++)
	if (channels[i].data && channels[i].handle == handle)
	    return &channels[i];

    return NULL;
}



//
// SFX API
// Sets up the lookups used during the mixing process.
// Called by S_Init, and by I_InitSound.
//
void I_SetChannels()
{
  int		i;
  int		j;

  int*	steptablemid = steptable + 128;

  // This table provides step widths for pitch parameters.
  for (i=-128 ; i<128 ; i++)
    steptablemid[i] = (int)(pow(2.0, (i/64.0))*65536.0);


  // Generates volume lookup tables
  //  which also turn the unsigned samples
  //  into signed samples.
  for (i=0 ; i<128 ; i++)
    for (j=0 ; j<256 ; j++)
      vol_lookup[i*256+j] = (i*(j-128)*256)/127;
}


void I_SetSfxVolume(int volume)
{
  // Identical to DOS.
  // Basically, this should propagate
  //  the menu/config file setting
  //  to the state variable used in
  //  the mixing.
  snd_SfxVolume = volume;
}

//
// Retrieve the raw data lump index
//  for a given SFX name.
//
int I_GetSfxLumpNum(sfxinfo_t* sfx)
{
    char namebuf[9];
    sprintf(namebuf, "ds%s", sfx->name);
    return W_GetNumForName(namebuf);
}

//
// Starting a sound means adding it
//  to the current list of active sounds
//  in the internal channels.
// As the SFX info struct contains
//  e.g. a pointer to the raw data,
//  it is ignored.
// As our sound handling does not handle
//  priority, it is ignored.
// Returns a handle for the other calls.
//
int
I_StartSound
( int		id,
  int		vol,
  int		sep,
  int		pitch,
  int		priority )
{
    int		handle;

    if (!soundup || id <= 0 || id >= NUMSFX || !sfxdata[id])
	return 0;

    SDL_LockMutex(sfxlock);
    handle = addsfx( id, vol, pitch, sep );
    SDL_UnlockMutex(sfxlock);

    return handle;
}



void I_StopSound (int handle)
{
    mixchannel_t*	channel;

    if (!soundup)
	return;

    SDL_LockMutex(sfxlock);
    channel = I_ChannelForHandle(handle);
    if (channel)
	channel->data = 0;
    SDL_UnlockMutex(sfxlock);
}


int I_SoundIsPlaying(int handle)
{
    boolean	playing;

    if (!soundup)
	return 0;

    SDL_LockMutex(sfxlock);
    playing = I_ChannelForHandle(handle) != NULL;
    SDL_UnlockMutex(sfxlock);

    return playing;
}




//
// This function loops all active (internal) sound
//  channels, retrieves a given number of samples
//  from the raw sound data, modifies it according
//  to the current (internal) channel parameters,
//  and adds the per channel samples to the output,
//  clamping it to the allowed range.
//
// This runs on the audio thread whenever the device wants more.
// The output is signed 16 bit stereo, left first,
//  and already holds the music when there is any.
//
static void I_MixAudio(void* userdata, Uint8* stream, int len)
{
  // Data, from raw sound, for right and left.
  register unsigned int	sample;
  register int		dl;
  register int		dr;

  Sint16*		out;
  Sint16*		outend;

  mixchannel_t*		channel;

  // Mixing channel index.
  int			chan;

    out = (Sint16*)stream;
    outend = out + (len / sizeof(Sint16));

    SDL_LockMutex(sfxlock);

    // Mix sounds into the output, one left/right pair at a time.
    while (out < outend)
    {
	// Start from what is there.
	dl = out[0];
	dr = out[1];

	for ( chan = 0; chan < NUM_CHANNELS; chan++ )
	{
	    channel = &channels[chan];

	    // Check channel, if active.
	    if (channel->data)
	    {
		// Get the raw data from the channel.
		sample = *channel->data;
		// Add left and right part
		//  for this channel (sound)
		//  to the current data.
		// Adjust volume accordingly.
		dl += channel->leftvol_lookup[sample];
		dr += channel->rightvol_lookup[sample];
		// Increment index
		channel->stepremainder += channel->step;
		// MSB is next sample
		channel->data += channel->stepremainder >> 16;
		// Limit to LSB
		channel->stepremainder &= 65536-1;

		// Check whether we are done.
		if (channel->data >= channel->end)
		    channel->data = 0;
	    }
	}

	// Clamp to range. Left hardware channel.
	if (dl > 0x7fff)
	    dl = 0x7fff;
	else if (dl < -0x8000)
	    dl = -0x8000;

	// Same for right hardware channel.
	if (dr > 0x7fff)
	    dr = 0x7fff;
	else if (dr < -0x8000)
	    dr = -0x8000;

	*out++ = dl;
	*out++ = dr;
    }

    SDL_UnlockMutex(sfxlock);
}

#ifndef HAVE_SDL_MIXER
//
// Without SDL2_mixer, SDL asks for the sound directly,
//  and hands over a buffer with nothing meaningful in it.
//
static void I_AudioCallback(void* userdata, Uint8* stream, int len)
{
    memset(stream, 0, len);
    I_MixAudio(userdata, stream, len);
}
#endif


//
// True once the audio device is open for SDL2_mixer,
//  so that music can play. See i_music.c.
//
boolean I_MixerOpen(void)
{
#ifdef HAVE_SDL_MIXER
    return soundup;
#else
    return false;
#endif
}


//
// Mixing and output happen in I_MixAudio,
//  so the per-frame calls have nothing left to do.
//
void I_UpdateSound( void )
{
}

void
I_SubmitSound(void)
{
}



void
I_UpdateSoundParams
( int	handle,
  int	vol,
  int	sep,
  int	pitch)
{
    mixchannel_t*	channel;

    if (!soundup)
	return;

    SDL_LockMutex(sfxlock);
    channel = I_ChannelForHandle(handle);
    if (channel)
    {
	I_SetChannelVolume(channel, vol, sep);
	channel->step = I_StepForPitch(channel->id, pitch);
    }
    SDL_UnlockMutex(sfxlock);
}




void I_ShutdownSound(void)
{    
    if (!soundup)
	return;
    soundup = false;

#ifdef HAVE_SDL_MIXER
    Mix_SetPostMix(NULL, NULL);
    Mix_CloseAudio();
#else
    SDL_CloseAudioDevice(audiodevice);
#endif
    SDL_QuitSubSystem(SDL_INIT_AUDIO);
}






void
I_InitSound()
{ 
#ifndef HAVE_SDL_MIXER
  SDL_AudioSpec	wanted;
#endif
  int		i;
  
  if (M_CheckParm("-nosound"))
      return;

  if (SDL_InitSubSystem(SDL_INIT_AUDIO) < 0)
  {
      fprintf(stderr, "I_InitSound: no sound, SDL audio did not start: %s\n",
	      SDL_GetError());
      return;
  }

  sfxlock = SDL_CreateMutex();

  // No format changes allowed: SDL converts for the device if it has to.
#ifdef HAVE_SDL_MIXER
  if (Mix_OpenAudioDevice(OUTPUTRATE, AUDIO_S16SYS, 2, SAMPLECOUNT,
			  NULL, 0) < 0)
  {
      fprintf(stderr, "I_InitSound: no sound, could not open a device: %s\n",
	      Mix_GetError());
      SDL_QuitSubSystem(SDL_INIT_AUDIO);
      return;
  }
#else
  memset(&wanted, 0, sizeof(wanted));
  wanted.freq = OUTPUTRATE;
  wanted.format = AUDIO_S16SYS;
  wanted.channels = 2;
  wanted.samples = SAMPLECOUNT;
  wanted.callback = I_AudioCallback;

  audiodevice = SDL_OpenAudioDevice(NULL, 0, &wanted, NULL, 0);
  if (!audiodevice)
  {
      fprintf(stderr, "I_InitSound: no sound, could not open a device: %s\n",
	      SDL_GetError());
      SDL_QuitSubSystem(SDL_INIT_AUDIO);
      return;
  }
#endif

  fprintf(stderr, "I_InitSound: configured audio device\n" );

  I_SetChannels();

  // Initialize external data (all sounds) at start, keep static.
  for (i=1 ; i<NUMSFX ; i++)
  {
    // Alias? Example is the chaingun sound linked to pistol.
    if (!S_sfx[i].link)
    {
      // Load data from WAD file.
      I_LoadSfx(i);
    }
    else
    {
      // Links always point at an earlier, already loaded sound.
      int	linked = (int)(S_sfx[i].link - S_sfx);

      sfxdata[i] = sfxdata[linked];
      lengths[i] = lengths[linked];
      rates[i] = rates[linked];
    }
    S_sfx[i].data = sfxdata[i];
  }

  fprintf( stderr, "I_InitSound: pre-cached all sound data\n");

  soundup = true;
#ifdef HAVE_SDL_MIXER
  // The sound effects are added on top of whatever the mixer plays.
  Mix_SetPostMix(I_MixAudio, NULL);
#else
  SDL_PauseAudioDevice(audiodevice, 0);
#endif

  // Finished initialization.
  fprintf(stderr, "I_InitSound: sound module ready\n");
}
