//! A network that loses, doubles, delays and mixes up packets, always in
//! the same way, for those who find each other before a game.

use std::cell::RefCell;
use std::io;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::rc::Rc;

use rustdoom::net::lobby::host::{Host, HostSetup};
use rustdoom::net::lobby::join::{Joiner, Step};
use rustdoom::net::lobby::who::{Name, WadId};
use rustdoom::net::lobby::{Agreed, Link};
use rustdoom::net::packet::{Packet, SETUP};
use rustdoom::net::setup::NetStart;
use rustdoom::play::Skill;

use super::wires::Trouble;

pub const RULES: NetStart = NetStart {
    skill: Skill::Hard,
    episode: 1,
    map: 7,
    deathmatch: 1,
    nomonsters: false,
    respawn: false,
};

pub fn wad() -> WadId {
    WadId {
        name: Name::new("DOOM1.WAD"),
        sum: 1,
    }
}

/// A computer at home.
pub fn lan(last: u8) -> SocketAddrV4 {
    SocketAddrV4::new(Ipv4Addr::new(192, 168, 0, last), 50000)
}

/// What is on its way: when it arrives, from whom, to whom.
type Flying = (u32, SocketAddrV4, SocketAddrV4, Vec<u8>);

pub struct Air {
    trouble: Trouble,
    random: u32,
    pub ms: u32,
    flying: Vec<Flying>,
}

impl Air {
    fn below(&mut self, limit: u32) -> u32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        (self.random >> 8) % limit
    }

    fn one_in(&mut self, many: u32) -> bool {
        many != 0 && self.below(many) == 0
    }
}

/// One computer's way to the others.
pub struct Radio {
    pub air: Rc<RefCell<Air>>,
    pub address: SocketAddrV4,
}

impl Link for Radio {
    fn send(&mut self, to: SocketAddrV4, packet: &[u8]) {
        let air = &mut *self.air.borrow_mut();
        let times = if air.one_in(air.trouble.lost) {
            0
        } else if air.one_in(air.trouble.doubled) {
            2
        } else {
            1
        };
        for _ in 0..times {
            let arrives = air.ms + air.below(air.trouble.delay + 1);
            let packet = packet.to_vec();
            air.flying.push((arrives, self.address, to, packet));
        }
    }

    fn receive(&mut self, buffer: &mut [u8]) -> io::Result<Option<(SocketAddrV4, usize)>> {
        let air = &mut *self.air.borrow_mut();
        let ms = air.ms;
        let next = air
            .flying
            .iter()
            .position(|&(arrives, _, to, _)| to == self.address && arrives <= ms);
        Ok(next.map(|next| {
            let (_, from, _, packet) = air.flying.remove(next);
            buffer[..packet.len()].copy_from_slice(&packet);
            (from, packet.len())
        }))
    }
}

/// A host and those who join him, each with what has become of it.
pub struct Party {
    pub air: Rc<RefCell<Air>>,
    pub host: Host,
    pub radio: Radio,
    pub agreed: Option<Agreed>,
    pub joiners: Vec<(Joiner, Radio, Step)>,
}

impl Party {
    pub fn new(players: usize, trouble: Trouble, seed: u32) -> Party {
        let air = Rc::new(RefCell::new(Air {
            trouble,
            random: seed.wrapping_mul(0x9e37_79b9) | 1,
            ms: 0,
            flying: Vec::new(),
        }));
        let setup = HostSetup {
            name: Name::new("HOST"),
            rules: RULES,
            players,
        };
        Party {
            host: Host::new(setup, wad()),
            radio: Radio {
                air: air.clone(),
                address: lan(1),
            },
            agreed: None,
            joiners: Vec::new(),
            air,
        }
    }

    /// Another player comes, at the address [`lan`] of this number.
    pub fn join(&mut self, last: u8) {
        let name = Name::new(&format!("JOINER {last}"));
        let radio = Radio {
            air: self.air.clone(),
            address: lan(last),
        };
        let joiner = Joiner::new(lan(1), name, wad());
        self.joiners.push((joiner, radio, Step::Waiting));
    }

    /// Ten milliseconds for everybody. A host who has agreed with the
    /// others tells them what is played, as the game itself does.
    pub fn turn(&mut self) {
        let ms = {
            let mut air = self.air.borrow_mut();
            air.ms += 10;
            air.ms
        };
        match &self.agreed {
            None => self.agreed = self.host.turn(&mut self.radio, ms).unwrap(),
            Some(agreed) if ms % 60 == 0 => {
                let setup = Packet {
                    flags: SETUP,
                    ..Packet::default()
                };
                for &other in &agreed.others {
                    self.radio.send(other, &setup.to_bytes());
                }
            }
            Some(_) => {}
        }
        for (joiner, radio, step) in &mut self.joiners {
            if *step == Step::Waiting {
                *step = joiner.turn(radio, ms).unwrap();
            }
        }
    }

    /// The time goes by.
    pub fn wait(&mut self, ms: u32) {
        for _ in 0..ms / 10 {
            self.turn();
        }
    }

    /// Until nobody waits any more, or for so long.
    pub fn settle(&mut self, ms: u32) {
        for _ in 0..ms / 10 {
            if self
                .joiners
                .iter()
                .all(|(_, _, step)| *step != Step::Waiting)
            {
                return;
            }
            self.turn();
        }
    }
}
