//! Computers in a network game joined by wires that lose, double, delay
//! and mix up packets, always in the same way.

use std::cell::RefCell;
use std::io;
use std::rc::Rc;

use rustdoom::doom::Doom;
use rustdoom::net::game::{NetError, NetGame, Table, Tics, Transport};
use rustdoom::net::setup::NetStart;
use rustdoom::play::player::{TicCmd, MAXPLAYERS};
use rustdoom::play::GameMode;
use rustdoom::wad::Wad;

/// What the wires do to packets, each to one in so many; 0 for none.
#[derive(Copy, Clone, Default)]
pub struct Trouble {
    pub lost: u32,
    pub doubled: u32,
    /// The most milliseconds one is on its way.
    pub delay: u32,
}

/// The packets on their way.
pub struct Wires {
    trouble: Trouble,
    random: u32,
    pub ms: u32,
    /// When it arrives, from whom, to whom.
    flying: Vec<(u32, usize, usize, Vec<u8>)>,
    /// How many have been sent.
    pub sent: usize,
}

impl Wires {
    fn random(&mut self, below: u32) -> u32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random % below
    }

    fn one_in(&mut self, many: u32) -> bool {
        many != 0 && self.random(many) == 0
    }
}

/// The end of the wires at one computer.
pub struct End {
    wires: Rc<RefCell<Wires>>,
    computer: usize,
}

/// The number that computer `a` has for `b`: its own is 0, and the
/// others follow in order, as `traces/duel.sh` names them.
fn node(a: usize, b: usize) -> usize {
    if b < a {
        b + 1
    } else {
        b
    }
}

impl Transport for End {
    fn send(&mut self, to: usize, packet: &[u8]) {
        let wires = &mut *self.wires.borrow_mut();
        wires.sent += 1;
        let to = if to <= self.computer { to - 1 } else { to };
        let times = if wires.one_in(wires.trouble.lost) {
            0
        } else if wires.one_in(wires.trouble.doubled) {
            2
        } else {
            1
        };
        for _ in 0..times {
            let arrives = wires.ms + wires.random(wires.trouble.delay + 1);
            let packet = packet.to_vec();
            wires.flying.push((arrives, self.computer, to, packet));
        }
    }

    fn receive(&mut self, buffer: &mut [u8]) -> io::Result<Option<(usize, usize)>> {
        let wires = &mut *self.wires.borrow_mut();
        let next = wires
            .flying
            .iter()
            .position(|&(arrives, _, to, _)| to == self.computer && arrives <= wires.ms);
        Ok(next.map(|next| {
            let (_, from, _, packet) = wires.flying.remove(next);
            buffer[..packet.len()].copy_from_slice(&packet);
            (node(self.computer, from), packet.len())
        }))
    }
}

/// One of the computers. It keeps a line of the trace for each tic.
pub struct Computer<'a> {
    pub doom: Doom<'a>,
    pub net: NetGame<End>,
    pub trace: Vec<String>,
}

/// A game and its trace.
pub struct Traced<'a, 'b>(pub &'b mut Doom<'a>, pub &'b mut Vec<String>);

impl Tics for Traced<'_, '_> {
    fn gametic(&self) -> i32 {
        self.0.gametic()
    }

    fn process_events(&mut self) -> Result<(), NetError> {
        Tics::process_events(self.0)
    }

    fn build_ticcmd(&mut self, maketic: i32) -> TicCmd {
        self.0.build_ticcmd(maketic)
    }

    fn menu_ticker(&mut self) -> Result<(), NetError> {
        self.0.menu_ticker()
    }

    fn run_tic(&mut self, cmds: &[TicCmd; MAXPLAYERS]) -> Result<(), NetError> {
        let gametic = self.gametic();
        Tics::run_tic(self.0, cmds)?;
        let world = self.0.game.world.as_ref().unwrap();
        self.1.push(world.trace_line(gametic));
        Ok(())
    }

    fn player_left(&mut self, player: usize) {
        self.0.player_left(player);
    }
}

impl Computer<'_> {
    /// A turn of the main loop at `ms` milliseconds, in which the game
    /// does not wait.
    pub fn turn(&mut self, ms: u32) -> Result<(), NetError> {
        let mut traced = Traced(&mut self.doom, &mut self.trace);
        self.net
            .try_run_tics((ms * 35 / 1000) as i32, &mut traced)
            .map(|_| ())
    }
}

/// So many computers that start a game together.
pub fn computers<'a>(
    wad: &'a Wad,
    count: usize,
    start: &NetStart,
    ticdup: i32,
    trouble: Trouble,
) -> (Rc<RefCell<Wires>>, Vec<Computer<'a>>) {
    let wires = Rc::new(RefCell::new(Wires {
        trouble,
        random: 1,
        ms: 0,
        flying: Vec::new(),
        sent: 0,
    }));
    let computers = (0..count)
        .map(|computer| {
            let table = Table {
                consoleplayer: computer,
                numnodes: count,
                ticdup,
                extratics: false,
            };
            let mut doom = Doom::new(wad, GameMode::Shareware).unwrap();
            doom.start_net_game(&table, start).unwrap();
            let end = End {
                wires: wires.clone(),
                computer,
            };
            Computer {
                doom,
                net: NetGame::new(table, end),
                trace: Vec::new(),
            }
        })
        .collect();
    (wires, computers)
}
