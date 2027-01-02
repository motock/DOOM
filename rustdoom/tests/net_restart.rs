//! A network game that starts in the middle of another game, and the
//! title after it.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::doom::Doom;
use rustdoom::game::{Event, GameState, KEY_PAUSE, KEY_UPARROW};
use rustdoom::misc::settings::Settings;
use rustdoom::net::game::{Table, Tics};
use rustdoom::net::setup::NetStart;
use rustdoom::play::player::{TicCmd, MAXPLAYERS};
use rustdoom::play::sound::SoundEvent;
use rustdoom::play::{GameMode, Skill};
use rustdoom::wad::Wad;

const SECOND_OF_THREE: Table = Table {
    consoleplayer: 1,
    numnodes: 3,
    ticdup: 1,
    extratics: false,
};

const START: NetStart = NetStart {
    skill: Skill::Hard,
    episode: 1,
    map: 5,
    deathmatch: 2,
    nomonsters: false,
    respawn: false,
};

fn title(wad: &Wad) -> Doom<'_> {
    Doom::new(wad, GameMode::Shareware).unwrap()
}

/// What the players do in a tic: they run in circles and shoot.
fn commands(tic: usize) -> [TicCmd; MAXPLAYERS] {
    std::array::from_fn(|player| TicCmd {
        forwardmove: 50,
        angleturn: 300 * (player as i16 + 1),
        buttons: (tic % 40 < 10) as u8,
        ..TicCmd::default()
    })
}

/// A line for each of so many tics, and where the players were.
fn trace(doom: &mut Doom, tics: usize) -> Vec<String> {
    let commands_of = |doom: &Doom, tic| {
        let mut cmds = commands(tic);
        for (player, cmd) in cmds.iter_mut().enumerate() {
            cmd.consistancy = doom.game.consistancy.of(player, tic as i32);
        }
        cmds
    };
    (0..tics)
        .map(|tic| {
            let cmds = commands_of(doom, tic);
            Tics::run_tic(doom, &cmds).unwrap();
            let world = doom.game.world.as_ref().unwrap();
            world.trace_line(doom.game.gametic)
        })
        .collect()
}

#[test]
fn it_is_the_game_that_starts_with_the_program() {
    let wad = shareware_wad();
    let mut first = title(&wad);
    first.start_net_game(&SECOND_OF_THREE, &START).unwrap();

    let mut later = title(&wad);
    later.play_demo("DEMO1").unwrap();
    for _ in 0..500 {
        later.tick().unwrap();
    }
    later.enter_net_game(&SECOND_OF_THREE, &START).unwrap();

    assert_eq!(later.game.gametic, 0);
    assert_eq!(trace(&mut later, 350), trace(&mut first, 350));
}

#[test]
fn it_starts_from_a_game_that_is_held() {
    let wad = shareware_wad();
    let mut doom = title(&wad);
    doom.start_game(Skill::Medium, 1, 1);
    for _ in 0..5 {
        doom.tick().unwrap();
    }
    doom.post_event(Event::KeyDown(KEY_PAUSE));
    for _ in 0..5 {
        doom.tick().unwrap();
    }
    assert!(doom.game.paused);

    doom.enter_net_game(&SECOND_OF_THREE, &START).unwrap();
    assert!(!doom.game.paused);
    let sounds = &doom.game.sounds;
    assert_eq!(sounds[..2], [SoundEvent::ResumeMusic, SoundEvent::StopAll]);
}

#[test]
fn the_settings_stay() {
    let wad = shareware_wad();
    let mut doom = title(&wad);
    let file = b"key_up 105\nshow_messages 0\nsfx_volume 3\nchatmacro1 \"hello\"\n";
    doom.apply_settings(&Settings::parse(file)).unwrap();
    doom.enter_net_game(&SECOND_OF_THREE, &START).unwrap();

    assert_eq!(doom.game.input.controls.key_up, 105);
    assert!(!doom.game.hud.show_messages);
    assert_eq!(doom.game.hud.chat_macros[1], "hello");
    assert_eq!(doom.game.world.as_ref().unwrap().snd_sfx_volume, 3);
}

#[test]
fn keys_from_before_are_not_for_it() {
    let wad = shareware_wad();
    let mut doom = title(&wad);
    doom.post_event(Event::KeyDown(KEY_UPARROW));
    doom.enter_net_game(&SECOND_OF_THREE, &START).unwrap();
    Tics::process_events(&mut doom).unwrap();
    assert_eq!(doom.build_ticcmd(0).forwardmove, 0);
}

#[test]
fn the_title_comes_up_when_it_is_left() {
    let wad = shareware_wad();
    let mut doom = title(&wad);
    doom.enter_net_game(&SECOND_OF_THREE, &START).unwrap();
    trace(&mut doom, 35);
    doom.leave_net_game();
    doom.tick().unwrap();
    doom.display().unwrap();

    assert_eq!(doom.game.state, GameState::DemoScreen);
    assert!(!doom.game.netgame);
    assert_eq!(doom.game.consoleplayer, 0);
    assert!(doom.game.world.is_none());
}

#[test]
fn the_demos_play_after_it() {
    let wad = shareware_wad();
    let mut doom = title(&wad);
    doom.enter_net_game(&SECOND_OF_THREE, &START).unwrap();
    doom.leave_net_game();
    for _ in 0..200 {
        doom.tick().unwrap();
    }
    assert!(doom.game.demoplayback);
    assert_eq!(doom.game.state, GameState::Level);
}
