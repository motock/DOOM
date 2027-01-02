//! The packets of a network game (`doomdata_t`): eight bytes and then
//! eight for each tic, the numbers of more than a byte with the high
//! byte first.
//!
//! What comes from the network is not to be trusted. Anything that is
//! not a whole packet is refused here, and no part of it is looked at.

use crate::play::player::TicCmd;

/// How many tics a packet can hold, and how many are kept
/// (`BACKUPTICS`).
pub const BACKUPTICS: usize = 12;

/// `NCMD_EXIT`: the player leaves the game.
pub const EXIT: u32 = 0x8000_0000;
/// `NCMD_RETRANSMIT`: `retransmitfrom` says which tic was missed.
pub const RETRANSMIT: u32 = 0x4000_0000;
/// `NCMD_SETUP`: what game is to be played.
pub const SETUP: u32 = 0x2000_0000;
/// `NCMD_KILL`: the game is to end.
pub const KILL: u32 = 0x1000_0000;
/// `NCMD_CHECKSUM`: the place of a sum over the packet. The C game has
/// it only under DOS and sends and expects 0 (`NetbufferChecksum`).
const CHECKSUM: u32 = 0x0fff_ffff;

const HEADERSIZE: usize = 8;
const TICSIZE: usize = 8;

/// The longest packet there is.
pub const MAXPACKET: usize = HEADERSIZE + BACKUPTICS * TICSIZE;

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Packet {
    /// [`EXIT`], [`RETRANSMIT`], [`SETUP`] and [`KILL`]
    pub flags: u32,
    /// Only valid with [`RETRANSMIT`].
    pub retransmitfrom: u8,
    /// The low byte of the number of the first tic.
    pub starttic: u8,
    pub player: u8,
    /// At most [`BACKUPTICS`].
    pub cmds: Vec<TicCmd>,
}

impl Packet {
    pub fn to_bytes(&self) -> Vec<u8> {
        debug_assert!(self.cmds.len() <= BACKUPTICS);
        let mut bytes = Vec::with_capacity(HEADERSIZE + self.cmds.len() * TICSIZE);
        bytes.extend(self.flags.to_be_bytes());
        bytes.extend([
            self.retransmitfrom,
            self.starttic,
            self.player,
            self.cmds.len() as u8,
        ]);
        for cmd in &self.cmds {
            bytes.extend([cmd.forwardmove as u8, cmd.sidemove as u8]);
            bytes.extend(cmd.angleturn.to_be_bytes());
            bytes.extend(cmd.consistancy.to_be_bytes());
            bytes.extend([cmd.chatchar, cmd.buttons]);
        }
        bytes
    }

    /// `None` for anything but a whole packet: one cut short or with
    /// something after its end, one of more tics than there is room
    /// for, or one with a sum, from a game that could not read ours.
    pub fn parse(bytes: &[u8]) -> Option<Packet> {
        let (header, tics) = bytes.split_first_chunk::<HEADERSIZE>()?;
        let [a, b, c, d, retransmitfrom, starttic, player, numtics] = *header;
        let flags = u32::from_be_bytes([a, b, c, d]);
        let numtics = numtics as usize;
        if numtics > BACKUPTICS || tics.len() != numtics * TICSIZE || flags & CHECKSUM != 0 {
            return None;
        }
        let cmds = tics
            .as_chunks::<TICSIZE>()
            .0
            .iter()
            .map(
                |&[forward, side, t0, t1, c0, c1, chatchar, buttons]| TicCmd {
                    forwardmove: forward as i8,
                    sidemove: side as i8,
                    angleturn: i16::from_be_bytes([t0, t1]),
                    consistancy: i16::from_be_bytes([c0, c1]),
                    chatchar,
                    buttons,
                },
            )
            .collect();
        Some(Packet {
            flags,
            retransmitfrom,
            starttic,
            player,
            cmds,
        })
    }
}
