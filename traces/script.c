// Plays the game with something done to it at certain tics, for
// reference traces that no demo alone can give. Built and run by
// record.sh, never part of the game: d_main.c is compiled there with
// G_Ticker renamed to T_Ticker, so that its loop calls this first.
//
//   -script flow    leave the level at tic 300, kill the player at 1200
//   -script save    save and load the game at tic 1000
//   -script cheats  type cheat codes
//   -script volume  set the volume of the sounds lower, to none, and back
//   -script spawn   write a trace line for five maps as they are set up

#include <string.h>

#include "doomdef.h"
#include "doomstat.h"
#include "dstrings.h"
#include "d_event.h"
#include "g_game.h"
#include "i_system.h"
#include "m_argv.h"
#include "p_local.h"
#include "s_sound.h"
#include "st_stuff.h"

void G_DoSaveGame (void);

static void Flow (void)
{
    if (gametic == 300)
	G_ExitLevel ();
    if (gametic == 1200)
	P_DamageMobj (players[0].mo, NULL, NULL, 10000);
}

static void Cheats (void)
{
    static const struct { int tic; const char* keys; } cheats[] =
    {
	{400, "idkfa"}, {600, "iddqd"}, {800, "idbeholdr"},
	{1000, "idbeholds"}, {1200, "idchoppers"}, {1400, "iddqd"},
	{1500, "idbeholdv"}, {1600, "idfa"}, {1700, "idspispopd"},
	{1800, "idbeholdi"}, {1900, "idmus13"}, {2000, "idbehold"},
	{2100, "idmypos"}, {2200, "idspispopd"}
    };
    const char*	key;
    event_t	ev;
    unsigned	i;

    for (i=0 ; i<sizeof(cheats)/sizeof(cheats[0]) ; i++)
    {
	if (cheats[i].tic != gametic)
	    continue;
	for (key=cheats[i].keys ; *key ; key++)
	{
	    memset (&ev, 0, sizeof(ev));
	    ev.type = ev_keydown;
	    ev.data1 = *key;
	    ST_Responder (&ev);
	}
    }
}

static void Volume (void)
{
    if (gametic == 500)
	S_SetSfxVolume (4);
    if (gametic == 900)
	S_SetSfxVolume (0);
    if (gametic == 1300)
	S_SetSfxVolume (15);
}

static void Spawn (void)
{
    static const int	maps[5][2] = {{2,5}, {2,3}, {2,7}, {4,8}, {0,1}};
    int			i;

    for (i=0 ; i<5 ; i++)
    {
	G_InitNew (maps[i][0], 1, maps[i][1]);
	G_TraceTic ();
    }
    I_Error ("spawned");
}

void T_Ticker (void)
{
    int		p = M_CheckParm ("-script");
    char*	script = p && p<myargc-1 ? myargv[p+1] : "";

    if (!strcmp (script, "flow"))
	Flow ();
    else if (!strcmp (script, "cheats"))
	Cheats ();
    else if (!strcmp (script, "volume"))
	Volume ();
    else if (!strcmp (script, "spawn"))
	Spawn ();
    else if (!strcmp (script, "save") && gametic == 1000)
    {
	G_SaveGame (5, "test");
	G_DoSaveGame ();
	G_LoadGame (SAVEGAMENAME"5.dsg");
	G_Ticker ();
	// Loading a game ends the demo. Let it go on.
	demoplayback = true;
	return;
    }

    G_Ticker ();
}
