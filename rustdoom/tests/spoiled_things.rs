//! Maps whose things or sectors the game can not start with. They are
//! refused when the map is set up.

mod common;

use common::spoil::{refusal, start, with_e1m1, MapLumps};
use rustdoom::play::{GameMode, GameSettings, Skill, World};
use rustdoom::rdata::{Pictures, RenderData};

// The first things of E1M1 are the starts of players 1 to 4; a thing is
// five words, the fourth its kind. A sector's special is at byte 22 of 26.
const KIND: usize = 6;
const THING: usize = 10;

fn special(sector: usize) -> usize {
    26 * sector + 22
}

#[test]
fn a_map_without_a_start_is_refused() {
    let message = "the map has no start for player 1";
    assert_eq!(refusal(|map| map.lump("THINGS").clear()), message);
    // Turned into the teleport destination, a thing that does nothing.
    assert_eq!(refusal(|map| map.put("THINGS", KIND, &[14])), message);
}

#[test]
fn a_map_without_a_start_for_the_second_player_is_refused_to_two() {
    let wad = with_e1m1(|map| map.put("THINGS", THING + KIND, &[14]));
    assert!(start(&wad).is_ok(), "one player needs one start");

    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };
    let mut settings = GameSettings::single_player(GameMode::Shareware, Skill::Hard, 1, 1);
    settings.netgame = true;
    settings.playeringame[1] = true;
    let err = World::new(&wad, &pictures, settings).err().unwrap();
    assert_eq!(err.to_string(), "the map has no start for player 2");
}

#[test]
fn a_deathmatch_needs_four_spots() {
    // E1M1 has five spots, things of kind 11.
    let keep = |wanted: usize| {
        move |map: &mut MapLumps| {
            let mut spots = 0;
            for thing in map.lump("THINGS").as_chunks_mut::<THING>().0 {
                if thing[KIND..KIND + 2] == [11, 0] {
                    spots += 1;
                    if spots > wanted {
                        thing[KIND] = 14;
                    }
                }
            }
        }
    };
    let start = |wanted| {
        let wad = with_e1m1(keep(wanted));
        let data = RenderData::new(&wad).unwrap();
        let pictures = Pictures {
            wad: &wad,
            data: &data,
        };
        let mut settings = GameSettings::single_player(GameMode::Shareware, Skill::Hard, 1, 1);
        settings.deathmatch = 1;
        World::new(&wad, &pictures, settings)
            .map(|_| ())
            .map_err(|err| err.to_string())
    };
    assert_eq!(start(4), Ok(()));
    assert_eq!(
        start(3),
        Err("Only 3 deathmatch spots, 4 required".to_string())
    );
    assert_eq!(
        start(0),
        Err("Only 0 deathmatch spots, 4 required".to_string())
    );
}

#[test]
fn an_unknown_thing_is_refused() {
    // The fifth thing, made to appear at every skill.
    let message = refusal(|map| map.put("THINGS", 4 * THING, &[100, -200, 0, 4242, 7]));
    assert_eq!(message, "P_SpawnMapThing: Unknown type 4242 at (100, -200)");
}

#[test]
fn an_unknown_sector_special_is_refused() {
    for value in [-1, 6, 15, 18, 999] {
        assert_eq!(
            refusal(|map| map.put("SECTORS", special(3), &[value])),
            format!("sector 3 has an unknown special {value}")
        );
    }
}

#[test]
fn the_known_sector_specials_are_taken() {
    for value in [0, 1, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14, 16, 17] {
        let wad = with_e1m1(|map| map.put("SECTORS", special(3), &[value]));
        assert!(start(&wad).is_ok(), "{value}");
    }
}
