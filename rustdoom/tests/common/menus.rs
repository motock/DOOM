//! Computers whose players use the menus, on this one's own network.

use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::{Duration, Instant};

use rustdoom::doom::Doom;
use rustdoom::game::{Event, KEY_DOWNARROW, KEY_RIGHTARROW};
use rustdoom::menu::{MenuId, KEY_BACKSPACE, KEY_ENTER, KEY_ESCAPE};
use rustdoom::net::lobby::who::WadId;
use rustdoom::net::session::{Places, Session};
use rustdoom::net::udp::Port;
use rustdoom::play::GameMode;
use rustdoom::wad::Wad;

use super::wires::Traced;

/// No test takes a tenth of it: one that does not end fails.
const TIME: Duration = Duration::from_secs(60);

pub struct Player<'a> {
    pub doom: Doom<'a>,
    pub session: Session,
    /// The clock of this computer, in milliseconds. It is faster than a
    /// real one.
    pub ms: u32,
    /// A line for each tic of a network game.
    pub trace: Vec<String>,
}

/// A computer that looks for games at this port, and listens at any.
pub fn places(find: Option<u16>) -> Places {
    let here = |port| SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
    Places {
        find: 0,
        ask: find.map(here).into_iter().collect(),
    }
}

impl<'a> Player<'a> {
    pub fn new(wad: &'a Wad, places: Places) -> Player<'a> {
        Player::with(wad, places, WadId::new(wad, "doom1.wad"))
    }

    /// One who says that he has this WAD file.
    pub fn with(wad: &'a Wad, places: Places, id: WadId) -> Player<'a> {
        let mut doom = Doom::new(wad, GameMode::Shareware).unwrap();
        doom.menu.offer_multiplayer(wad);
        doom.tick().unwrap();
        Player {
            doom,
            session: Session::new(id, places),
            ms: 0,
            trace: Vec::new(),
        }
    }

    /// A turn of the program's loop, in which nothing waits.
    pub fn turn(&mut self) {
        self.ms += 5;
        self.session.turn(&mut self.doom, self.ms);
        let Some(running) = self.session.running() else {
            self.doom.tick().unwrap();
            return;
        };
        let time = (self.ms * 35 / 1000) as i32 - running.began;
        let mut traced = Traced(&mut self.doom, &mut self.trace);
        let run = running.game.try_run_tics(time, &mut traced);
        if let Err(err) = run {
            self.session.end(&mut self.doom, Some(&err.to_string()));
        }
    }

    pub fn press(&mut self, keys: &[usize]) {
        for &key in keys {
            self.doom.post_event(Event::KeyDown(key));
            self.turn();
        }
    }

    pub fn type_text(&mut self, text: &str) {
        for c in text.bytes() {
            self.press(&[c as usize]);
        }
    }

    /// From the title to the menu for playing with others, and on.
    fn multiplayer(&mut self, item: u8) {
        self.press(&[KEY_ESCAPE, b'm' as usize, KEY_ENTER]);
        self.press(&[item as usize, KEY_ENTER]);
    }

    /// Takes the skull to a line of the host's menu.
    fn line(&mut self, line: usize) {
        for _ in 0..6 {
            if self.doom.menu.position() == (MenuId::Host, line) {
                return;
            }
            self.press(&[KEY_DOWNARROW]);
        }
        panic!("the host's menu is not up");
    }

    /// Hosts a deathmatch of so many players on E1M1 at a port that is
    /// free, and returns it.
    pub fn host(&mut self, players: usize) -> u16 {
        self.multiplayer(b'h');
        self.line(0);
        self.press(&[KEY_RIGHTARROW]);
        self.line(1);
        for _ in 2..players {
            self.press(&[KEY_RIGHTARROW]);
        }
        for _ in 0..10 {
            // Somebody else may have it a moment later.
            let port = Port::open(0).unwrap().number().unwrap();
            self.host_at(port);
            if self.session.host_port() == Some(port) {
                return port;
            }
            // Away with the message, and to the menu again.
            self.press(&[b' ' as usize, b'h' as usize, KEY_ENTER]);
        }
        panic!("no port is free");
    }

    /// Types the port and starts, in the host's menu.
    pub fn host_at(&mut self, port: u16) {
        self.line(4);
        self.press(&[KEY_ENTER]);
        self.press(&[KEY_BACKSPACE; 5]);
        self.type_text(&port.to_string());
        self.press(&[KEY_ENTER, KEY_DOWNARROW, KEY_ENTER]);
        self.turn();
    }

    /// Opens the menu to join with.
    pub fn look(&mut self) {
        self.multiplayer(b'j');
    }

    /// Types an address and joins.
    pub fn join(&mut self, address: &str) {
        self.look();
        self.press(&[KEY_ENTER]);
        self.type_text(address);
        self.press(&[KEY_ENTER]);
    }

    pub fn menu(&self) -> MenuId {
        self.doom.menu.position().0
    }

    /// Whether a message tells him something, with the menu behind it.
    pub fn told(&self) -> bool {
        self.doom.menu.message_shown() && self.menu() == MenuId::Multiplayer
    }
}

/// Lets the time go by for all until something is so.
pub fn until(players: &mut [&mut Player], what: &str, done: impl Fn(&[&mut Player]) -> bool) {
    let begin = Instant::now();
    while !done(players) {
        assert!(begin.elapsed() < TIME, "{what} did not happen");
        for player in players.iter_mut() {
            player.turn();
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Two who play together, the first as the host.
pub fn two(wad: &Wad) -> [Player<'_>; 2] {
    let mut host = Player::new(wad, places(None));
    let port = host.host(2);
    let mut other = Player::new(wad, places(None));
    other.join(&format!("127.0.0.1;{port}"));
    until(&mut [&mut host, &mut other], "the game", |players| {
        players.iter().all(|player| player.trace.len() > 20)
    });
    [host, other]
}
