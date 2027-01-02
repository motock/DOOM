// Shows what i_net.c puts on the wire and what it takes from it.
// Built and run by packet.sh, never part of the game: the network calls
// of i_net.c go to the functions here, so nothing is sent.

#include <stddef.h>
#include <strings.h>
#include <sys/types.h>
#include <sys/socket.h>

static ssize_t T_sendto (int s, const void* data, size_t length, int flags,
			 const struct sockaddr* to, socklen_t tolen);
static ssize_t T_recvfrom (int s, void* data, size_t room, int flags,
			   struct sockaddr* from, socklen_t* fromlen);
#define sendto		T_sendto
#define recvfrom	T_recvfrom
#include "i_net.c"

// What i_net.c takes from the rest of the game.
doomcom_t*	doomcom;
doomdata_t*	netbuffer;
boolean		netgame;
static char*	args[] = {"doom", "-net", "1", "127.0.0.1", "-port", "0"};
int		myargc = 6;
char**		myargv = args;

int M_CheckParm (char* check)
{
    int		i;

    for (i=1 ; i<myargc ; i++)
	if (!strcasecmp (check, myargv[i]))
	    return i;
    return 0;
}

void I_Error (char* error, ...)
{
    puts (error);
    exit (1);
}

// The datagram that comes in next, and where from.
static byte	datagram[256];
static int	datagramlength;
static char*	datagramfrom;

static ssize_t T_sendto (int s, const void* data, size_t length, int flags,
			 const struct sockaddr* to, socklen_t tolen)
{
    size_t	i;

    printf ("send ");
    for (i=0 ; i<length ; i++)
	printf ("%02x", ((const byte *)data)[i]);
    printf ("\n");
    return length;
}

static ssize_t T_recvfrom (int s, void* data, size_t room, int flags,
			   struct sockaddr* from, socklen_t* fromlen)
{
    struct sockaddr_in*	address = (struct sockaddr_in *)from;
    size_t		length = datagramlength;

    // UDP cuts off what there is no room for.
    if (length > room)
	length = room;
    memcpy (data, datagram, length);
    memset (address, 0, sizeof(*address));
    address->sin_family = AF_INET;
    address->sin_addr.s_addr = inet_addr (datagramfrom);
    return length;
}

static void Show (void)
{
    int		i;

    if (doomcom->remotenode == -1)
    {
	printf ("nothing\n");
	return;
    }
    printf ("node %d length %d: %08x %d %d %d %d", doomcom->remotenode,
	    doomcom->datalength, netbuffer->checksum,
	    netbuffer->retransmitfrom, netbuffer->starttic,
	    netbuffer->player, netbuffer->numtics);
    for (i=0 ; i<netbuffer->numtics ; i++)
	printf (" | %d %d %d %d %d %d", netbuffer->cmds[i].forwardmove,
		netbuffer->cmds[i].sidemove, netbuffer->cmds[i].angleturn,
		netbuffer->cmds[i].consistancy, netbuffer->cmds[i].chatchar,
		netbuffer->cmds[i].buttons);
    printf ("\n");
}

static void Send (unsigned checksum, int from, int start, int player, int tics)
{
    int		i;

    netbuffer->checksum = checksum;
    netbuffer->retransmitfrom = from;
    netbuffer->starttic = start;
    netbuffer->player = player;
    netbuffer->numtics = tics;
    for (i=0 ; i<tics ; i++)
    {
	netbuffer->cmds[i].forwardmove = 50 - 9*i;
	netbuffer->cmds[i].sidemove = -40 + 8*i;
	netbuffer->cmds[i].angleturn = -1280 + 300*i;
	netbuffer->cmds[i].consistancy = 0x1234 - 0x1111*i;
	netbuffer->cmds[i].chatchar = 'a' + i;
	netbuffer->cmds[i].buttons = 0x81 + i;
    }
    doomcom->command = CMD_SEND;
    doomcom->remotenode = 1;
    doomcom->datalength = offsetof(doomdata_t, cmds) + tics*sizeof(ticcmd_t);
    I_NetCmd ();
}

static void Get (char* what, char* from, int length, int numtics)
{
    int		i;

    for (i=0 ; i<(int)sizeof(datagram) ; i++)
	datagram[i] = i;
    datagram[0] = 0x40;
    datagram[1] = datagram[2] = datagram[3] = 0;
    datagram[7] = numtics;
    datagramlength = length;
    datagramfrom = from;
    doomcom->command = CMD_GET;
    I_NetCmd ();
    printf ("get %s, ", what);
    Show ();
}

int main (void)
{
    I_InitNetwork ();
    netbuffer = &doomcom->data;
    // the setup of a game: skill 4, no monsters, E1M7, version 1.10
    Send (0x20000000, 3 | 0x20, 64 + 7, 110, 0);
    Send (0, 0, 200, 0, 1);
    Send (0x40000000, 250, 255, 3, 12);
    Send (0x80000000, 0, 0, 2, 0);

    Get ("two tics", "127.0.0.1", 24, 2);
    Get ("nothing but a header", "127.0.0.1", 8, 0);
    Get ("from a stranger", "127.0.0.2", 24, 2);
    Get ("a cut off header", "127.0.0.1", 7, 0);
    Get ("nothing at all", "127.0.0.1", 0, 0);
    Get ("thirteen tics", "127.0.0.1", 112, 13);
    Get ("255 tics", "127.0.0.1", 104, 255);
    return 0;
}
