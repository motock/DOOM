//! The network as the menus use it: it is opened when a player wants to
//! host or join a game and closed when that is over, and in between the
//! game goes on being drawn.
//!
//! Nothing here waits. [`Session::turn`] is called again and again, does
//! what the menus have asked for and what is due, and shows in them how
//! it stands. What goes wrong is said there too, and is no reason to end
//! the program.

use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::thread;

use super::game::NetGame;
use super::lobby::find::{Answerer, Finder, FINDPORT};
use super::lobby::host::{Host, HostSetup};
use super::lobby::join::{Joiner, Step};
use super::lobby::who::{Name, WadId};
use super::lobby::Agreed;
use super::running::Running;
use super::setup::Arbitration;
use super::udp::{address, Port, Udp};
use crate::doom::Doom;
use crate::menu::multiplayer::{Listed, Order, Waiting};

/// The time between two rounds of the start, two tics in milliseconds.
const ROUND: u32 = 57;
/// How long the start may take. All have said that they are there, so
/// it takes longer only when two of them can not reach each other.
const STARTTIME: u32 = 15_000;
/// How often something is said that nobody confirms.
const TIMES: usize = 4;

/// Where games are looked for and found.
#[derive(Clone, Debug)]
pub struct Places {
    /// The port at which a host is asked.
    pub find: u16,
    /// Whom a player asks who looks for games.
    pub ask: Vec<SocketAddrV4>,
}

impl Default for Places {
    /// The local network.
    fn default() -> Places {
        Places {
            find: FINDPORT,
            ask: vec![SocketAddrV4::new(Ipv4Addr::BROADCAST, FINDPORT)],
        }
    }
}

/// What the network is being used for.
enum State {
    /// Nothing: no port is open.
    Closed,
    /// The games there are, for the menu to join with.
    Looking {
        port: Port,
        finder: Finder,
    },
    /// The address of a host is being looked up, which can take a while.
    Resolving(Receiver<Result<SocketAddrV4, String>>),
    Hosting {
        port: Port,
        host: Host,
        /// Where others ask for games, if that port was free.
        questions: Option<(Port, Answerer)>,
    },
    Joining {
        port: Port,
        joiner: Joiner,
    },
    /// All are there, and the first player says what is played.
    Starting {
        running: Running,
        arbitration: Arbitration,
        since: u32,
        /// When the last round was.
        round: Option<u32>,
    },
    Playing(Running),
}

pub struct Session {
    wad: WadId,
    places: Places,
    state: State,
}

/// What becomes of a turn.
enum Next {
    /// Nothing else.
    Same,
    Go(State),
    /// There is no game, for this reason.
    Fail(String),
}

impl Session {
    pub fn new(wad: WadId, places: Places) -> Session {
        Session {
            wad,
            places,
            state: State::Closed,
        }
    }

    /// The game that is being played, if it was started here.
    pub fn running(&mut self) -> Option<&mut Running> {
        match &mut self.state {
            State::Playing(running) => Some(running),
            _ => None,
        }
    }

    /// Whether a port is open.
    pub fn open(&self) -> bool {
        !matches!(self.state, State::Closed | State::Resolving(_))
    }

    /// The port at which others ask for games, if this one is listed.
    pub fn find_port(&self) -> Option<u16> {
        match &self.state {
            State::Hosting {
                questions: Some((port, _)),
                ..
            } => port.number().ok(),
            _ => None,
        }
    }

    /// The port at which a game waits for others.
    pub fn host_port(&self) -> Option<u16> {
        match &self.state {
            State::Hosting { port, .. } => port.number().ok(),
            _ => None,
        }
    }

    /// Does what the menus ask for and what is due, at `now`, in
    /// milliseconds. Returns whether another game is there than before:
    /// what it has started to play is in `game.sounds`.
    pub fn turn(&mut self, doom: &mut Doom, now: u32) -> bool {
        match doom.menu.multiplayer.order.take() {
            Some(Order::Host { setup, port }) => self.host(doom, setup, port),
            Some(Order::Join(address)) => self.join(doom, address),
            Some(Order::Cancel) => self.stop(),
            Some(Order::Leave) => {
                self.end(doom, None);
                return true;
            }
            None => {}
        }

        let looks = doom.menu.looks_for_games();
        match (&self.state, looks) {
            (State::Closed, true) => self.look(doom),
            (State::Looking { .. }, false) => self.state = State::Closed,
            _ => {}
        }

        match self.go_on(doom, now) {
            Next::Same => false,
            Next::Go(State::Playing(running)) => {
                self.state = State::Closed;
                self.play(doom, running, now);
                true
            }
            Next::Go(state) => {
                self.state = state;
                false
            }
            Next::Fail(text) => {
                let playing = self.running().is_some();
                if playing {
                    self.end(doom, Some(&text));
                } else {
                    self.stop();
                    doom.menu.notice(&text);
                }
                playing
            }
        }
    }

    /// Ends the game that is being played and goes back to the title,
    /// with the reason if it is not that the player wanted it.
    pub fn end(&mut self, doom: &mut Doom, text: Option<&str>) {
        self.stop();
        doom.menu.multiplayer.playing = false;
        doom.leave_net_game();
        if let Some(text) = text {
            doom.menu.notice(text);
        }
    }

    /// Closes the port, after telling those who wait for this player.
    fn stop(&mut self) {
        match &mut self.state {
            State::Hosting { port, host, .. } => {
                for _ in 0..TIMES {
                    host.close(port);
                }
            }
            State::Joining { port, joiner } => {
                for _ in 0..TIMES {
                    joiner.leave(port);
                }
            }
            // A game says so itself when it is dropped.
            _ => {}
        }
        self.state = State::Closed;
    }

    fn look(&mut self, doom: &mut Doom) {
        // Any port will do, and without one, or without the right to ask
        // everybody, there is still the line for an address.
        let port = Port::open(0).and_then(|port| port.allow_broadcast().map(|()| port));
        match port {
            Ok(port) => {
                let finder = Finder::new(self.places.ask.clone());
                self.state = State::Looking { port, finder };
            }
            Err(err) => doom
                .menu
                .notice(&format!("could not look for games: {err}")),
        }
    }

    fn host(&mut self, doom: &mut Doom, setup: HostSetup, number: u16) {
        self.stop();
        match Port::open(number) {
            Ok(port) => {
                let questions = Port::open(self.places.find).ok();
                self.state = State::Hosting {
                    port,
                    host: Host::new(setup, self.wad),
                    questions: questions.map(|port| (port, Answerer::new())),
                };
            }
            Err(err) => doom
                .menu
                .notice(&format!("could not take UDP port {number}: {err}")),
        }
    }

    fn join(&mut self, doom: &mut Doom, name: String) {
        self.stop();
        doom.menu.show_waiting(Waiting {
            title: "JOINING".to_string(),
            note: name.clone(),
            ..Waiting::default()
        });
        let (sender, receiver) = channel();
        // It ends by itself when nobody waits for it any more.
        let asked = thread::Builder::new().spawn(move || {
            let _ = sender.send(address(&name));
        });
        match asked {
            Ok(_) => self.state = State::Resolving(receiver),
            Err(err) => doom.menu.notice(&format!("could not look it up: {err}")),
        }
    }

    fn play(&mut self, doom: &mut Doom, mut running: Running, now: u32) {
        match doom.enter_net_game(&running.table, &running.start) {
            Ok(()) => {
                running.began = tics(now);
                doom.menu.multiplayer.playing = true;
                self.state = State::Playing(running);
            }
            Err(err) => {
                drop(running);
                self.end(doom, Some(&err.to_string()));
            }
        }
    }

    /// What is due.
    fn go_on(&mut self, doom: &mut Doom, now: u32) -> Next {
        match &mut self.state {
            State::Closed => Next::Same,
            State::Looking { port, finder } => {
                if let Err(err) = finder.turn(port, now) {
                    return Next::Fail(format!("network: {err}"));
                }
                let listed = finder.found().iter().map(|found| Listed {
                    address: found.address(),
                    game: found.game,
                });
                doom.menu.set_games(listed.collect());
                Next::Same
            }
            State::Resolving(receiver) => match receiver.try_recv() {
                Err(TryRecvError::Empty) => Next::Same,
                Err(TryRecvError::Disconnected) => Next::Fail("could not look it up".to_string()),
                Ok(Err(err)) => Next::Fail(err),
                // The system chooses the port: the others are told it.
                Ok(Ok(host)) => match Port::open(0) {
                    Ok(port) => {
                        let name = Name::new(&doom.menu.multiplayer.name);
                        let joiner = Joiner::new(host, name, self.wad);
                        Next::Go(State::Joining { port, joiner })
                    }
                    Err(err) => Next::Fail(format!("could not take a UDP port: {err}")),
                },
            },
            State::Hosting {
                port,
                host,
                questions,
            } => {
                let number = port.number().unwrap_or_default();
                if let Some((questions, answerer)) = questions {
                    // When this fails, the game is not listed any more.
                    let _ = answerer.turn(questions, host.info(number), now);
                }
                let names = host.names().iter().map(Name::to_string).collect();
                match host.turn(port, now) {
                    Err(err) => Next::Fail(format!("network: {err}")),
                    Ok(Some(agreed)) => self.start(agreed, now),
                    Ok(None) => {
                        let wanted = host.info(number).wanted;
                        doom.menu.show_waiting(Waiting {
                            title: "WAITING FOR PLAYERS".to_string(),
                            names: filled(names, wanted),
                            note: match questions {
                                Some(_) => format!("PORT {number}"),
                                None => format!("PORT {number}, NOT LISTED"),
                            },
                        });
                        Next::Same
                    }
                }
            }
            State::Joining { port, joiner } => match joiner.turn(port, now) {
                Err(err) => Next::Fail(format!("network: {err}")),
                Ok(Step::Over(ending)) => Next::Fail(ending.to_string()),
                Ok(Step::Start(agreed)) => self.start(agreed, now),
                Ok(Step::Waiting) => {
                    if let Some(seen) = joiner.seen() {
                        let names = seen.names.iter().filter(|name| !name.is_empty());
                        doom.menu.show_waiting(Waiting {
                            title: "WAITING FOR PLAYERS".to_string(),
                            names: filled(names.map(Name::to_string).collect(), seen.wanted),
                            note: if joiner.starting() {
                                "STARTING...".to_string()
                            } else {
                                String::new()
                            },
                        });
                    }
                    Next::Same
                }
            },
            State::Starting {
                running,
                arbitration,
                since,
                round,
            } => {
                // The first player sends something in each round. The
                // others only listen.
                let first = running.table.consoleplayer == 0;
                if first && round.is_some_and(|round| now.wrapping_sub(round) < ROUND) {
                    return Next::Same;
                }
                *round = Some(now);
                match arbitration.round(&mut running.game, &mut running.start) {
                    Err(err) => Next::Fail(err.to_string()),
                    Ok(true) => self.started(),
                    Ok(false) if now.wrapping_sub(*since) >= STARTTIME => {
                        Next::Fail("not all players could be reached.".to_string())
                    }
                    Ok(false) => Next::Same,
                }
            }
            State::Playing(running) if running.game.others() == 0 => {
                Next::Fail("the others have left the game.".to_string())
            }
            State::Playing(_) => Next::Same,
        }
    }

    /// Goes from the lobby to the packets of the game, on the same port.
    fn start(&mut self, agreed: Agreed, now: u32) -> Next {
        let (State::Hosting { port, .. } | State::Joining { port, .. }) =
            std::mem::replace(&mut self.state, State::Closed)
        else {
            unreachable!("only a lobby leads to a game");
        };
        let table = agreed.table();
        let game = NetGame::new(table, Udp::over(port, agreed.others));
        Next::Go(State::Starting {
            running: Running::new(game, table, agreed.rules),
            arbitration: Arbitration::new(),
            since: now,
            round: None,
        })
    }

    fn started(&mut self) -> Next {
        match std::mem::replace(&mut self.state, State::Closed) {
            State::Starting { running, .. } => Next::Go(State::Playing(running)),
            state => Next::Go(state),
        }
    }
}

impl Drop for Session {
    /// The others are told when the program ends.
    fn drop(&mut self) {
        self.stop();
    }
}

/// The time in tics (`I_GetTime`).
fn tics(ms: u32) -> i32 {
    (ms as u64 * 35 / 1000) as i32
}

/// The names of those who are there, and nothing for each who is not.
fn filled(mut names: Vec<String>, wanted: u8) -> Vec<String> {
    names.resize(wanted as usize, String::new());
    names
}
