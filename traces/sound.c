// The sound code of the game with its insides written down tic by tic,
// for the references that rustdoom/tests/channels.rs compares with.
// Built by record.sh in place of s_sound.c and i_sound.c, never part
// of the game.
//
//   -mix <file>    write the channels after each tic, and the sound
//   -music <file>  write what s_sound.c asks of i_music.c
//
// The audio device is opened but held still, and after each tic the
// samples of one are mixed here instead: what is playing then depends
// on the tics gone by and not on the clock.

#include "i_sound.h"

// What s_sound.c asks for is written down and answered here.
#define I_SetMusicVolume	T_SetMusicVolume
#define I_RegisterSong		T_RegisterSong
#define I_UnRegisterSong	T_UnRegisterSong
#define I_PlaySong		T_PlaySong
#define I_StopSong		T_StopSong
#define I_PauseSong		T_PauseSong
#define I_ResumeSong		T_ResumeSong
void T_SetMusicVolume (int volume);
int T_RegisterSong (void* data);
void T_UnRegisterSong (int handle);
void T_PlaySong (int handle, int looping);
void T_StopSong (int handle);
void T_PauseSong (int handle);
void T_ResumeSong (int handle);

#include "s_sound.c"

// Both files call their channels and their version the same.
#define channels	mixchannels
#define rcsid		mixrcsid
#define I_InitSound	T_RealInitSound
#include "i_sound.c"
#undef I_InitSound
#undef channels

// Samples of a tic, at 35 tics a second.
#define TICSAMPLES	(OUTPUTRATE/35)

static FILE*	mixfile;
static FILE*	musicfile;

// Each line has the tic, counted from 0, and what was asked for.
static void Music (const char* what, int value)
{
    if (!musicfile)
	return;
    fprintf (musicfile, value<0 ? "%d %s\n" : "%d %s %d\n",
	     gametic, what, value);
    fflush (musicfile);
}

int T_RegisterSong (void* data)
{
    int		i;

    for (i=1 ; i<NUMMUSIC ; i++)
	if (S_music[i].data == data)
	    Music (S_music[i].name, -1);
    return 1;
}

void T_SetMusicVolume (int volume)	{ Music ("volume", volume); }
void T_UnRegisterSong (int handle)	{ Music ("unregister", -1); }
void T_PlaySong (int handle, int looping) { Music ("play", looping); }
void T_StopSong (int handle)		{ Music ("stop", -1); }
void T_PauseSong (int handle)		{ Music ("pause", -1); }
void T_ResumeSong (int handle)		{ Music ("resume", -1); }

void I_InitSound (void)
{
    int		p = M_CheckParm ("-mix");
    int		i;

    T_RealInitSound ();
    i = M_CheckParm ("-music");
    if (i && i < myargc-1)
	musicfile = fopen (myargv[i+1], "w");
    if (!p || p >= myargc-1)
	return;
    SDL_PauseAudioDevice (audiodevice, 1);
    mixfile = fopen (myargv[p+1], "w");
    if (!soundup || !mixfile)
	I_Error ("-mix: no sound, or no file to write");
}

// Called by D_DoomLoop in place of S_UpdateSounds. A line has the
// number of the next tic; for each channel of s_sound.c the sound and
// its handle; for each of i_sound.c the sound, the handle, the left
// and the right volume, the step, the samples left and the tic it was
// started; and FNV-1a of the samples of the tic, low byte first.
void T_UpdateSounds (void* listener)
{
    Sint16		buffer[2*TICSAMPLES];
    mixchannel_t*	c;
    unsigned		hash = 2166136261u;
    int			i;

    S_UpdateSounds (listener);
    if (!mixfile)
	return;

    fprintf (mixfile, "%d", gametic);
    for (i=0 ; i<numChannels ; i++)
    {
	if (channels[i].sfxinfo)
	    fprintf (mixfile, " %d:%d", (int)(channels[i].sfxinfo - S_sfx),
		     channels[i].handle);
	else
	    fprintf (mixfile, " -");
    }
    fprintf (mixfile, " |");
    for (c=mixchannels ; c<mixchannels+NUM_CHANNELS ; c++)
    {
	if (c->data)
	    fprintf (mixfile, " %d:%d:%d:%d:%u:%d:%d", c->id, c->handle,
		     (int)(c->leftvol_lookup - vol_lookup) / 256,
		     (int)(c->rightvol_lookup - vol_lookup) / 256,
		     c->step, (int)(c->end - c->data), c->start);
	else
	    fprintf (mixfile, " -");
    }

    I_AudioCallback (NULL, (Uint8 *)buffer, sizeof(buffer));
    for (i=0 ; i<2*TICSAMPLES ; i++)
    {
	hash = (hash ^ (buffer[i] & 0xff)) * 16777619;
	hash = (hash ^ ((buffer[i]>>8) & 0xff)) * 16777619;
    }
    fprintf (mixfile, " %08x\n", hash);
    fflush (mixfile);
}
