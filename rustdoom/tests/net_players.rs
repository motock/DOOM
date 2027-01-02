//! What a tic of the game does for a network game: the positions of the
//! players are compared, a player can leave, and one who is too fast is
//! told on (`G_Ticker`, `GetPackets`).
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::game::{Game, GameState};
use rustdoom::net::players::ConsistencyFailure;
use rustdoom::play::player::{TicCmd, MAXPLAYERS};
use rustdoom::play::{GameMode, Skill};
use rustdoom::rdata::{Pictures, RenderData};
use rustdoom::wad::Wad;

/// A network game of two on one computer: the commands of both come
/// with what this computer kept, unless a test changes them.
struct Two {
    wad: Wad,
    data: RenderData,
    game: Game,
    forward: i8,
}

impl Two {
    fn new(ticdup: i32) -> Two {
        let wad = shareware_wad();
        let data = RenderData::new(&wad).unwrap();
        let mut game = Game::new(GameMode::Shareware);
        game.netgame = true;
        game.playeringame = [true, true, false, false];
        game.consistancy.ticdup = ticdup;
        let pictures = Pictures {
            wad: &wad,
            data: &data,
        };
        game.init_new(&wad, &pictures, Skill::Medium, 1, 1).unwrap();
        Two {
            wad,
            data,
            game,
            forward: 25,
        }
    }

    fn tics(&mut self, count: usize, change: impl Fn(&mut [TicCmd; MAXPLAYERS])) {
        for _ in 0..count {
            let maketic = self.game.gametic / self.game.consistancy.ticdup;
            let mut cmds = [0, 1, 2, 3].map(|player| TicCmd {
                forwardmove: self.forward,
                consistancy: self.game.consistancy.of(player, maketic),
                ..TicCmd::default()
            });
            change(&mut cmds);
            let pictures = Pictures {
                wad: &self.wad,
                data: &self.data,
            };
            self.game.ticker(&self.wad, &pictures, &cmds).unwrap();
        }
    }

    fn message(&self) -> Option<&'static str> {
        self.game.world.as_ref().unwrap().players[0].message
    }
}

#[test]
fn players_in_step_play_on() {
    let mut two = Two::new(1);
    two.tics(200, |_| {});
    assert_eq!(two.game.consistancy.failure, None);
}

#[test]
fn a_player_who_is_somewhere_else_is_noticed() {
    let mut two = Two::new(1);
    two.tics(50, |_| {});
    let expected = two.game.consistancy.of(1, 50);
    two.tics(1, |cmds| cmds[1].consistancy ^= 1);
    let failure = ConsistencyFailure {
        player: 1,
        found: expected ^ 1,
        expected,
    };
    assert_eq!(two.game.consistancy.failure, Some(failure));
}

#[test]
fn the_first_tics_are_not_compared() {
    // There is nothing yet that could have gone out with them.
    let mut two = Two::new(1);
    two.tics(13, |cmds| cmds[1].consistancy = 1234);
    assert_eq!(two.game.consistancy.failure, None);
    two.tics(1, |cmds| cmds[1].consistancy = 1234);
    assert!(two.game.consistancy.failure.is_some());
}

#[test]
fn a_command_for_two_tics_is_compared_once() {
    let mut two = Two::new(2);
    two.tics(50, |_| {});
    two.tics(1, |_| {});
    // The second tic of the command.
    two.tics(1, |cmds| cmds[1].consistancy ^= 1);
    assert_eq!(two.game.consistancy.failure, None);
}

#[test]
fn a_built_command_says_where_its_player_was_twelve_tics_ago() {
    let mut two = Two::new(1);
    two.tics(49, |_| {});
    let world = two.game.world.as_ref().unwrap();
    let x = world.thinkers.mobj(world.players[0].mo.unwrap()).x;
    two.tics(1, |_| {});
    assert_eq!(two.game.build_net_ticcmd(49 + 12).consistancy, x.0 as i16);
}

#[test]
fn a_player_who_left_is_told_of_and_does_nothing_more() {
    let mut two = Two::new(1);
    two.tics(20, |_| {});
    two.game.player_left(1);
    assert_eq!(two.message(), Some("Player 2 left the game"));
    two.tics(50, |cmds| cmds[1].consistancy = 1234);
    assert_eq!(two.game.consistancy.failure, None);
    assert_eq!(two.game.state, GameState::Level);
    assert!(!two.game.quit);
}

#[test]
fn a_recording_ends_when_a_player_leaves() {
    let mut two = Two::new(1);
    two.game.record_demo(0x20000);
    two.tics(20, |_| {});
    two.game.player_left(1);
    // 13 bytes of header, four for each player and tic, and the end.
    assert_eq!(
        two.game.recorded.as_ref().unwrap().len(),
        13 + 20 * 2 * 4 + 1
    );
    assert!(two.game.quit);
}

#[test]
fn a_player_faster_than_the_keys_allow_is_told_on() {
    let mut two = Two::new(1);
    // A message then stays where it is.
    two.game.hud.show_messages = false;
    two.forward = 51;
    // The second player's turn is in tic 32.
    two.tics(32, |cmds| cmds[0].forwardmove = 50);
    assert_eq!(two.message(), None);
    two.tics(1, |cmds| cmds[0].forwardmove = 50);
    assert_eq!(two.message(), Some("Indigo:  is turbo!"));
}

#[test]
fn a_player_as_fast_as_the_keys_allow_is_not_told_on() {
    let mut two = Two::new(1);
    two.game.hud.show_messages = false;
    two.forward = 50;
    two.tics(200, |_| {});
    assert_eq!(two.message(), None);
}
