// Shows how d_net.c deals with a network that loses, doubles, delays
// and mixes up packets. Built and run by exchange.sh, never part of the
// game: the clock, the network, the other players and the game around
// d_net.c are all made up here, so each run goes the same way.
//
// It writes a line for everything d_net.c asks for. See README.

#include "d_net.c"

#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

// What d_net.c takes from the rest of the game.
event_t		events[MAXEVENTS];
int		eventhead, eventtail;
FILE*		debugfile;
boolean		advancedemo, autostart, demoplayback, demorecording;
boolean		netgame = true, singletics, usergame = true;
boolean		deathmatch, nomonsters, respawnparm;
boolean		playeringame[MAXPLAYERS];
player_t	players[MAXPLAYERS];
int		consoleplayer, displayplayer, gametic;
int		startepisode, startmap;
skill_t		startskill;

static doomcom_t	com;
static int	ms;		// the clock
static boolean	starting;	// in D_CheckNetGame
static boolean	menu;		// M_Ticker ran, but no G_Ticker after it
static int	silent;		// the node that does not answer, or 0

// The other computers.
typedef struct
{
    int		player;
    int		maketic;
    int		sendfrom;
    int		got;		// tics of ours that came
    boolean	missing;	// some of ours did not
} peer_t;

static peer_t	peers[MAXNETNODES];

// The packets on their way to us.
#define MAXFLYING 64
static struct
{
    boolean	used;
    int		due;
    int		node;
    int		length;
    doomdata_t	data;
} flying[MAXFLYING];

static int Random (int below)
{
    static unsigned	seed = 1;

    seed = seed*1103515245 + 12345;
    return (seed>>16 & 0x7fff) % below;
}

void I_Error (char* error, ...)
{
    va_list	args;

    va_start (args, error);
    vprintf (error, args);
    va_end (args);
    printf ("\n");
    exit (1);
}

static void Hex (ticcmd_t* cmd)
{
    printf ("%02x%02x%04x%04x%02x%02x", (byte)cmd->forwardmove,
	    (byte)cmd->sidemove, (unsigned short)cmd->angleturn,
	    (unsigned short)cmd->consistancy, cmd->chatchar, cmd->buttons);
}

// The packet as i_net.c puts it on the wire.
static void Packet (char* what, int node, doomdata_t* data)
{
    int		i;

    printf ("%s %d %08x%02x%02x%02x%02x", what, node, data->checksum,
	    data->retransmitfrom, data->starttic, data->player, data->numtics);
    for (i=0 ; i<data->numtics && i<BACKUPTICS ; i++)
	Hex (&data->cmds[i]);
    printf ("\n");
}

static void Command (ticcmd_t* cmd, int player, int tic)
{
    cmd->forwardmove = tic;
    cmd->sidemove = player;
    cmd->angleturn = tic*257;
    cmd->consistancy = -tic;
    cmd->chatchar = tic%5 ? 0 : 'a' + player;
    cmd->buttons = tic%7 ? 0 : BT_SPECIAL | player;
}

static void Fly (int node, doomdata_t* data, int length)
{
    int		i;

    for (i=0 ; i<MAXFLYING ; i++)
	if (!flying[i].used)
	{
	    flying[i].used = true;
	    flying[i].due = ms + Random (60);
	    flying[i].node = node;
	    flying[i].length = length;
	    flying[i].data = *data;
	    return;
	}
}

// A tic of one of the other computers.
static void PeerTicker (int node)
{
    peer_t*	peer = &peers[node];
    doomdata_t	data;
    int		i;
    int		length;

    if (node == silent)
	return;
    if (peer->maketic < peer->got + 5)
	peer->maketic++;
    if (peer->sendfrom < peer->maketic - BACKUPTICS)
	peer->sendfrom = peer->maketic - BACKUPTICS;

    memset (&data, 0, sizeof(data));
    if (peer->missing)
    {
	data.checksum = NCMD_RETRANSMIT;
	data.retransmitfrom = peer->got;
    }
    data.starttic = peer->sendfrom;
    data.player = peer->player;
    data.numtics = peer->maketic - peer->sendfrom;
    for (i=0 ; i<data.numtics ; i++)
	Command (&data.cmds[i], peer->player, peer->sendfrom + i);
    peer->sendfrom = peer->maketic;

    length = offsetof(doomdata_t, cmds) + data.numtics*sizeof(ticcmd_t);
    if (Random (5))
	Fly (node, &data, length);
    if (!Random (8))
	Fly (node, &data, length);

    // And what should not be there.
    switch (Random (40))
    {
      case 0:		// cut short
	Fly (node, &data, length-1);
	break;
      case 1:		// with a sum, as under DOS
	data.checksum |= 0x1234;
	Fly (node, &data, length);
	break;
      case 2:		// from a player there is no room for
	data.player = 100;
	Fly (node, &data, length);
	break;
      case 3:		// a late start
	data.checksum = NCMD_SETUP;
	Fly (node, &data, length);
	break;
    }
}

static void Clock (int step)
{
    int		i;
    int		tic = I_GetTime ();

    ms += step;
    if (I_GetTime () != tic)
	for (i=1 ; i<com.numnodes ; i++)
	    if (!starting && nodeingame[i])
		PeerTicker (i);
}

int I_GetTime (void)
{
    return ms*35/1000;
}

void I_Sleep (int count)
{
    Clock (7);
    printf ("sleep %d\n", I_GetTime ());
}

// The wait between two rounds of D_ArbitrateNetStart.
void I_StartTic (void)
{
    if (starting)
	Clock (7);
}

void I_WaitVBL (int count)
{
    printf ("wait\n");
}

// What one of ours does when it comes to another computer.
static void Arrive (int node)
{
    peer_t*	peer = &peers[node];
    int		start;

    if (!Random (5) || node == silent)
	return;
    if (netbuffer->checksum & NCMD_RETRANSMIT)
	peer->sendfrom = (peer->maketic&~0xff) + netbuffer->retransmitfrom;
    if (peer->sendfrom > peer->maketic)
	peer->sendfrom -= 256;
    start = (maketic&~0xff) + netbuffer->starttic;
    if (start > maketic)
	start -= 256;
    peer->missing = start > peer->got;
    if (!peer->missing && start + netbuffer->numtics > peer->got)
	peer->got = start + netbuffer->numtics;
}

// The other computer wants to hear of a game, or tells of it.
static void Start (int node)
{
    static int	asked;
    doomdata_t	data;

    memset (&data, 0, sizeof(data));
    asked++;
    if (consoleplayer)
    {
	data.player = 0;
	if (asked > 3)
	{
	    data.checksum = NCMD_SETUP;
	    data.retransmitfrom = 4 | 2<<6 | 0x10;
	    data.starttic = 2*64 + 5;
	    data.player = VERSION;
	}
    }
    else
    {
	// The setup itself comes back to one that talks to itself.
	data.player = asked > 4*node ? node : VERSION;
    }
    Fly (node, &data, offsetof(doomdata_t, cmds));
}

void I_NetCmd (void)
{
    int		i;

    if (doomcom->command == CMD_SEND)
    {
	Packet ("send", doomcom->remotenode, netbuffer);
	if (netbuffer->checksum & NCMD_SETUP)
	    Start (doomcom->remotenode);
	else
	    Arrive (doomcom->remotenode);
	return;
    }

    if (starting && consoleplayer)
	Start (1);
    for (i=0 ; i<MAXFLYING ; i++)
	if (flying[i].used && flying[i].due <= ms)
	{
	    flying[i].used = false;
	    *netbuffer = flying[i].data;
	    doomcom->remotenode = flying[i].node;
	    doomcom->datalength = flying[i].length;
	    if (flying[i].length != NetbufferSize ())
		printf ("bad %d\n", flying[i].node);
	    else
		Packet ("get", flying[i].node, netbuffer);
	    return;
	}
    printf ("none\n");
    doomcom->remotenode = -1;
}

void D_ProcessEvents (void)
{
    printf ("events\n");
}

void G_BuildTiccmd (ticcmd_t* cmd)
{
    printf ("build %d\n", maketic);
    Command (cmd, consoleplayer, maketic);
}

void D_DoAdvanceDemo (void)
{
}

void M_Ticker (void)
{
    menu = true;
}

void G_Ticker (void)
{
    int		i;

    menu = false;
    printf ("tic %d", gametic);
    for (i=0 ; i<MAXPLAYERS ; i++)
	if (playeringame[i])
	{
	    printf (" ");
	    Hex (&netcmds[i][(gametic/ticdup)%BACKUPTICS]);
	}
    printf ("\n");
}

boolean G_CheckDemoStatus (void)
{
    return false;
}

static int	settings[4];	// console, nodes, dup, extratics

void I_InitNetwork (void)
{
    memset (&com, 0, sizeof(com));
    com.id = DOOMCOM_ID;
    com.consoleplayer = settings[0];
    com.numnodes = com.numplayers = settings[1];
    com.ticdup = settings[2];
    com.extratics = settings[3];
    doomcom = &com;
}

// Starts with everything as it is when the program does. Each game is a
// run of its own for that.
static void Game (char* name, int console, int nodes, int dup, int extra)
{
    int		i;

    settings[0] = console;
    settings[1] = nodes;
    settings[2] = dup;
    settings[3] = extra;
    printf ("game %s %d %d %d %d\n", name, console, nodes, dup, extra);
    for (i=1 ; i<nodes ; i++)
	peers[i].player = i <= console ? i-1 : i;

    starting = true;
    startskill = 3;
    startepisode = 1;
    startmap = 7;
    deathmatch = 1;
    nomonsters = true;
    netgame = !strcmp (name, "key") || !strcmp (name, "listener");
    D_CheckNetGame ();
    netgame = true;
    starting = false;
    memset (flying, 0, sizeof(flying));
    ms = 0;
}

static void Play (int calls)
{
    while (calls--)
    {
	printf ("call %d\n", I_GetTime ());
	menu = false;
	TryRunTics ();
	if (menu)
	    printf ("menu\n");
	// a frame is drawn
	Clock (Random (50));
    }
}

int main (int argc, char** argv)
{
    char*	name = argc > 1 ? argv[1] : "";
    doomdata_t	data;

    if (!strcmp (name, "key"))
	Game (name, 0, 3, 1, 0);
    else if (!strcmp (name, "listener"))
	Game (name, 1, 2, 1, 0);
    else if (!strcmp (name, "first"))
    {
	Game (name, 0, 4, 1, 0);
	Play (90);
    }
    else if (!strcmp (name, "second"))
    {
	Game (name, 1, 2, 2, 1);
	Play (60);
	D_QuitNetGame ();
    }
    else if (!strcmp (name, "silence"))
    {
	// One does not answer any more. The game waits, and goes on when
	// it is back; then it leaves.
	Game (name, 1, 3, 1, 0);
	Play (40);
	silent = 2;
	Play (4);
	silent = 0;
	Play (40);
	memset (&data, 0, sizeof(data));
	data.checksum = NCMD_EXIT;
	data.player = peers[2].player;
	Fly (2, &data, offsetof(doomdata_t, cmds));
	Play (40);
    }
    else
	I_Error ("no such game");
    return 0;
}
