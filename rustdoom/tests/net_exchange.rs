//! Follows the exchange of packets through a bad network, call by call.
//!
//! `tests/net/exchange.txt` was written by `traces/exchange.sh`, which
//! runs `d_net.c` of the C game with a made up clock and made up other
//! players. It has a line for each thing `d_net.c` asked for, in order:
//! the packets that came and the ones it sent, the commands it had
//! built, the tics it ran and with what, and how long it slept. Here
//! the same is asked for and given.

use std::io;

use rustdoom::net::game::{NetError, NetGame, Table, Tics, Transport};
use rustdoom::net::packet::Packet;
use rustdoom::play::player::{TicCmd, MAXPLAYERS};

/// What is left of the C game's lines.
struct Script(std::cell::RefCell<std::iter::Peekable<std::str::Lines<'static>>>);

impl Script {
    /// The lines of one game, and how it was set up.
    fn new(name: &str) -> (Script, Table) {
        let all = include_str!("net/exchange.txt");
        let header = format!("game {name} ");
        let game = &all[all.find(&header).unwrap() + header.len()..];
        let game = &game[..game.find("\ngame ").unwrap_or(game.len())];
        let mut lines = game.lines().peekable();
        let numbers: Vec<usize> = lines
            .next()
            .unwrap()
            .split(' ')
            .map(|number| number.parse().unwrap())
            .collect();
        let table = Table {
            consoleplayer: numbers[0],
            numnodes: numbers[1],
            ticdup: numbers[2] as i32,
            extratics: numbers[3] != 0,
        };
        (Script(lines.into()), table)
    }

    fn next(&self) -> &'static str {
        self.0.borrow_mut().next().unwrap()
    }

    /// The rest of the next line, if it begins with `word`.
    fn take(&self, word: &str) -> Option<&'static str> {
        let mut lines = self.0.borrow_mut();
        let rest = lines.peek()?.strip_prefix(word)?;
        lines.next();
        Some(rest.trim_start())
    }

    fn expect(&self, ours: &str) {
        assert_eq!(ours, self.next());
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn bytes(hex: &str) -> Vec<u8> {
    (0..hex.len() / 2)
        .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

/// A command as its bytes in a packet.
fn command(cmd: &TicCmd) -> String {
    let packet = Packet {
        cmds: vec![*cmd],
        ..Packet::default()
    };
    hex(&packet.to_bytes()[8..])
}

struct Wire<'a>(&'a Script);

impl Transport for Wire<'_> {
    fn send(&mut self, node: usize, packet: &[u8]) {
        self.0.expect(&format!("send {node} {}", hex(packet)));
    }

    fn receive(&mut self, buffer: &mut [u8]) -> io::Result<Option<(usize, usize)>> {
        if let Some(node) = self.0.take("bad") {
            // One byte short of a header.
            return Ok(Some((node.parse().unwrap(), 7)));
        }
        let Some(get) = self.0.take("get") else {
            self.0.expect("none");
            return Ok(None);
        };
        let (node, packet) = get.split_once(' ').unwrap();
        let packet = bytes(packet);
        buffer[..packet.len()].copy_from_slice(&packet);
        Ok(Some((node.parse().unwrap(), packet.len())))
    }
}

/// The game round `d_net.c` as `traces/exchange.c` has it.
struct Around<'a> {
    script: &'a Script,
    consoleplayer: usize,
    gametic: i32,
    playeringame: [bool; MAXPLAYERS],
}

impl Tics for Around<'_> {
    fn gametic(&self) -> i32 {
        self.gametic
    }

    fn process_events(&mut self) -> Result<(), NetError> {
        self.script.expect("events");
        Ok(())
    }

    fn build_ticcmd(&mut self, maketic: i32) -> TicCmd {
        self.script.expect(&format!("build {maketic}"));
        // `Command`
        let every = |tics: i32, byte: u8| if maketic % tics == 0 { byte } else { 0 };
        TicCmd {
            forwardmove: maketic as i8,
            sidemove: self.consoleplayer as i8,
            angleturn: (maketic * 257) as i16,
            consistancy: -maketic as i16,
            chatchar: every(5, b'a' + self.consoleplayer as u8),
            buttons: every(7, 128 | self.consoleplayer as u8),
        }
    }

    fn menu_ticker(&mut self) -> Result<(), NetError> {
        self.script.expect("menu");
        Ok(())
    }

    fn run_tic(&mut self, cmds: &[TicCmd; MAXPLAYERS]) -> Result<(), NetError> {
        let mut line = format!("tic {}", self.gametic);
        for (cmd, playing) in cmds.iter().zip(self.playeringame) {
            if playing {
                line += &format!(" {}", command(cmd));
            }
        }
        self.script.expect(&line);
        self.gametic += 1;
        Ok(())
    }

    fn player_left(&mut self, player: usize) {
        self.playeringame[player] = false;
    }
}

/// Plays a game through to its end and gives the tics that were run.
fn follow(name: &str) -> i32 {
    let (script, table) = Script::new(name);
    // startskill and the number of the player
    script.next();
    script.next();
    let mut around = Around {
        script: &script,
        consoleplayer: table.consoleplayer,
        gametic: 0,
        playeringame: std::array::from_fn(|player| player < table.numnodes),
    };
    let mut net = NetGame::new(table, Wire(&script));
    while let Some(time) = script.take("call") {
        let mut time = time.parse().unwrap();
        while !net.try_run_tics(time, &mut around).unwrap() {
            time = script.take("sleep").unwrap().parse().unwrap();
        }
    }
    if script.0.borrow_mut().peek().is_some() {
        quit(&script, &mut net);
    }
    assert_eq!(script.0.borrow_mut().next(), None);
    around.gametic
}

/// `D_QuitNetGame`. What the C game's packet says besides the exit and
/// the player is left over from another.
fn quit(script: &Script, net: &mut NetGame<Wire>) {
    for _ in 0..4 {
        let theirs = Packet::parse(&bytes(script.take("send 1").unwrap())).unwrap();
        script.expect("wait");
        let (flags, player) = (theirs.flags, theirs.player);
        let ours = net.exit_packet();
        assert_eq!((ours.flags, ours.player), (flags, player));
    }
}

#[test]
fn the_first_of_four_goes_on_through_a_bad_network_as_the_c_game_does() {
    assert!(follow("first") > 50);
}

#[test]
fn the_second_of_two_with_two_tics_a_command_goes_on_as_the_c_game_does() {
    assert!(follow("second") > 100);
}

#[test]
fn a_computer_that_falls_silent_is_waited_for_and_can_leave() {
    assert!(follow("silence") > 100);
}
