//! The exchange of commands between the computers of a network game,
//! after `d_net.c`.
//!
//! Each computer sends the commands of its player to all the others, and
//! a tic is run when the commands of every player for it are there. A
//! packet says by which tic the last one that came ended, so that what
//! was lost is sent again.

use std::io;

use super::packet::{Packet, BACKUPTICS, EXIT, KILL, MAXPACKET, RETRANSMIT, SETUP};
use super::players::ConsistencyFailure;
use crate::play::player::{TicCmd, MAXPLAYERS};
use crate::play::user::BT_SPECIAL;
use crate::wad::WadError;

/// The most computers in a game (`MAXNETNODES`).
pub const MAXNETNODES: usize = 8;
/// How many packets go by before a computer may ask again for tics.
const RESENDCOUNT: i32 = 10;
/// Set in the player of a packet from a computer that only looks on.
const PL_DRONE: u8 = 0x80;
/// How many packets are taken at once. The original takes all there
/// are, and would not come back while they come fast enough.
const MAXTAKEN: usize = 256;

/// How many commands a computer makes at most before they can be run.
pub(crate) const MAXAHEAD: usize = BACKUPTICS / 2 - 1;

/// What carries packets to the other computers and back
/// (`I_NetCmd`). They are numbered from 1; 0 is this one.
pub trait Transport {
    /// Sends a packet, or loses it: the game asks again for what does
    /// not arrive.
    fn send(&mut self, node: usize, packet: &[u8]);

    /// Takes the next packet that has come, if there is one: who sent
    /// it and its length, which is more than there is room for in
    /// `buffer` if it does not fit. Does not wait.
    fn receive(&mut self, buffer: &mut [u8]) -> io::Result<Option<(usize, usize)>>;
}

/// The calls that `d_net.c` makes into the rest of the game.
pub trait Tics {
    fn gametic(&self) -> i32;
    /// `D_ProcessEvents`
    fn process_events(&mut self) -> Result<(), NetError>;
    /// `G_BuildTiccmd` for the command of the number `maketic`.
    fn build_ticcmd(&mut self, maketic: i32) -> TicCmd;
    /// `M_Ticker`, when there is no tic to run.
    fn menu_ticker(&mut self) -> Result<(), NetError>;
    /// Runs a tic (`M_Ticker` and `G_Ticker`) and counts `gametic` up.
    fn run_tic(&mut self, cmds: &[TicCmd; MAXPLAYERS]) -> Result<(), NetError>;
    /// A player has left the game.
    fn player_left(&mut self, player: usize);
}

/// Why a network game can not go on.
#[derive(Debug)]
pub enum NetError {
    Transport(io::Error),
    /// A packet said that the game is to end.
    Killed,
    /// The first player has another version of the game.
    Version,
    /// The first player wants a skill there is not.
    Skill(u8),
    /// The computers do not have the same game any more.
    Consistency(ConsistencyFailure),
    Game(WadError),
}

impl std::fmt::Display for NetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NetError::Transport(err) => write!(f, "network: {err}"),
            NetError::Killed => write!(f, "Killed by network driver"),
            NetError::Version => {
                write!(f, "Different DOOM versions cannot play a net game!")
            }
            NetError::Skill(skill) => write!(f, "there is no skill {skill}"),
            NetError::Consistency(failure) => write!(
                f,
                "consistency failure of player {} ({} should be {})",
                failure.player + 1,
                failure.found,
                failure.expected
            ),
            NetError::Game(err) => err.fmt(f),
        }
    }
}

impl std::error::Error for NetError {}

impl From<WadError> for NetError {
    fn from(err: WadError) -> NetError {
        NetError::Game(err)
    }
}

/// Who plays and how, which every computer is told when it is started
/// (`doomcom_t`).
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Table {
    /// 0 for the first player, who says what is played.
    pub consoleplayer: usize,
    /// How many computers there are, each with a player.
    pub numnodes: usize,
    /// How many tics in a row one command is for.
    pub ticdup: i32,
    /// Send each command twice, against packets that get lost.
    pub extratics: bool,
}

/// A wait for commands, in the middle of `TryRunTics`.
#[derive(Copy, Clone)]
struct Waiting {
    entertic: i32,
    counts: i32,
}

/// One computer's side of a network game.
pub struct NetGame<T: Transport> {
    pub transport: T,
    pub(super) table: Table,
    /// The packet to this computer itself (`reboundstore`).
    rebound: Option<Packet>,

    localcmds: [TicCmd; BACKUPTICS],
    netcmds: [[TicCmd; BACKUPTICS]; MAXPLAYERS],
    /// How many commands have come from each computer.
    nettics: [i32; MAXNETNODES],
    /// Set false as nodes leave the game.
    nodeingame: [bool; MAXNETNODES],
    playeringame: [bool; MAXPLAYERS],
    /// Set when tics are missing here.
    remoteresend: [bool; MAXNETNODES],
    /// The tic to send from next.
    resendto: [i32; MAXNETNODES],
    resendcount: [i32; MAXNETNODES],
    nodeforplayer: [usize; MAXPLAYERS],
    maketic: i32,
    skiptics: i32,
    gametime: i32,

    oldentertics: i32,
    frameon: usize,
    frameskip: [bool; 4],
    oldnettics: i32,
    waiting: Option<Waiting>,
}

impl<T: Transport> NetGame<T> {
    /// # Panics
    ///
    /// If the table is not one that [`Table::check`] takes.
    pub fn new(table: Table, transport: T) -> NetGame<T> {
        table.check().unwrap();
        NetGame {
            transport,
            table,
            rebound: None,
            localcmds: Default::default(),
            netcmds: Default::default(),
            nettics: [0; MAXNETNODES],
            nodeingame: std::array::from_fn(|node| node < table.numnodes),
            playeringame: std::array::from_fn(|player| player < table.numnodes),
            remoteresend: [false; MAXNETNODES],
            resendto: [0; MAXNETNODES],
            resendcount: [0; MAXNETNODES],
            nodeforplayer: [0; MAXPLAYERS],
            maketic: 0,
            skiptics: 0,
            gametime: 0,
            oldentertics: 0,
            frameon: 0,
            frameskip: [false; 4],
            oldnettics: 0,
            waiting: None,
        }
    }

    /// `HSendPacket`
    pub(super) fn send_packet(&mut self, node: usize, packet: Packet) {
        if node == 0 {
            self.rebound = Some(packet);
        } else {
            self.transport.send(node, &packet.to_bytes());
        }
    }

    /// `HGetPacket`: `None` if no packet is waiting, and, as in the
    /// original, if the next one is none of this game's.
    pub(super) fn get_packet(&mut self) -> Result<Option<(usize, Packet)>, NetError> {
        if let Some(packet) = self.rebound.take() {
            return Ok(Some((0, packet)));
        }
        let mut buffer = [0; MAXPACKET];
        let received = self.transport.receive(&mut buffer);
        let Some((node, length)) = received.map_err(NetError::Transport)? else {
            return Ok(None);
        };
        let packet = buffer.get(..length).and_then(Packet::parse);
        Ok(packet.map(|packet| (node, packet)))
    }

    /// `ExpandTics`: the whole number of a tic, of which the low byte is
    /// sent, as the one closest to `maketic`.
    fn expand_tics(&self, low: u8) -> i32 {
        let low = low as i32;
        let delta = low - (self.maketic & 0xff);
        let page = self.maketic & !0xff;
        if delta > 64 {
            page - 256 + low
        } else if delta < -64 {
            page + 256 + low
        } else {
            page + low
        }
    }

    /// `GetPackets`
    fn get_packets(&mut self, tics: &mut impl Tics) -> Result<(), NetError> {
        for _ in 0..MAXTAKEN {
            let Some((node, packet)) = self.get_packet()? else {
                break;
            };
            if packet.flags & SETUP != 0 {
                continue; // extra setup packet
            }
            let player = (packet.player & !PL_DRONE) as usize;
            if player >= MAXPLAYERS {
                continue;
            }

            // to save bytes, only the low byte of tic numbers are sent
            // Figure out what the rest of the bytes are
            let realstart = self.expand_tics(packet.starttic);
            let realend = realstart + packet.cmds.len() as i32;

            // check for exiting the game
            if packet.flags & EXIT != 0 {
                if self.nodeingame[node] {
                    self.nodeingame[node] = false;
                    self.playeringame[player] = false;
                    tics.player_left(player);
                }
                continue;
            }

            // check for a remote game kill
            if packet.flags & KILL != 0 {
                return Err(NetError::Killed);
            }

            self.nodeforplayer[player] = node;

            // check for retransmit request
            if self.resendcount[node] <= 0 && packet.flags & RETRANSMIT != 0 {
                let from = self.expand_tics(packet.retransmitfrom);
                // What was never made can not be sent. The original ends
                // the game then.
                if (0..=self.maketic).contains(&from) {
                    self.resendto[node] = from;
                }
                self.resendcount[node] = RESENDCOUNT;
            } else {
                self.resendcount[node] -= 1;
            }

            // check for out of order / duplicated packet
            if realend <= self.nettics[node] {
                continue;
            }

            // check for a missed packet
            if realstart > self.nettics[node] {
                // stop processing until the other system resends the
                // missed tics
                self.remoteresend[node] = true;
                continue;
            }

            // update command store from the packet
            self.remoteresend[node] = false;
            let start = (self.nettics[node] - realstart) as usize;
            for cmd in &packet.cmds[start..] {
                self.netcmds[player][self.nettics[node] as usize % BACKUPTICS] = *cmd;
                self.nettics[node] += 1;
            }
        }
        Ok(())
    }

    /// `NetUpdate`: builds ticcmds for console player, sends out a
    /// packet
    fn net_update(&mut self, time: i32, tics: &mut impl Tics) -> Result<(), NetError> {
        // check time
        let nowtime = time / self.table.ticdup;
        let mut newtics = nowtime - self.gametime;
        self.gametime = nowtime;

        // (else there is nothing new to update)
        if newtics > 0 {
            if self.skiptics <= newtics {
                newtics -= self.skiptics;
                self.skiptics = 0;
            } else {
                self.skiptics -= newtics;
                newtics = 0;
            }

            // build new ticcmds for console player
            let gameticdiv = tics.gametic() / self.table.ticdup;
            for _ in 0..newtics {
                tics.process_events()?;
                if self.maketic - gameticdiv >= MAXAHEAD as i32 {
                    break; // can't hold any more
                }
                self.localcmds[self.maketic as usize % BACKUPTICS] =
                    tics.build_ticcmd(self.maketic);
                self.maketic += 1;
            }

            // send the packet to the other nodes
            for node in 0..self.table.numnodes {
                if self.nodeingame[node] {
                    self.send_tics(node);
                }
            }
        }

        // listen for other packets
        self.get_packets(tics)
    }

    fn send_tics(&mut self, node: usize) {
        // Of older ones there are no copies. The original ends the game
        // when it is asked for them.
        let realstart = self.resendto[node].max(self.maketic - BACKUPTICS as i32);
        self.resendto[node] = self.maketic - self.table.extratics as i32;
        let resend = self.remoteresend[node];
        let packet = Packet {
            flags: if resend { RETRANSMIT } else { 0 },
            retransmitfrom: if resend { self.nettics[node] as u8 } else { 0 },
            starttic: realstart as u8,
            player: self.table.consoleplayer as u8,
            cmds: (realstart..self.maketic)
                .map(|tic| self.localcmds[tic as usize % BACKUPTICS])
                .collect(),
        };
        self.send_packet(node, packet);
    }

    /// How many other computers are still in the game.
    pub fn others(&self) -> usize {
        (1..self.table.numnodes)
            .filter(|&node| self.nodeingame[node])
            .count()
    }

    /// The number of commands that have come from every computer.
    fn lowtic(&self) -> i32 {
        (0..self.table.numnodes)
            .filter(|&node| self.nodeingame[node])
            .map(|node| self.nettics[node])
            .min()
            .unwrap_or(i32::MAX)
    }

    /// `TryRunTics`: runs the tics that are due at `time`, a number of
    /// 1/35 seconds.
    ///
    /// The original waits in here for the other computers. This comes
    /// back with false in place of it: it is to be called again after a
    /// millisecond, with the time it is then, until it says true.
    pub fn try_run_tics(&mut self, time: i32, tics: &mut impl Tics) -> Result<bool, NetError> {
        let ticdup = self.table.ticdup;
        let Waiting {
            entertic,
            mut counts,
        } = match self.waiting.take() {
            Some(waiting) => {
                // don't stay in here forever -- give the menu a chance
                // to work
                if time / ticdup - waiting.entertic >= 20 {
                    tics.menu_ticker()?;
                    return Ok(true);
                }
                waiting
            }
            None => self.enter(time, tics)?,
        };

        // wait for new tics if needed
        if self.lowtic() < tics.gametic() / ticdup + counts {
            self.net_update(time, tics)?;
            if self.lowtic() < tics.gametic() / ticdup + counts {
                self.waiting = Some(Waiting { entertic, counts });
                return Ok(false);
            }
        }

        // run the count * ticdup dics
        while counts > 0 {
            counts -= 1;
            for i in 0..ticdup {
                let buf = (tics.gametic() / ticdup) as usize % BACKUPTICS;
                let mut cmds = self.netcmds.each_ref().map(|cmds| cmds[buf]);
                // modify command for duplicated tics
                if i != 0 {
                    for cmd in &mut cmds {
                        cmd.chatchar = 0;
                        if cmd.buttons & BT_SPECIAL != 0 {
                            cmd.buttons = 0;
                        }
                    }
                }
                tics.run_tic(&cmds)?;
            }
            self.net_update(time, tics)?; // check for new console commands
        }
        Ok(true)
    }

    /// The first part of `TryRunTics`: how many tics to run.
    fn enter(&mut self, time: i32, tics: &mut impl Tics) -> Result<Waiting, NetError> {
        // get real tics
        let entertic = time / self.table.ticdup;
        let realtics = entertic - self.oldentertics;
        self.oldentertics = entertic;

        // get available tics
        self.net_update(time, tics)?;
        let availabletics = self.lowtic() - tics.gametic() / self.table.ticdup;

        // decide how many tics to run
        let counts = if realtics < availabletics - 1 {
            realtics + 1
        } else {
            realtics.min(availabletics)
        }
        .max(1);

        self.frameon += 1;

        // ideally nettics[0] should be 1 - 3 tics above lowtic
        // if we are consistantly slower, speed up time
        let key = self.playeringame.iter().position(|&playing| playing);
        // the key player does not adapt
        if let Some(key) = key.filter(|&key| key != self.table.consoleplayer) {
            let keytics = self.nettics[self.nodeforplayer[key]];
            if self.nettics[0] <= keytics {
                self.gametime -= 1;
            }
            self.frameskip[self.frameon & 3] = self.oldnettics > keytics;
            self.oldnettics = self.nettics[0];
            if self.frameskip == [true; 4] {
                self.skiptics = 1;
            }
        }
        Ok(Waiting { entertic, counts })
    }

    /// Tells the others that this player leaves, as a round of
    /// `D_QuitNetGame` does. The original does it four times, with 1/70
    /// of a second between, since a packet can get lost.
    pub fn send_exit(&mut self) {
        for node in 1..self.table.numnodes {
            if self.nodeingame[node] {
                self.send_packet(node, self.exit_packet());
            }
        }
    }

    /// What [`NetGame::send_exit`] sends.
    pub fn exit_packet(&self) -> Packet {
        Packet {
            flags: EXIT,
            player: self.table.consoleplayer as u8,
            ..Packet::default()
        }
    }
}

impl Table {
    /// Whether a game can be played so.
    pub fn check(&self) -> Result<(), String> {
        if !(1..=MAXPLAYERS).contains(&self.numnodes) {
            return Err(format!("{} players: 1 to 4 can play", self.numnodes));
        }
        if self.consoleplayer >= self.numnodes {
            return Err(format!(
                "there is no player {} in a game of {}",
                self.consoleplayer + 1,
                self.numnodes
            ));
        }
        if !(1..=9).contains(&self.ticdup) {
            return Err(format!("-dup {}: it takes 1 to 9", self.ticdup));
        }
        Ok(())
    }
}
