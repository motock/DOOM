//! Plays a demo through the game around the levels, with a level
//! change, an intermission and deaths in it, and compares every tic
//! with the C game.
//!
//! linuxdoom-1.10 played DEMO1 under a debugger with `-trace` (see
//! `tests/demo.rs`). At tic 300 it was made to leave the level
//! (`G_ExitLevel`), and at tic 1200 the player was killed
//! (`P_DamageMobj`). The demo's keys go on all the while: they hurry
//! the intermission along, walk the player through the next map, E1M6,
//! with what was carried over from E1M5, and each time the player dies
//! and the use key comes, the map starts again. The random numbers run
//! on through all of it.
//!
//! `tests/demos/flow1.txt` holds the first three lines of the trace
//! after each start of a level, and the last line.
//! `tests/demos/inter1.txt` has a line for each tic of the
//! intermission: the tic and FNV-1a of the screen as `WI_Drawer` drew
//! it before that tic.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::game::{Game, GameAction, GameState};
use rustdoom::play::player::TicCmd;
use rustdoom::play::GameMode;
use rustdoom::rdata::{Pictures, RenderData};

/// The number of lines in the C game's trace, and FNV-1a of it as
/// text.
const LINES: usize = 4929;
const HASH: u32 = 0xcafde7ed;

#[test]
fn a_demo_plays_through_level_changes_as_in_the_c_game() {
    let Some(wad) = shareware_wad() else { return };
    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };

    let mut game = Game::new(GameMode::Shareware);
    game.singledemo = true;
    game.defered_play_demo(wad.lump_by_name("DEMO1").unwrap().to_vec());

    let idle = [TicCmd::default(); 4];
    let mut ours = Vec::new();
    let mut maps = Vec::new();
    let mut screens = Vec::new();
    let mut screen = vec![0u8; 320 * 200];
    while !game.quit {
        match game.gametic {
            300 => game.exit_level(),
            1200 => {
                assert_eq!(game.state, GameState::Level);
                let world = game.world.as_mut().unwrap();
                let body = world.players[0].mo.unwrap();
                world.damage_mobj(body, None, None, 10000);
            }
            _ => {}
        }

        if game.state == GameState::Intermission {
            if screens.is_empty() {
                assert_eq!(game.wminfo.last, 4);
                assert_eq!(game.wminfo.next, 5);
                assert_eq!(game.wminfo.partime, 35 * 165);
                assert_eq!(game.wminfo.plyr[0].stime, 300);
            }
            game.intermission.drawer(&wad, &mut screen).unwrap();
            let mut hash: u32 = 2166136261;
            for &byte in &screen {
                hash = (hash ^ byte as u32).wrapping_mul(16777619);
            }
            screens.push(format!("{} {hash:08x}", game.gametic));
        }

        let gametic = game.gametic;
        game.ticker(&wad, &pictures, &idle).unwrap();

        // The C game writes its line after the tic of a level, and
        // not for the tic in which the demo is found to have ended.
        if game.state == GameState::Level && game.demoplayback {
            let world = game.world.as_ref().unwrap();
            if world.leveltime == 1 {
                maps.push((gametic, game.map));
            }
            ours.push(world.trace_line(gametic));
        }
    }

    assert_eq!(game.action, GameAction::Nothing);
    assert_eq!(game.unported, [] as [&str; 0]);
    assert_eq!(
        maps,
        [(0, 5), (397, 6), (1425, 6), (2332, 6), (4236, 6), (4897, 6)]
    );

    // The screens of the intermission.
    let theirs: Vec<&str> = include_str!("demos/inter1.txt").lines().collect();
    for (i, (ours, theirs)) in screens.iter().zip(&theirs).enumerate() {
        assert_eq!(ours, theirs, "screen {i} of the intermission");
    }
    assert_eq!(screens.len(), theirs.len());

    // The sounds it made: the counting, the thuds that end each
    // count, and the shotgun for going on.
    assert!(game
        .intermission
        .sounds
        .contains(&rustdoom::info::SFX_BAREXP));
    assert_eq!(
        game.intermission.sounds.last(),
        Some(&rustdoom::info::SFX_SGCOCK)
    );
    assert_eq!(game.intermission.music, Some("inter"));

    if let Ok(path) = std::env::var("RUSTDOOM_TRACE_OUT") {
        std::fs::write(path, ours.join("\n") + "\n").unwrap();
    }

    // The lines after each start of a level, and the last.
    let mut theirs = include_str!("demos/flow1.txt").lines();
    for (i, line) in ours.iter().enumerate() {
        let leveltime: i32 = line.split(' ').nth(1).unwrap().parse().unwrap();
        if leveltime <= 3 {
            assert_eq!(Some(line.as_str()), theirs.next(), "line {i}");
        }
    }
    assert_eq!(ours.last().map(String::as_str), theirs.next(), "last line");

    // The whole of it.
    assert_eq!(ours.len(), LINES);
    let mut hash: u32 = 2166136261;
    for line in &ours {
        for byte in line.bytes().chain([b'\n']) {
            hash = (hash ^ byte as u32).wrapping_mul(16777619);
        }
    }
    assert_eq!(hash, HASH, "hash of the whole trace");
}

/// A game played from keys is recorded as a demo, and the demo plays
/// back to the same end.
#[test]
fn a_recorded_demo_plays_back_the_same() {
    use rustdoom::game::{Event, KEY_LEFTARROW, KEY_RCTRL, KEY_UPARROW};
    use rustdoom::play::Skill;

    let Some(wad) = shareware_wad() else { return };
    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };
    let idle = [TicCmd::default(); 4];

    // Walk, turn and shoot through E1M1 for 300 tics, then press q.
    let mut game = Game::new(GameMode::Shareware);
    game.init_new(&wad, &pictures, Skill::Hard, 1, 1).unwrap();
    game.record_demo(0x20000);

    let mut played = Vec::new();
    while !game.quit {
        match game.gametic {
            5 => _ = game.responder(Event::KeyDown(KEY_UPARROW)),
            40 => _ = game.responder(Event::KeyDown(KEY_LEFTARROW)),
            70 => _ = game.responder(Event::KeyUp(KEY_LEFTARROW)),
            90 => _ = game.responder(Event::KeyDown(KEY_RCTRL)),
            200 => _ = game.responder(Event::KeyUp(KEY_UPARROW)),
            300 => _ = game.responder(Event::KeyDown(b'q' as usize)),
            _ => {}
        }

        let mut cmds = idle;
        cmds[0] = game.build_ticcmd();
        let gametic = game.gametic;
        game.ticker(&wad, &pictures, &cmds).unwrap();
        if !game.quit {
            played.push(game.world.as_ref().unwrap().trace_line(gametic));
        }
    }

    let demo = game.recorded.take().unwrap();
    assert_eq!(demo.len(), 13 + 4 * 300 + 1);
    assert_eq!(played.len(), 300);
    // The player went somewhere and the shots woke the map up.
    assert_ne!(played[0].split(' ').nth(5), played[299].split(' ').nth(5));

    let mut game = Game::new(GameMode::Shareware);
    game.singledemo = true;
    game.defered_play_demo(demo);

    let mut replayed = Vec::new();
    while !game.quit {
        let gametic = game.gametic;
        game.ticker(&wad, &pictures, &idle).unwrap();
        if game.demoplayback {
            replayed.push(game.world.as_ref().unwrap().trace_line(gametic));
        }
    }

    assert_eq!(played, replayed);
}

/// Plays DEMO3 with the game saved and loaded again at tic 1000, as
/// the C game was made to do under a debugger (`G_DoSaveGame`, then
/// `G_LoadGame` with the file it wrote). What a saved game does not
/// hold is lost and the random numbers start over, so the rest of the
/// demo goes another way than without the load, and the same way in
/// both games. `tests/demos/save3.txt` holds the lines of the trace
/// around the load and the last.
#[test]
fn a_saved_game_loads_as_in_the_c_game() {
    const LINES: usize = 2135;
    const HASH: u32 = 0x52574753;

    let Some(wad) = shareware_wad() else { return };
    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };

    let mut game = Game::new(GameMode::Shareware);
    game.singledemo = true;
    game.defered_play_demo(wad.lump_by_name("DEMO3").unwrap().to_vec());

    let idle = [TicCmd::default(); 4];
    let mut ours = Vec::new();
    while !game.quit {
        let gametic = game.gametic;
        let loading = gametic == 1000;
        if loading {
            game.savegameslot = 5;
            game.savedescription = "test".to_string();
            game.do_save_game();
            let (slot, save) = game.saved.take().unwrap();
            assert_eq!(slot, 5);
            assert_eq!(&save[..5], b"test\0");
            assert_eq!(&save[24..36], b"version 110\0");
            if let Ok(path) = std::env::var("RUSTDOOM_SAVE_OUT") {
                std::fs::write(path, &save).unwrap();
            }

            // Another file to load, to try one the C game wrote.
            let save = match std::env::var("RUSTDOOM_SAVE_IN") {
                Ok(path) => std::fs::read(path).unwrap(),
                Err(_) => save,
            };
            game.load_game(save);
        }

        game.ticker(&wad, &pictures, &idle).unwrap();

        if loading {
            // Loading a game ends the demo; it is made to go on, with
            // the tic of the load played without its command.
            assert!(!game.demoplayback);
            assert!(game.usergame);
            game.demoplayback = true;
        }
        if game.demoplayback {
            ours.push(game.world.as_ref().unwrap().trace_line(gametic));
        }
    }

    assert_eq!(game.unported, [] as [&str; 0]);

    if let Ok(path) = std::env::var("RUSTDOOM_TRACE_OUT") {
        std::fs::write(path, ours.join("\n") + "\n").unwrap();
    }

    let mut theirs = include_str!("demos/save3.txt").lines();
    for line in &ours[998..1004] {
        assert_eq!(Some(line.as_str()), theirs.next());
    }
    assert_eq!(ours.last().map(String::as_str), theirs.next(), "last line");

    assert_eq!(ours.len(), LINES);
    let mut hash: u32 = 2166136261;
    for line in &ours {
        for byte in line.bytes().chain([b'\n']) {
            hash = (hash ^ byte as u32).wrapping_mul(16777619);
        }
    }
    assert_eq!(hash, HASH, "hash of the whole trace");
}

/// The intermission left to count up by itself. The C game played
/// DEMO1 and left the level at tic 300 as above, but the player's
/// buttons were held up during the intermission, and from tic 900 use
/// was pressed every other tic. `tests/demos/inter2.txt` has a line
/// for each tic at which the screen changed, with FNV-1a of the new
/// screen, and a last line for the tic after the one that ended it.
#[test]
fn the_intermission_counts_up_as_in_the_c_game() {
    use rustdoom::intermission::Intermission;

    let Some(wad) = shareware_wad() else { return };
    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };

    // Play up to the end of the level for its numbers.
    let mut game = Game::new(GameMode::Shareware);
    game.singledemo = true;
    game.defered_play_demo(wad.lump_by_name("DEMO1").unwrap().to_vec());
    let idle = [TicCmd::default(); 4];
    while game.gametic < 300 {
        game.ticker(&wad, &pictures, &idle).unwrap();
    }
    let mut finished = game.clone();
    finished.exit_level();
    finished.ticker(&wad, &pictures, &idle).unwrap();
    assert_eq!(finished.state, GameState::Intermission);

    // The intermission is started anew and run by hand.
    let buttons = |gametic: i32| {
        if gametic >= 900 && gametic & 1 == 0 {
            2
        } else {
            0
        }
    };
    let world = game.world.as_mut().unwrap();
    let mut players = world.players.clone();
    let mut rng = world.rng;
    let mut wbs = finished.wminfo;
    wbs.maxkills = world.totalkills;
    let mut inter = Intermission::new();
    let playeringame = [true, false, false, false];
    inter
        .start(
            &wbs,
            GameMode::Shareware,
            false,
            false,
            playeringame,
            &wad,
            &mut rng,
        )
        .unwrap();
    players[0].cmd.buttons = buttons(300);
    assert!(!inter.ticker(&mut players, &mut rng));

    let mut ours = Vec::new();
    let mut last = None;
    let mut screen = vec![0u8; 320 * 200];
    let mut gametic = 301;
    loop {
        inter.drawer(&wad, &mut screen).unwrap();
        let mut hash: u32 = 2166136261;
        for &byte in &screen {
            hash = (hash ^ byte as u32).wrapping_mul(16777619);
        }
        if last != Some(hash) {
            ours.push(format!("{gametic} {hash:08x}"));
            last = Some(hash);
        }

        players[0].cmd.buttons = buttons(gametic);
        let over = inter.ticker(&mut players, &mut rng);
        gametic += 1;
        if over {
            break;
        }
        assert!(gametic < 2000, "the intermission does not end");
    }
    ours.push(format!("{gametic} end"));

    let theirs: Vec<&str> = include_str!("demos/inter2.txt").lines().collect();
    for (i, (ours, theirs)) in ours.iter().zip(&theirs).enumerate() {
        assert_eq!(ours, theirs, "change {i} of the screen");
    }
    assert_eq!(ours.len(), theirs.len());
}

/// The end of an episode. The C game played DEMO1, and at tic 300 the
/// map was called the eighth and left (`G_ExitLevel`), which brings
/// on the finale. `tests/demos/finale1.txt` has a line for the first
/// tics and for every seventh after them: the tic, the stage and the
/// count of the finale, and FNV-1a of the screen as `F_Drawer` drew it
/// before that tic. The text comes letter by letter, and then the
/// picture.
#[test]
fn the_finale_is_drawn_as_in_the_c_game() {
    use rustdoom::render::Renderer;

    let Some(wad) = shareware_wad() else { return };
    let data = RenderData::new(&wad).unwrap();
    let renderer = Renderer::new(&wad, &data).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };

    let mut game = Game::new(GameMode::Shareware);
    game.singledemo = true;
    game.defered_play_demo(wad.lump_by_name("DEMO1").unwrap().to_vec());

    let idle = [TicCmd::default(); 4];
    let mut ours = Vec::new();
    let mut screen = vec![0u8; 320 * 200];
    while game.gametic < 2400 {
        if game.gametic == 300 {
            game.map = 8;
            game.exit_level();
        }

        let finale = &mut game.finale;
        if game.state == GameState::Finale && (game.gametic % 7 == 0 || finale.count < 4) {
            finale.drawer(&wad, &data, &renderer, &mut screen).unwrap();
            let mut hash: u32 = 2166136261;
            for &byte in &screen {
                hash = (hash ^ byte as u32).wrapping_mul(16777619);
            }
            ours.push(format!(
                "{} {} {} {hash:08x}",
                game.gametic, finale.stage, finale.count
            ));
        }

        game.ticker(&wad, &pictures, &idle).unwrap();
    }

    assert_eq!(game.finale.music, Some("victor"));

    let theirs: Vec<&str> = include_str!("demos/finale1.txt").lines().collect();
    for (i, (ours, theirs)) in ours.iter().zip(&theirs).enumerate() {
        assert_eq!(ours, theirs, "screen {i} of the finale");
    }
    assert_eq!(ours.len(), theirs.len());
}

/// The cast of DOOM II, which needs no pictures to step through. In
/// the C game `F_StartCast` was called and then `F_CastTicker` 4,000
/// times, with a key pressed (`F_CastResponder`) after every 157th to
/// kill off who was on. The compiler had split the wait for a state
/// to run out from the rest of that function, and the debugger called
/// the rest: so every call is a change of state, and the wait is
/// cut short here to match. `tests/demos/cast.txt` has a line for
/// each call: who is on, the state, its tics, and the frames counted.
#[test]
fn the_cast_steps_as_in_the_c_game() {
    use rustdoom::finale::{Finale, FinaleAction};
    use rustdoom::play::player::Player;

    let players: [Player; 4] = Default::default();
    let mut finale = Finale::new();
    finale.start_cast();
    assert_eq!(finale.music, Some("evil"));

    for (i, theirs) in include_str!("demos/cast.txt").lines().enumerate() {
        finale.casttics = 1;
        assert_eq!(finale.ticker(&players), FinaleAction::Nothing);
        let ours = format!(
            "{} {} {} {}",
            finale.castnum, finale.caststate, finale.casttics, finale.castframes
        );
        assert_eq!(ours, theirs, "call {i}");

        if i % 157 == 156 {
            assert!(finale.responder(true));
        }
    }

    // Everyone came on with a sound, and died with one.
    assert!(finale.sounds.len() > 50);
}
