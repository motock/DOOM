// Writes what I_MusToMidi of linuxdoom-1.10/i_music.c makes of every
// piece of music in a WAD file: the name of its lump, the length of
// the MIDI file and FNV-1a of it. Built and run by midi.sh, which
// takes the converter out of i_music.c, so that neither SDL2_mixer
// nor the rest of the game is needed.

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "doomtype.h"
#include "mustomidi.inc"

static int Int (const byte* p)
{
    return p[0] | p[1]<<8 | p[2]<<16 | (int)((unsigned)p[3]<<24);
}

int main (int argc, char** argv)
{
    FILE*	f = argc == 2 ? fopen (argv[1], "rb") : NULL;
    byte*	wad;
    byte*	entry;
    byte*	midi;
    long	size;
    int		lumps;
    int		length;
    int		i;
    unsigned	hash;

    if (!f || fseek (f, 0, SEEK_END) || (size = ftell (f)) < 12)
	return 1;
    rewind (f);
    wad = malloc (size);
    if (!wad || fread (wad, 1, size, f) != size)
	return 1;

    lumps = Int (wad+4);
    for (entry = wad+Int (wad+8) ; lumps-- ; entry += 16)
    {
	if (memcmp (entry+8, "D_", 2))
	    continue;
	midi = I_MusToMidi (wad+Int (entry), &length);
	if (!midi)
	    return 1;
	hash = 2166136261u;
	for (i=0 ; i<length ; i++)
	    hash = (hash ^ midi[i]) * 16777619;
	printf ("%.8s %d %08x\n", entry+8, length, hash);
	free (midi);
    }
    return 0;
}
