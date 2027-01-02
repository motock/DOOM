//! A network game that is recorded, and played back by one computer.
//!
//! A demo has room for the high byte of a turn only, so a player who
//! records turns a little less exactly than he asked to, also in the
//! game being played. As in the original, all the computers have to
//! record, or they come to differ.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use common::wires::{computers, Trouble};
use rustdoom::game::{Event, Game, KEY_F12, KEY_LEFTARROW, KEY_RCTRL, KEY_UPARROW};
use rustdoom::net::setup::NetStart;
use rustdoom::play::player::TicCmd;
use rustdoom::play::{GameMode, Skill};
use rustdoom::rdata::{Pictures, RenderData};

const TEAM: NetStart = NetStart {
    skill: Skill::Hard,
    episode: 1,
    map: 1,
    deathmatch: 0,
    nomonsters: false,
    respawn: false,
};

/// Where the number of the player is in a demo.
const CONSOLEPLAYER: usize = 8;

#[test]
fn a_recorded_network_game_plays_back_the_same() {
    let wad = shareware_wad();
    let (wires, mut computers) = computers(&wad, 2, &TEAM, 1, Trouble::default());
    for computer in &mut computers {
        computer.doom.game.record_demo(0x20000);
    }
    let keys = [KEY_UPARROW, KEY_LEFTARROW, KEY_RCTRL];
    for ms in (0..10_000).step_by(5) {
        wires.borrow_mut().ms = ms;
        for (player, computer) in computers.iter_mut().enumerate() {
            let second = ms as usize / 1000 + player;
            if ms % 1000 == 0 {
                computer.doom.post_event(Event::KeyUp(keys[second % 3]));
                computer
                    .doom
                    .post_event(Event::KeyDown(keys[(second + 1) % 3]));
            }
            computer.turn(ms).unwrap();
        }
    }
    let trace = computers[1].trace.clone();
    assert!(trace.len() > 300);

    let [first, second] = [0, 1].map(|i| {
        computers[i].doom.game.check_demo_status();
        computers[i].doom.game.recorded.take().unwrap()
    });
    assert_eq!((first[CONSOLEPLAYER], second[CONSOLEPLAYER]), (0, 1));
    let tics = first.len().min(second.len()) - 1;
    assert_eq!(
        first[CONSOLEPLAYER + 1..tics],
        second[CONSOLEPLAYER + 1..tics]
    );

    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };
    let mut game = Game::new(GameMode::Shareware);
    game.singledemo = true;
    game.defered_play_demo(second);
    for line in trace {
        let gametic = game.gametic;
        game.ticker(&wad, &pictures, &[TicCmd::default(); 4])
            .unwrap();
        assert_eq!(game.world.as_ref().unwrap().trace_line(gametic), line);
    }
    // It is seen from the player who recorded it, and F12 goes round.
    assert_eq!((game.consoleplayer, game.displayplayer), (1, 1));
    game.responder(Event::KeyDown(KEY_F12));
    assert_eq!((game.consoleplayer, game.displayplayer), (1, 0));
}
