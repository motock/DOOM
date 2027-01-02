//! Maps made out of a text, from end to end, and what is said when that
//! can not be done.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::addons::add_map_data;
use rustdoom::info::MT_MISC0;
use rustdoom::mapmaker::{compile, things};
use rustdoom::play::{GameMode, GameSettings, Skill, World};
use rustdoom::rdata::{Pictures, RenderData};

const ROOM: &str = "\
map E1M3
sector hall
floor 0 FLOOR4_8
ceiling 128 CEIL3_5
wall STARTAN3
area 0,0 0,512 512,512 512,0
thing player1 64,64 90
thing player2 64,448
thing player3 448,448
thing player4 448,64
thing deathmatch 128,64
thing deathmatch 64,384
thing deathmatch 384,448
thing deathmatch 448,128
thing greenarmor 256,256
";

fn made(text: &str) -> Result<Vec<u8>, String> {
    let wad = shareware_wad();
    let data = RenderData::new(&wad).unwrap();
    compile(text, &wad, &data, GameMode::Shareware).map_err(|err| err.to_string())
}

/// What is said to the room with one of its words in another way.
fn refusal(from: &str, to: &str) -> String {
    assert_eq!(ROOM.matches(from).count(), 1, "{from}");
    made(&ROOM.replace(from, to)).expect_err("the map is made")
}

#[test]
fn a_map_is_made_and_played() {
    let mut wad = shareware_wad();
    let data = RenderData::new(&wad).unwrap();
    let file = made(ROOM).unwrap();
    add_map_data(&mut wad, &data, GameMode::Shareware, file, "room").unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };
    let mut settings = GameSettings::single_player(GameMode::Shareware, Skill::Medium, 1, 3);
    settings.deathmatch = 1;
    settings.netgame = true;
    settings.playeringame = [true; 4];
    let world = World::new(&wad, &pictures, settings).unwrap();
    assert_eq!(world.deathmatchstarts.len(), 4);
    assert!(world.players.iter().all(|player| player.mo.is_some()));
    assert_eq!(world.level.sectors.len(), 1);
    // The armor is the one thing but the players.
    let armor = world.level.things.last().unwrap();
    assert_eq!(
        armor.kind as i32,
        rustdoom::info::MOBJINFO[MT_MISC0].doomednum
    );
}

#[test]
fn the_shareware_game_has_a_picture_of_every_thing_with_a_name() {
    let wad = shareware_wad();
    for (name, number) in things::THINGS {
        assert_eq!(things::number(name, &wad), Some(number), "{name}");
    }
    assert_eq!(things::number("plasmagun", &wad), None);
}

#[test]
fn a_thing_without_a_picture_is_refused() {
    // Without its sprites a game has no shotgun.
    let wad = rustdoom::wad::Wad::new();
    assert_eq!(things::number("shotgun", &wad), None);
    assert_eq!(things::number("deathmatch", &wad), Some(11));
}

#[test]
fn what_is_wrong_is_said_with_its_line() {
    for (from, to, said) in [
        (
            "floor 0",
            "floor low",
            "line 3: the height is low, and not -4096 to 4096",
        ),
        ("FLOOR4_8", "LAVA1", "line 2: there is no flat LAVA1"),
        // A texture, and not a flat.
        ("CEIL3_5", "STARTAN3", "line 2: there is no flat STARTAN3"),
        (
            "greenarmor",
            "plasmagun",
            "line 15: this game has no plasmagun to place",
        ),
        (
            "256,256",
            "600,256",
            "line 15: greenarmor at 600,256 is outside",
        ),
        (
            "thing player4",
            "thing player3",
            "the map has 2 things player3, not 1",
        ),
        (
            "thing deathmatch 448,128\n",
            "",
            "the map has 3 things deathmatch, not 4 to 10",
        ),
        (
            "map E1M3",
            "map E3M1",
            "the game does not take it: this game has no map E3M1 to replace",
        ),
    ] {
        assert_eq!(refusal(from, to), said);
    }
}

/// Numbers that look random and are the same each time (xorshift).
fn below(state: &mut u64, limit: usize) -> usize {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 16) as usize % limit
}

#[test]
fn no_text_makes_it_panic() {
    let wad = shareware_wad();
    let data = RenderData::new(&wad).unwrap();
    let words: Vec<&str> = ROOM
        .split_inclusive([' ', ',', '\n'])
        .chain([
            "-",
            "like ",
            "hole ",
            "line ",
            "#",
            "\u{fc}",
            "99999999999,",
            "0,0 ",
            "tag ",
        ])
        .collect();
    let mut state = 1;
    let mut taken = 0;
    for _ in 0..3000 {
        let mut text: Vec<&str> = ROOM.split_inclusive([' ', ',', '\n']).collect();
        for _ in 0..1 + below(&mut state, 3) {
            let at = below(&mut state, text.len());
            match below(&mut state, 3) {
                0 => drop(text.remove(at)),
                1 => text.insert(at, words[below(&mut state, words.len())]),
                _ => text[at] = words[below(&mut state, words.len())],
            }
        }
        taken += compile(&text.concat(), &wad, &data, GameMode::Shareware).is_ok() as usize;
    }
    // Some of it makes no difference, and the map is made.
    assert!(taken > 20, "{taken}");
}
