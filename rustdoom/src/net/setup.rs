//! The start of a network game, after `D_ArbitrateNetStart`: the first
//! player tells the others what is played.

use super::game::{NetError, NetGame, Transport, MAXNETNODES};
use super::packet::{Packet, SETUP};
use crate::game::VERSION;
use crate::play::Skill;

/// How many packets the first player takes in a round. The original takes
/// ten, of which the first is always its own.
const TAKEN: usize = 9;

/// What is played. A packet has room for these and no more: fast
/// monsters, for one, are not in it.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct NetStart {
    pub skill: Skill,
    pub episode: i32,
    pub map: i32,
    /// 0 for none, 1 for deathmatch, 2 for the later rules.
    pub deathmatch: i32,
    pub nomonsters: bool,
    pub respawn: bool,
}

impl NetStart {
    fn packet(&self) -> Packet {
        Packet {
            flags: SETUP,
            retransmitfrom: self.skill as u8
                | (self.respawn as u8) << 4
                | (self.nomonsters as u8) << 5
                | (self.deathmatch as u8) << 6,
            starttic: self.episode.wrapping_mul(64).wrapping_add(self.map) as u8,
            player: VERSION,
            cmds: Vec::new(),
        }
    }

    /// What the packet says. The original goes on with a skill above 4;
    /// here it is an error.
    fn from_packet(packet: &Packet) -> Result<NetStart, NetError> {
        if packet.player != VERSION {
            return Err(NetError::Version);
        }
        let options = packet.retransmitfrom;
        let skill = match options & 15 {
            0 => Skill::Baby,
            1 => Skill::Easy,
            2 => Skill::Medium,
            3 => Skill::Hard,
            4 => Skill::Nightmare,
            other => return Err(NetError::Skill(other)),
        };
        Ok(NetStart {
            skill,
            episode: (packet.starttic >> 6) as i32,
            map: (packet.starttic & 0x3f) as i32,
            deathmatch: (options >> 6) as i32,
            nomonsters: options & 0x20 != 0,
            respawn: options & 0x10 != 0,
        })
    }

    /// Whether a packet can say it: the episode has two bits.
    pub fn check(&self) -> Result<(), String> {
        if !(1..=3).contains(&self.episode) {
            return Err(format!(
                "episode {} can not be played in a network game",
                self.episode
            ));
        }
        if !(1..=32).contains(&self.map) {
            return Err(format!("there is no map {}", self.map));
        }
        Ok(())
    }
}

/// The start of a game under way.
pub struct Arbitration {
    /// Who has sent anything, by the number in their packets.
    gotinfo: [bool; MAXNETNODES],
}

impl Arbitration {
    pub fn new() -> Arbitration {
        Arbitration {
            gotinfo: [false; MAXNETNODES],
        }
    }

    /// One round of `D_ArbitrateNetStart`, to be called every two tics
    /// until it says true. The first player's `start` goes to all the
    /// others, and theirs becomes it.
    pub fn round<T: Transport>(
        &mut self,
        net: &mut NetGame<T>,
        start: &mut NetStart,
    ) -> Result<bool, NetError> {
        if net.table.consoleplayer != 0 {
            // listen for setup info from key player
            return match net.get_packet()? {
                Some((_, packet)) if packet.flags & SETUP != 0 => {
                    *start = NetStart::from_packet(&packet)?;
                    Ok(true)
                }
                _ => Ok(false),
            };
        }

        // key player, send the setup info
        for node in 1..net.table.numnodes {
            net.send_packet(node, start.packet());
        }
        for _ in 0..TAKEN {
            let Some((_, packet)) = net.get_packet()? else {
                break;
            };
            // Whoever sends anything else has started. The original
            // writes outside of its array for a number of 8 or more.
            if let Some(got) = self.gotinfo.get_mut((packet.player & 0x7f) as usize) {
                *got = true;
            }
        }
        let all = (1..net.table.numnodes).all(|node| self.gotinfo.get(node) == Some(&true));
        Ok(all)
    }
}

impl Default for Arbitration {
    fn default() -> Arbitration {
        Arbitration::new()
    }
}
