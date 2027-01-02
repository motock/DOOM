//! Packets over UDP, after `i_net.c`.
//!
//! As there, one port takes packets from anyone who can reach it, and a
//! player is known by the address of his computer alone. There is
//! nothing secret in a packet and no proof of who sent it.

use std::io::{self, ErrorKind};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, ToSocketAddrs, UdpSocket};

use super::game::Transport;
use super::lobby::Link;

/// The port of the game (`DOOMPORT`).
pub const DOOMPORT: u16 = 5029;
/// How many packets from strangers are thrown away at once.
const MAXSTRANGERS: usize = 64;
/// More than UDP can carry. Windows takes a packet that is longer than
/// the room for it as an error, so there is room for every one.
const MAXDATAGRAM: usize = 65536;

/// A port that takes packets from anyone, before the game has others to
/// name.
pub struct Port {
    socket: UdpSocket,
    /// Where a packet arrives.
    datagram: Vec<u8>,
}

impl Port {
    /// Takes the port on every address of this computer, or any port
    /// that is free for 0.
    pub fn open(port: u16) -> io::Result<Port> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?;
        socket.set_nonblocking(true)?;
        Ok(Port {
            socket,
            datagram: vec![0; MAXDATAGRAM],
        })
    }

    /// The port taken.
    pub fn number(&self) -> io::Result<u16> {
        Ok(self.socket.local_addr()?.port())
    }

    /// Lets packets go to all computers of the local network at once.
    pub fn allow_broadcast(&self) -> io::Result<()> {
        self.socket.set_broadcast(true)
    }

    /// The next packet, or nothing for one with no IPv4 address.
    fn next(&mut self) -> io::Result<Option<(SocketAddrV4, &[u8])>> {
        match self.socket.recv_from(&mut self.datagram)? {
            (length, SocketAddr::V4(from)) => Ok(Some((from, &self.datagram[..length]))),
            (_, SocketAddr::V6(_)) => Ok(None),
        }
    }
}

impl Link for Port {
    fn send(&mut self, to: SocketAddrV4, packet: &[u8]) {
        // One that can not be sent is one more that got lost: whoever
        // wants something asks again.
        let _ = self.socket.send_to(packet, to);
    }

    fn receive(&mut self, buffer: &mut [u8]) -> io::Result<Option<(SocketAddrV4, usize)>> {
        for _ in 0..MAXSTRANGERS {
            match self.next() {
                Ok(Some((from, packet))) => {
                    let kept = packet.len().min(buffer.len());
                    buffer[..kept].copy_from_slice(&packet[..kept]);
                    return Ok(Some((from, packet.len())));
                }
                Ok(None) => {}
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

/// The network, with the addresses of the other computers.
pub struct Udp {
    port: Port,
    /// Of node 1 and the ones after it.
    others: Vec<SocketAddrV4>,
}

impl Udp {
    /// `I_InitNetwork`: takes the port on every address of this
    /// computer.
    pub fn open(port: u16, others: Vec<SocketAddrV4>) -> io::Result<Udp> {
        Ok(Udp::over(Port::open(port)?, others))
    }

    /// Goes on with a port that is open: the others know this computer
    /// by it.
    pub fn over(port: Port, others: Vec<SocketAddrV4>) -> Udp {
        Udp { port, others }
    }

    /// The port taken, for when it was left to the system with 0.
    pub fn port(&self) -> io::Result<u16> {
        self.port.number()
    }

    /// Who a packet is from. The C game sends from another port than it
    /// listens on, so one from a port nobody has is from the first
    /// computer with that address.
    fn node(&self, from: SocketAddrV4) -> Option<usize> {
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
        // The original does not look whether it was sent either.
        self.port.send(self.others[node - 1], packet);
    }

    fn receive(&mut self, buffer: &mut [u8]) -> io::Result<Option<(usize, usize)>> {
        for _ in 0..MAXSTRANGERS {
            let Some((from, length)) = self.port.receive(buffer)? else {
                return Ok(None);
            };
            // (else somebody is sending us something)
            if let Some(node) = self.node(from) {
                return Ok(Some((node, length)));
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
