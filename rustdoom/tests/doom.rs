//! Draws whole frames through a demo and compares them with the C
//! game's.
//!
//! linuxdoom-1.10 ran `-timedemo demo1` under a debugger, drawing
//! every frame. At the tics listed in `KEYS` keys were posted as
//! events: the view is made smaller and larger (which brings the
//! border in), the menu and the help screen come up and go, the map
//! is looked at, the brightness is stepped through, messages are
//! turned off and on, and cheat codes colour the screen. From tic 700
//! to 720 the game was paused. After each tic the frame was taken
//! from `screens[0]` as `I_FinishUpdate` got it, for all of the first
//! 1,400 tics and every ninth after, with the colours the window was
//! given. `tests/demos/display1.txt` has a line for each tic: the
//! tic, the state of the game, whether the menu and the map are up,
//! the left edge and the height of the view, the brightness, and
//! FNV-1a of the frame and of the colours (`-` where they were not
//! taken).
//!
//! The C game's sounds were switched off: starting one takes a number
//! from the same random numbers that pick the status bar's face, and
//! sound is not written here yet.
//!
//! The melting of one screen into the next was kept from happening,
//! here and in the C game; `tests/wipe.rs` is about that.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::doom::Doom;
use rustdoom::game::Event;
use rustdoom::play::GameMode;

/// Tic and key.
const KEYS: [(i32, usize); 46] = [
    (100, 45),
    (105, 45),
    (110, 45),
    (150, 61),
    (200, 27),
    (210, 175),
    (230, 27),
    (260, 187),
    (280, 27),
    (300, 9),
    (340, 9),
    (400, 61),
    (403, 61),
    (406, 61),
    (450, 45),
    (480, 45),
    (500, 215),
    (505, 215),
    (510, 215),
    (515, 215),
    (520, 215),
    (900, 105),
    (900, 100),
    (900, 98),
    (900, 101),
    (900, 104),
    (900, 111),
    (900, 108),
    (900, 100),
    (900, 114),
    (1050, 194),
    (1060, 194),
    (1100, 105),
    (1100, 100),
    (1100, 98),
    (1100, 101),
    (1100, 104),
    (1100, 111),
    (1100, 108),
    (1100, 100),
    (1100, 118),
    (1150, 27),
    (1170, 27),
    (1300, 9),
    (1303, 45),
    (1330, 9),
];

/// Three frames in which one or two pixels differ. The top pixel of
/// a column of a thing's picture is sometimes read from one byte
/// before the column's data, which the drawing code takes as the
/// 128th byte after it. Where that is past the end of the picture, the
/// C game draws whatever lies behind it in memory and this one draws
/// colour 0. It happens in 84 of the frames here; in these three the C
/// game's memory held something that shows.
const BEYOND: [i32; 3] = [232, 3024, 3033];

fn fnv(bytes: impl Iterator<Item = u8>) -> u32 {
    let mut hash: u32 = 2166136261;
    for byte in bytes {
        hash = (hash ^ byte as u32).wrapping_mul(16777619);
    }
    hash
}

#[test]
fn frames_are_drawn_as_in_the_c_game() {
    let Some(wad) = shareware_wad() else { return };
    let mut doom = Doom::new(&wad, GameMode::Shareware).unwrap();
    // The C game's sounds were cut out when it was recorded.
    doom.game.set_sound_starts(false);
    doom.play_demo("DEMO1").unwrap();

    let theirs: Vec<&str> = include_str!("demos/display1.txt").lines().collect();
    let mut frames = 0;
    while !doom.quit {
        let gametic = doom.game.gametic;
        for &(_, key) in KEYS.iter().filter(|(tic, _)| *tic == gametic) {
            doom.post_event(Event::KeyDown(key));
        }
        match gametic {
            700 => doom.game.paused = true,
            720 => doom.game.paused = false,
            _ => {}
        }

        doom.tick().unwrap();
        if doom.quit {
            break;
        }
        doom.wipegamestate = Some(doom.game.state);
        doom.display().unwrap();

        let gametic = doom.game.gametic;
        let Some(line) = theirs.get(frames) else {
            panic!("a frame too many, at tic {gametic}");
        };
        let taken = !line.ends_with('-');
        let (frame, colors) = if taken {
            let colors = doom.colors.iter().flat_map(|&[r, g, b]| [b, g, r, 0xff]);
            (
                format!("{:08x}", fnv(doom.screen.iter().copied())),
                format!("{:08x}", fnv(colors)),
            )
        } else {
            ("-".to_string(), "-".to_string())
        };
        let (x, _, _, height) = doom.renderer.view_window();
        let ours = format!(
            "{gametic} {} {} {} {x} {height} {} {frame} {colors}",
            doom.game.state as i32,
            doom.game.menuactive as i32,
            doom.game.automap.active as i32,
            doom.menu.usegamma
        );
        if BEYOND.contains(&gametic) {
            // All but the frame's hash.
            let rest = |line: &str| {
                let mut fields: Vec<String> = line.split(' ').map(str::to_string).collect();
                fields.remove(7);
                fields
            };
            assert_eq!(rest(&ours), rest(line));
            assert_ne!(&ours, line, "tic {gametic} is the same after all");
        } else {
            assert_eq!(&ours, line);
        }
        frames += 1;
    }
    assert_eq!(frames, theirs.len());
}
