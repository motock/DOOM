//! A network game under way, and how the others learn of its end.

use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::time::Duration;

use rustdoom::net::game::{NetError, NetGame, Table, Tics};
use rustdoom::net::packet::{Packet, EXIT};
use rustdoom::net::running::Running;
use rustdoom::net::setup::NetStart;
use rustdoom::net::udp::Udp;
use rustdoom::play::player::{TicCmd, MAXPLAYERS};
use rustdoom::play::Skill;

const START: NetStart = NetStart {
    skill: Skill::Medium,
    episode: 1,
    map: 1,
    deathmatch: 0,
    nomonsters: false,
    respawn: false,
};

/// The port of another player, who is waited for no longer than this.
fn other() -> UdpSocket {
    let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let time = Some(Duration::from_secs(10));
    socket.set_read_timeout(time).unwrap();
    socket
}

/// A game with these others, in which this player is the last.
fn running(others: &[&UdpSocket]) -> Running {
    let table = Table {
        consoleplayer: others.len(),
        numnodes: others.len() + 1,
        ticdup: 1,
        extratics: false,
    };
    let port = |socket: &&UdpSocket| socket.local_addr().unwrap().port();
    let addresses = others
        .iter()
        .map(|other| SocketAddrV4::new(Ipv4Addr::LOCALHOST, port(other)));
    let udp = Udp::open(0, addresses.collect()).unwrap();
    Running::new(NetGame::new(table, udp), table, START)
}

/// Counts tics and nothing else.
struct Counting(i32);

impl Tics for Counting {
    fn gametic(&self) -> i32 {
        self.0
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
        self.0 += 1;
        Ok(())
    }

    fn player_left(&mut self, _player: usize) {}
}

#[test]
fn all_others_are_told_when_it_ends() {
    let others = [other(), other()];
    drop(running(&[&others[0], &others[1]]));
    for other in &others {
        for _ in 0..4 {
            let mut buffer = [0; 200];
            let length = other.recv(&mut buffer).unwrap();
            let packet = Packet::parse(&buffer[..length]).unwrap();
            assert_eq!((packet.flags, packet.player), (EXIT, 2));
        }
    }
}

#[test]
fn one_who_leaves_is_no_longer_counted() {
    let others = [other(), other()];
    let mut running = running(&[&others[0], &others[1]]);
    assert_eq!(running.game.others(), 2);

    let leaving = Packet {
        flags: EXIT,
        player: 1,
        ..Packet::default()
    };
    let port = running.game.transport.port().unwrap();
    let to = (Ipv4Addr::LOCALHOST, port);
    others[1].send_to(&leaving.to_bytes(), to).unwrap();
    let mut time = 0;
    while running.game.others() == 2 {
        time += 1;
        assert!(time < 1000, "he has not left");
        running.game.try_run_tics(time, &mut Counting(0)).unwrap();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(running.game.others(), 1);
}
