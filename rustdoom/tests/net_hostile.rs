//! Packets that no computer of the game would send: none of them may
//! stop the game, or cost it more than being looked at, except the one
//! that is there for it.

use std::collections::VecDeque;
use std::io;

use rustdoom::net::game::{NetError, NetGame, Table, Tics, Transport};
use rustdoom::net::packet::{Packet, EXIT, KILL, RETRANSMIT};
use rustdoom::play::player::{TicCmd, MAXPLAYERS};

/// Gives the packets it is filled with, all from the other computer.
#[derive(Default)]
struct Filled {
    packets: VecDeque<Vec<u8>>,
    sent: Vec<Packet>,
}

impl Transport for Filled {
    fn send(&mut self, _node: usize, packet: &[u8]) {
        self.sent.push(Packet::parse(packet).unwrap());
    }

    fn receive(&mut self, buffer: &mut [u8]) -> io::Result<Option<(usize, usize)>> {
        let Some(packet) = self.packets.pop_front() else {
            return Ok(None);
        };
        let length = packet.len().min(buffer.len());
        buffer[..length].copy_from_slice(&packet[..length]);
        Ok(Some((1, packet.len())))
    }
}

/// Counts tics and nothing else.
#[derive(Default)]
struct Counting {
    gametic: i32,
    left: Vec<usize>,
}

impl Tics for Counting {
    fn gametic(&self) -> i32 {
        self.gametic
    }

    fn process_events(&mut self) -> Result<(), NetError> {
        Ok(())
    }

    fn build_ticcmd(&mut self, _maketic: i32) -> TicCmd {
        TicCmd::default()
    }

    fn menu_ticker(&mut self) -> Result<(), NetError> {
        Ok(())
    }

    fn run_tic(&mut self, _cmds: &[TicCmd; MAXPLAYERS]) -> Result<(), NetError> {
        self.gametic += 1;
        Ok(())
    }

    fn player_left(&mut self, player: usize) {
        self.left.push(player);
    }
}

const TWO: Table = Table {
    consoleplayer: 0,
    numnodes: 2,
    ticdup: 1,
    extratics: false,
};

/// A game of two in which the other has sent these
/// packets, after the time for a tic has come.
fn with(packets: Vec<Vec<u8>>) -> (NetGame<Filled>, Counting, Result<bool, NetError>) {
    let mut net = NetGame::new(TWO, Filled::default());
    net.transport.packets = packets.into();
    let mut counting = Counting::default();
    let result = net.try_run_tics(1, &mut counting);
    (net, counting, result)
}

/// The first command of the other player.
fn good() -> Packet {
    Packet {
        player: 1,
        cmds: vec![TicCmd::default()],
        ..Packet::default()
    }
}

#[test]
fn a_tic_runs_when_the_command_of_the_other_is_there() {
    let (net, counting, result) = with(vec![good().to_bytes()]);
    assert!(result.unwrap());
    assert_eq!(counting.gametic, 1);
    assert_eq!(net.transport.sent[0].cmds.len(), 1);
}

#[test]
fn a_packet_too_long_for_any_is_not_taken() {
    let (_, counting, result) = with(vec![vec![0; 2000]]);
    assert!(!result.unwrap());
    assert_eq!(counting.gametic, 0);
}

#[test]
fn a_packet_from_a_player_there_is_no_room_for_is_passed_over() {
    let mut wrong = good();
    wrong.player = 4;
    let mut leaving = wrong.clone();
    leaving.flags = EXIT;
    let packets = [wrong, leaving, good()];
    let (_, counting, result) = with(packets.iter().map(Packet::to_bytes).collect());
    assert!(result.unwrap());
    assert_eq!(counting.gametic, 1);
    assert!(counting.left.is_empty());
}

#[test]
fn tics_that_were_never_made_are_not_sent_again() {
    let mut asking = good();
    asking.flags = RETRANSMIT;
    asking.retransmitfrom = 60;
    let (mut net, mut counting, result) = with(vec![asking.to_bytes()]);
    assert!(result.unwrap());
    net.transport.sent.clear();
    net.try_run_tics(2, &mut counting).unwrap();
    assert_eq!(net.transport.sent[0].starttic, 1);
    assert_eq!(net.transport.sent[0].cmds.len(), 1);
}

#[test]
fn packets_without_end_do_not_hold_the_game_up() {
    let many = vec![Packet::default().to_bytes(); 100_000];
    let (net, _, result) = with(many);
    assert!(!result.unwrap());
    assert!(!net.transport.packets.is_empty());
}

#[test]
fn the_packet_that_ends_the_game_ends_it() {
    let mut kill = good();
    kill.flags = KILL;
    let (_, _, result) = with(vec![kill.to_bytes()]);
    assert_eq!(result.unwrap_err().to_string(), "Killed by network driver");
}

#[test]
fn one_who_leaves_twice_has_left_once() {
    let mut leaving = good();
    leaving.flags = EXIT;
    leaving.cmds.clear();
    let (_, counting, result) = with(vec![leaving.to_bytes(); 4]);
    assert!(result.unwrap());
    assert_eq!(counting.left, [1]);
}

#[test]
fn a_game_of_five_is_refused() {
    let five = Table { numnodes: 5, ..TWO };
    assert_eq!(five.check().unwrap_err(), "5 players: 1 to 4 can play");
}

#[test]
fn a_player_who_is_not_in_the_game_is_refused() {
    let third = Table {
        consoleplayer: 2,
        ..TWO
    };
    let err = third.check().unwrap_err();
    assert_eq!(err, "there is no player 3 in a game of 2");
}

#[test]
fn commands_for_no_tics_are_refused() {
    let none = Table { ticdup: 0, ..TWO };
    assert_eq!(none.check().unwrap_err(), "-dup 0: it takes 1 to 9");
}
