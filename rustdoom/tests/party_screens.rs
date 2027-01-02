//! What a player of a network game sees: the others in their colours and
//! through their eyes, the map with all of them, what they say, the
//! frags on the bar, and the two tallies after a level.
//!
//! The C game draws the same with `-script party` (`traces/script.c`,
//! which has the same keys and words); see `tests/common/party.rs` for
//! how the sums are made. A line has the number of the next tic, the
//! left edge and the height of the view, and FNV-1a of the screen.

mod common;

use common::party::{Comparison, Party};
use common::scenario::Change;
use rustdoom::automap::KEY_TAB;
use rustdoom::doom::Doom;
use rustdoom::game::{Event, GameState, KEY_F12};
use rustdoom::menu::KEY_ENTER;
use rustdoom::net::game::Tics;
use rustdoom::play::player::TicCmd;
use rustdoom::play::GameMode;
use rustdoom::wad::Wad;

/// Tic and key: the map, the eyes of the others, and what this player
/// says.
const KEYS: [(i32, usize); 10] = [
    (100, KEY_TAB),
    (160, KEY_TAB),
    (200, KEY_F12),
    (300, KEY_F12),
    (400, KEY_F12),
    (500, KEY_F12),
    (560, b't' as usize),
    (570, b'h' as usize),
    (580, b'o' as usize),
    (590, KEY_ENTER),
];

/// Tic, player, and what he says: first whom it is for, 1 to 4, or 5 for
/// all.
const WORDS: [(i32, usize, &[u8]); 3] = [
    (220, 1, b"\x05hello\r"),
    (420, 2, b"\x01you\r"),
    (520, 3, b"\x03not me\r"),
];

/// The tic in which the level is left, and the last one drawn.
const EXIT: i32 = 700;
const END: i32 = 1400;

const COOP: Party = Party {
    name: "sight",
    skill: 2,
    map: 1,
    deathmatch: 0,
    players: 4,
    tics: 2000,
    seed: 5,
    changes: &[
        // The players, facing each other.
        Change::Thing(0, [1000, -3600, 45, 1]),
        Change::Thing(1, [1100, -3600, 135, 2]),
        Change::Thing(2, [1000, -3500, 315, 3]),
        Change::Thing(3, [1100, -3500, 225, 4]),
    ],
    sums: &[0x5431deb7, 0xae724768, 0x8a01b2e9, 0x1efaea42],
};

const DEATHMATCH: Party = Party {
    name: "dmsight",
    skill: 2,
    map: 1,
    deathmatch: 1,
    players: 4,
    tics: 2000,
    seed: 12,
    changes: &[],
    sums: &[0xcad82374, 0x0f972789, 0x5c547ca8, 0x4f095d42],
};

/// Plays the party, draws every tic of it and compares, but for the
/// frames before the tics in `beyond`.
fn look(party: &Party, beyond: &[i32]) {
    party.write_out();
    if let Some(out) = std::env::var_os("RUSTDOOM_SCENARIO_OUT") {
        let file = std::path::Path::new(&out).join(party.name).join("script");
        std::fs::write(file, "party").unwrap();
    }
    let mut wad = Wad::new();
    wad.add_wad(party.wad_bytes(), "the changed doom1.wad")
        .unwrap();
    let mut doom = Doom::new(&wad, GameMode::Shareware).unwrap();
    doom.game.advancedemo = false;
    doom.game.singledemo = true;
    doom.game.defered_play_demo(party.demo_lump());

    let mut frames = Comparison::new(party.name);
    let mut tallied = false;
    while doom.game.gametic < END {
        let gametic = doom.game.gametic;
        // An event is handled in the tic after the one that posts it.
        Tics::process_events(&mut doom).unwrap();
        for (_, key) in KEYS.iter().filter(|key| key.0 == gametic) {
            doom.post_event(Event::KeyDown(*key));
        }
        let mut cmds = [TicCmd::default(); 4];
        cmds[0] = doom.game.build_ticcmd();
        for (tic, player, said) in WORDS {
            if let Some(&c) = said.get((gametic - tic) as usize) {
                cmds[player].chatchar = c;
            }
        }
        if gametic == EXIT {
            doom.game.exit_level();
        }
        Tics::run_tic(&mut doom, &cmds).unwrap();
        tallied |= doom.game.state == GameState::Intermission;

        doom.wipegamestate = Some(doom.game.state);
        doom.display().unwrap();
        let hash = doom.screen.iter().fold(2166136261u32, |hash, &pixel| {
            (hash ^ pixel as u32).wrapping_mul(16777619)
        });
        let (x, _, _, height) = doom.renderer.view_window();
        frames.line(if beyond.contains(&doom.game.gametic) {
            String::new()
        } else {
            format!("{} {x} {height} {hash:08x}", doom.game.gametic)
        });
    }
    assert!(tallied);
    frames.end(party.sums);
}

#[test]
fn a_team_is_seen_as_in_the_c_game() {
    // In these, the top pixel of a column of a picture is what the C
    // game has in its memory behind it (see `tests/doom.rs`).
    look(&COOP, &[398, 399, 738, 1083]);
}

#[test]
fn a_deathmatch_is_seen_as_in_the_c_game() {
    look(&DEATHMATCH, &[]);
}
