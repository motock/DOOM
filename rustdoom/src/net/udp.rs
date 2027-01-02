//! Packets over UDP, after `i_net.c`.
//!
//! As there, one port takes packets from anyone who can reach it, and a
//! player is known by the address of his computer alone. There is
//! nothing secret in a packet and no proof of who sent it.

use std::io::{self, ErrorKind};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, ToSocketAddrs, UdpSocket};

use super::game::Transport;

/// The port of the game (`DOOMPORT`).
pub const DOOMPORT: u16 = 5029;
/// How many packets from strangers are thrown away at once.
const MAXSTRANGERS: usize = 64;
/// More than UDP can carry. Windows takes a packet that is longer than
/// the room for it as an error, so there is room for every one.
const MAXDATAGRAM: usize = 65536;

/// The network, with the addresses of the other computers.
pub struct Udp {
    socket: UdpSocket,
    /// Of node 1 and the ones after it.
    others: Vec<SocketAddrV4>,
    /// Where a packet arrives.
    datagram: Vec<u8>,
}

impl Udp {
    /// `I_InitNetwork`: takes the port on every address of this
    /// computer.
    pub fn open(port: u16, others: Vec<SocketAddrV4>) -> io::Result<Udp> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?;
        socket.set_nonblocking(true)?;
        Ok(Udp {
            socket,
            others,
            datagram: vec![0; MAXDATAGRAM],
        })
    }

    /// The port taken, for when it was left to the system with 0.
    pub fn port(&self) -> io::Result<u16> {
        Ok(self.socket.local_addr()?.port())
    }

    /// Who a packet is from. The C game sends from another port than it
    /// listens on, so one from a port nobody has is from the first
    /// computer with that address.
    fn node(&self, from: SocketAddr) -> Option<usize> {
        let SocketAddr::V4(from) = from else {
            return None;
        };
        let others = &self.others;
        others
            .iter()
            .position(|other| *other == from)
            .or_else(|| others.iter().position(|other| other.ip() == from.ip()))
            .map(|i| i + 1)
    }
}

impl Transport for Udp {
    fn send(&mut self, node: usize, packet: &[u8]) {
        // One that can not be sent is one more that got lost: the
        // original does not look either.
        let _ = self.socket.send_to(packet, self.others[node - 1]);
    }

    fn receive(&mut self, buffer: &mut [u8]) -> io::Result<Option<(usize, usize)>> {
        for _ in 0..MAXSTRANGERS {
            match self.socket.recv_from(&mut self.datagram) {
                Ok((length, from)) => {
                    // (else somebody is sending us something)
                    if let Some(node) = self.node(from) {
                        let kept = length.min(buffer.len());
                        buffer[..kept].copy_from_slice(&self.datagram[..kept]);
                        return Ok(Some((node, length)));
                    }
                }
                Err(err) => match err.kind() {
                    ErrorKind::WouldBlock => return Ok(None),
                    // Some systems tell here that a packet we sent
                    // found nobody.
                    ErrorKind::ConnectionRefused
                    | ErrorKind::ConnectionReset
                    | ErrorKind::Interrupted => {}
                    _ => return Err(err),
                },
            }
        }
        Ok(None)
    }
}

/// The address of a computer named on the command line, as `name` or
/// `name:port`.
pub fn address(name: &str) -> Result<SocketAddrV4, String> {
    let (host, port) = match name.rsplit_once(':') {
        Some((host, port)) => {
            let port = port.parse().ok().filter(|&port| port != 0);
            (host, port.ok_or(format!("{name}: no such port"))?)
        }
        None => (name, DOOMPORT),
    };
    // Windows takes no name as this computer.
    if host.is_empty() {
        return Err(format!("couldn't find a computer: {name:?} names none"));
    }
    (host, port)
        .to_socket_addrs()
        .map_err(|err| format!("couldn't find {host}: {err}"))?
        .find_map(|address| match address {
            SocketAddr::V4(address) => Some(address),
            SocketAddr::V6(_) => None,
        })
        .ok_or(format!("couldn't find {host}: it has no IPv4 address"))
}
