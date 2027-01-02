//! Walls seen from so close by, and so nearly edge on, that the C game
//! looks past the end of its table of tangents.
//!
//! No frame of the three demos does. This is the start of DEMO2 with
//! its player turned half round at the ninth tic: `tests/demos/turn.txt`
//! has the next tic, the left edge and the height of the view, and
//! FNV-1a of the screen for each frame the C game draws of it. See
//! `traces/README`.

mod common;

use common::shareware_wad;
use rustdoom::doom::Doom;
use rustdoom::play::GameMode;

#[test]
fn walls_seen_edge_on_are_drawn_as_in_the_c_game() {
    let wad = shareware_wad();
    let mut demo = wad.lump_by_name("DEMO2").unwrap().to_vec();
    demo[13 + 4 * 8 + 2] = 127;
    let mut doom = Doom::new(&wad, GameMode::Shareware).unwrap();
    doom.game.advancedemo = false;
    doom.game.defered_play_demo(demo);

    for theirs in include_str!("demos/turn.txt").lines() {
        doom.tick().unwrap();
        doom.wipegamestate = Some(doom.game.state);
        doom.display().unwrap();

        let hash = doom.screen.iter().fold(2166136261u32, |hash, &pixel| {
            (hash ^ pixel as u32).wrapping_mul(16777619)
        });
        let (x, _, _, height) = doom.renderer.view_window();
        assert_eq!(
            format!("{} {x} {height} {hash:08x}", doom.game.gametic),
            theirs
        );
    }
}
