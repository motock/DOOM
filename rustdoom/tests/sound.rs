//! Compares the sounds started in the three demos with the C game's.
//!
//! linuxdoom-1.10 ran `-timedemo demoN -nodraw` under a debugger,
//! which wrote a line for each sound that `S_StartSoundAtVolume` went
//! on to play: the tic, the number of the sound, how loud it is, from
//! which side it comes and its pitch. Sounds that can not be heard
//! from where the player stands are not in the list, and the pitch
//! comes from the random numbers that do not affect play, so the
//! lists show that every sound is started in the same place, in the
//! same order.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::game::Game;
use rustdoom::info::SFX_PISTOL;
use rustdoom::play::player::{TicCmd, AM_CLIP, WP_CHAINGUN};
use rustdoom::play::sound::SoundEvent;
use rustdoom::play::user::BT_ATTACK;
use rustdoom::play::{GameMode, GameSettings, Skill, World};
use rustdoom::rdata::{Pictures, RenderData};
use rustdoom::wad::Wad;

fn sounds_of(demo: &str, theirs: &str) {
    let wad = shareware_wad();
    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };

    let mut game = Game::new(GameMode::Shareware);
    game.singledemo = true;
    game.defered_play_demo(wad.lump_by_name(demo).unwrap().to_vec());

    let idle = [TicCmd::default(); 4];
    let mut ours = Vec::new();
    while !game.quit {
        let gametic = game.gametic;
        game.ticker(&wad, &pictures, &idle).unwrap();
        for event in game.sounds.drain(..) {
            if let SoundEvent::Start {
                sfx,
                volume,
                sep,
                pitch,
                ..
            } = event
            {
                ours.push(format!("{gametic} {sfx} {volume} {sep} {pitch}"));
            }
        }
    }

    let theirs: Vec<&str> = theirs.lines().collect();
    for (ours, theirs) in ours.iter().zip(&theirs) {
        assert_eq!(ours, theirs, "{demo}");
    }
    assert_eq!(ours.len(), theirs.len(), "{demo}");
}

#[test]
fn demo1_sounds_as_in_the_c_game() {
    sounds_of("DEMO1", include_str!("demos/sound1.txt"));
}

#[test]
fn demo2_sounds_as_in_the_c_game() {
    sounds_of("DEMO2", include_str!("demos/sound2.txt"));
}

#[test]
fn demo3_sounds_as_in_the_c_game() {
    sounds_of("DEMO3", include_str!("demos/sound3.txt"));
}

/// Holds the trigger of a chaingun with `bullets` left for 30 tics on
/// E1M1 without monsters. Returns the bullets left and how often the
/// sound of a shot was started.
fn fire_chaingun(wad: &Wad, bullets: i32) -> (i32, usize) {
    let data = RenderData::new(wad).unwrap();
    let pictures = Pictures { wad, data: &data };
    let mut settings = GameSettings::single_player(GameMode::Shareware, Skill::Medium, 1, 1);
    settings.nomonsters = true;
    let mut world = World::new(wad, &pictures, settings).unwrap();

    // Let the pistol come up, and swap it for the chaingun.
    for _ in 0..40 {
        world.ticker();
    }
    let player = &mut world.players[0];
    player.weaponowned[WP_CHAINGUN] = true;
    player.readyweapon = WP_CHAINGUN;
    player.ammo[AM_CLIP] = bullets;
    player.cmd.buttons = BT_ATTACK;
    world.sounds.clear();
    for _ in 0..30 {
        world.ticker();
    }

    let shots = world
        .sounds
        .iter()
        .filter(|event| matches!(event, SoundEvent::Start { sfx, .. } if *sfx == SFX_PISTOL))
        .count();
    (world.players[0].ammo[AM_CLIP], shots)
}

#[test]
fn a_shot_of_the_chaingun_sounds_once() {
    let wad = shareware_wad();
    let (left, sounds) = fire_chaingun(&wad, 50);

    assert!(left < 50);
    assert_eq!(sounds as i32, 50 - left);
}

#[test]
fn the_empty_chaingun_sounds_once_more() {
    let wad = shareware_wad();

    // The second of the two states that fire finds no bullet, and
    // A_FireCGun has made its sound by then.
    assert_eq!(fire_chaingun(&wad, 1), (0, 2));
}
