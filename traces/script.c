// Plays the game with something done to it at certain tics, for
// reference traces that no demo alone can give. Built and run by
// record.sh, never part of the game: d_main.c is compiled there with
// G_Ticker renamed to T_Ticker, so that its loop calls this first.
//
//   -script flow    leave the level at tic 300, kill the player at 1200
//   -script save    save and load the game at tic 1000
//   -script cheats  type cheat codes
//   -script volume  set the volume of the sounds lower, to none, and back
//   -script music   work the title, the menu and a game with keys
//   -script settings  write the settings to the file named by -out
//   -script shot    take a picture of the screen at tic 100
//   -script detail  change the detail and the size of the view
//   -script turn    turn the player of demo2 half round at its ninth tic
//   -script duel    play a network game with keys, until the tic -tics says
//   -script tally   leave the level of a network game at tic 100
//   -script party   look at a game of several players, with what they say
//   -script spawn   write a trace line for five maps as they are set up

#include <stdlib.h>
#include <string.h>

#include "doomdef.h"
#include "doomstat.h"
#include "dstrings.h"
#include "d_event.h"
#include "g_game.h"
#include "i_system.h"
#include "m_argv.h"
#include "p_local.h"
#include "r_local.h"
#include "s_sound.h"
#include "st_stuff.h"
#include "v_video.h"

void G_DoSaveGame (void);
void D_PostEvent (event_t* ev);
void M_SaveDefaults (void);
extern char*	defaultfile;
extern boolean	singletics;
extern byte*	demobuffer;
extern gamestate_t wipegamestate;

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

static void Key (evtype_t type, int key)
{
    event_t	ev;

    memset (&ev, 0, sizeof(ev));
    ev.type = type;
    ev.data1 = key;
    D_PostEvent (&ev);
}

// A key is pressed in the tic given, let go in the next, and the game
// sees both a tic later.
static void Music (void)
{
    static const struct { int tic; int key; } keys[] =
    {
	// during DEMO1: the sound menu, the music louder and softer
	{300, KEY_F4}, {305, KEY_DOWNARROW}, {310, KEY_RIGHTARROW},
	{315, KEY_RIGHTARROW}, {320, KEY_LEFTARROW}, {325, KEY_LEFTARROW},
	{330, KEY_LEFTARROW}, {335, KEY_ESCAPE},
	// a new game: episode, skill
	{400, KEY_ESCAPE}, {405, KEY_ENTER}, {410, KEY_ENTER}, {415, KEY_ENTER},
	// pause and go on
	{500, KEY_PAUSE}, {520, KEY_PAUSE},
	// other music, the same again, and while paused
	{540, 'i'}, {540, 'd'}, {540, 'm'}, {540, 'u'}, {540, 's'},
	{540, '1'}, {540, '3'},
	{550, 'i'}, {550, 'd'}, {550, 'm'}, {550, 'u'}, {550, 's'},
	{550, '1'}, {550, '3'},
	{560, KEY_PAUSE},
	{570, 'i'}, {570, 'd'}, {570, 'm'}, {570, 'u'}, {570, 's'},
	{570, '1'}, {570, '5'},
	{580, KEY_PAUSE}, {590, KEY_PAUSE}, {600, KEY_PAUSE},
	// a new game while paused
	{610, KEY_PAUSE},
	{620, KEY_ESCAPE}, {625, KEY_ENTER}, {630, KEY_ENTER}, {635, KEY_ENTER},
	// through the intermission, at 700, to the next level
	{720, ' '}, {740, ' '}, {760, ' '}, {780, ' '}, {800, ' '}, {820, ' '},
	// the end of the episode, at 1100
	{1000, 'i'}, {1000, 'd'}, {1000, 'c'}, {1000, 'l'}, {1000, 'e'},
	{1000, 'v'}, {1000, '1'}, {1000, '8'},
	// and back to the title
	{1300, KEY_F7}, {1305, 'y'}
    };
    unsigned	i;

    singletics = nodrawers = true;
    for (i=0 ; i<sizeof(keys)/sizeof(keys[0]) ; i++)
    {
	if (keys[i].tic == gametic)
	    Key (ev_keydown, keys[i].key);
	if (keys[i].tic+1 == gametic)
	    Key (ev_keyup, keys[i].key);
    }
    if (gametic == 700 || gametic == 1100)
	G_ExitLevel ();
    if (gametic == 1700)
	I_Error ("played");
}

static char* Out (void)
{
    int		p = M_CheckParm ("-out");

    if (!p || p >= myargc-1)
	I_Error ("-out: no file");
    return myargv[p+1];
}

static void Shot (void)
{
    if (gametic == 100)
	G_ScreenShot ();
    if (gametic == 101)
	I_Error ("taken");
}

// The size and the detail are those of the menu, without its sounds.
static void Detail (void)
{
    static const struct { int tic; int blocks; int detail; } views[] =
    {
	{0, 9, 1}, {300, 11, 1}, {600, 10, 1}, {900, 5, 1}, {1200, 3, 1},
	{1500, 9, 0}, {1600, 9, 1}
    };
    static const char	cheat[] = "idbeholdi";
    event_t	ev;
    unsigned	i;

    for (i=0 ; i<sizeof(views)/sizeof(views[0]) ; i++)
	if (views[i].tic == gametic)
	    R_SetViewSize (views[i].blocks, views[i].detail);
    if (gametic == 400)
	for (i=0 ; cheat[i] ; i++)
	{
	    memset (&ev, 0, sizeof(ev));
	    ev.type = ev_keydown;
	    ev.data1 = cheat[i];
	    ST_Responder (&ev);
	}
}

// Called by D_Display in place of I_FinishUpdate. With -frames a line
// for each frame: the number of the next tic, the left edge and the
// height of the view, and FNV-1a of the screen.
void T_FinishUpdate (void)
{
    static FILE*	frames;
    unsigned		hash = 2166136261u;
    int			p = M_CheckParm ("-frames");
    int			i;

    if (!p || p >= myargc-1)
	return;
    if (!frames && !(frames = fopen (myargv[p+1], "w")))
	I_Error ("-frames: no file to write");
    for (i=0 ; i<SCREENWIDTH*SCREENHEIGHT ; i++)
	hash = (hash ^ screens[0][i]) * 16777619;
    fprintf (frames, "%d %d %d %08x\n", gametic, viewwindowx, viewheight, hash);
    fflush (frames);
}

// The player then comes close to walls that are seen from the side.
static void Turn (void)
{
    if (gametic == 1)
	demobuffer[13+4*8+2] = 127;
    if (gametic == 100)
	I_Error ("turned");
}

static void Settings (void)
{
    defaultfile = Out ();
    M_SaveDefaults ();
    I_Error ("written");
}

// Presses and lets go of keys that look random, others for each player.
// When they get to the players is up to the network, but every game gets
// them in the same tic.
static void Duel (void)
{
    static const int	keys[] = {KEY_UPARROW, KEY_RCTRL, KEY_UPARROW, ' ',
				  KEY_LEFTARROW, KEY_RIGHTARROW, KEY_RSHIFT};
    static boolean	held[sizeof(keys)/sizeof(keys[0])];
    static unsigned	seed;
    int			p = M_CheckParm ("-tics");
    unsigned		i;

    if (!p || p >= myargc-1)
	I_Error ("-tics: no number");
    if (gametic == atoi (myargv[p+1]))
	I_Error ("played");
    if (gametic % 8)
	return;
    for (i=0 ; i<sizeof(keys)/sizeof(keys[0]) ; i++)
    {
	seed = (seed + consoleplayer + 1)*1103515245 + 12345;
	if (held[i] == (seed>>16 & 1))
	    continue;
	held[i] = !held[i];
	Key (held[i] ? ev_keydown : ev_keyup, keys[i]);
    }
}

static void Tally (void)
{
    if (gametic == 100)
	G_ExitLevel ();
    if (gametic == 200)
	I_Error (gamestate == GS_INTERMISSION ? "tallied" : "no tally");
}

// The demo is of several players. The same keys and words are in
// rustdoom/tests/party_screens.rs.
static void Party (void)
{
    static const struct { int tic; int key; } keys[] =
    {
	// the map, the eyes of the others, and what this player says
	{100, KEY_TAB}, {160, KEY_TAB},
	{200, KEY_F12}, {300, KEY_F12}, {400, KEY_F12}, {500, KEY_F12},
	{560, 't'}, {570, 'h'}, {580, 'o'}, {590, KEY_ENTER}
    };
    // First whom a word is for: 1 to 4, or 5 for all.
    static const struct { int tic; int player; const char* said; } words[] =
    {
	{220, 1, "\005hello\r"}, {420, 2, "\001you\r"}, {520, 3, "\003not me\r"}
    };
    unsigned	i;
    unsigned	at;
    int		player;

    singledemo = true;
    for (i=0 ; i<sizeof(keys)/sizeof(keys[0]) ; i++)
	if (keys[i].tic == gametic)
	    Key (ev_keydown, keys[i].key);
    for (player=1 ; player<MAXPLAYERS ; player++)
	netcmds[player][gametic%BACKUPTICS].chatchar = 0;
    for (i=0 ; i<sizeof(words)/sizeof(words[0]) ; i++)
    {
	at = gametic - words[i].tic;
	if (gametic >= words[i].tic && at < strlen (words[i].said))
	    netcmds[words[i].player][gametic%BACKUPTICS].chatchar
		= words[i].said[at];
    }
    if (gametic == 700)
	G_ExitLevel ();
    if (gametic == 1400)
	I_Error ("played");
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
    else if (!strcmp (script, "music"))
	Music ();
    else if (!strcmp (script, "settings"))
	Settings ();
    else if (!strcmp (script, "shot"))
	Shot ();
    else if (!strcmp (script, "detail"))
	Detail ();
    else if (!strcmp (script, "turn"))
	Turn ();
    else if (!strcmp (script, "duel"))
	Duel ();
    else if (!strcmp (script, "tally"))
	Tally ();
    else if (!strcmp (script, "party"))
	Party ();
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
    // No melt from one screen to the next: it goes by the clock.
    wipegamestate = gamestate;
}
