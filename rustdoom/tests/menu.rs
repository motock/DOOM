//! Works the menu with a long row of keys and compares what it does
//! and draws with the C game.
//!
//! linuxdoom-1.10 played DEMO1 under a debugger, and at tic 10 the
//! keys were handed to `M_Responder` one by one. After each the screen
//! was cleared and `M_Drawer` called. `tests/demos/menu1.txt` has a
//! line for each key: the key, what `M_Responder` returned, whether
//! the menu was up, the item the skull was on, whether a message was
//! shown, and FNV-1a of the screen. For a key of -1 the game was made
//! one the player started (`usergame`), for -2 `M_Ticker` was called
//! nine times to blink the skull. The last line has the settings the
//! menu was left with.
//!
//! The keys go through every menu, the sliders, the messages, the
//! typing of a name for a saved game, quick saving and the function
//! keys. Two saved games lay in the C game's directory, in the first
//! and the last slot.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::game::{Event, Game};
use rustdoom::menu::{Menu, Request};
use rustdoom::play::player::TicCmd;
use rustdoom::play::GameMode;
use rustdoom::rdata::{Pictures, RenderData};

#[test]
fn the_menu_answers_keys_as_in_the_c_game() {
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
    while game.gametic < 10 {
        game.ticker(&wad, &pictures, &idle).unwrap();
    }

    // The saved games that lay about.
    let dir = std::env::temp_dir().join(format!("rustdoom-menu-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (slot, name) in [(0, "TEST"), (5, "test")] {
        let mut save = name.as_bytes().to_vec();
        save.resize(100, 0);
        std::fs::write(dir.join(format!("doomsav{slot}.dsg")), save).unwrap();
    }

    let mut menu = Menu::new(GameMode::Shareware);
    menu.save_dir = dir.clone();

    // The menu has its tic before the game has, in every tic: the
    // skull has blinked once by now.
    for _ in 0..=game.gametic {
        menu.ticker();
    }

    let mut screen = vec![0u8; 320 * 200];
    let mut lines = include_str!("demos/menu1.txt").lines();
    for (i, theirs) in lines.by_ref().enumerate() {
        if theirs.starts_with("end") {
            let ours = format!(
                "end {} {} {} {} {} {} {}",
                menu.mouse_sensitivity,
                menu.show_messages,
                menu.detail_level,
                menu.screenblocks,
                menu.sfx_volume,
                menu.music_volume,
                menu.usegamma
            );
            assert_eq!(ours, theirs);
            break;
        }

        let key: i32 = theirs.split(' ').next().unwrap().parse().unwrap();
        let eaten = match key {
            -1 => {
                game.usergame = true;
                false
            }
            -2 => {
                for _ in 0..9 {
                    menu.ticker();
                }
                false
            }
            _ => menu.responder(&mut game, Event::KeyDown(key as usize), 0),
        };
        assert_eq!(game.menuactive, menu.active);

        screen.fill(0);
        menu.drawer(&wad, &mut screen).unwrap();
        let mut hash: u32 = 2166136261;
        for &byte in &screen {
            hash = (hash ^ byte as u32).wrapping_mul(16777619);
        }

        let ours = format!(
            "{key} {} {} {} {} {hash:08x}",
            eaten as i32,
            menu.active as i32,
            menu.position().1,
            menu.message_shown() as i32
        );
        assert_eq!(ours, theirs, "key {i}");
    }
    std::fs::remove_dir_all(&dir).unwrap();

    // The view was made smaller twice and larger once, the volumes
    // were moved, and nobody quit.
    assert!(menu.requests.contains(&Request::SetViewSize));
    assert!(menu.requests.contains(&Request::SfxVolume));
    assert!(menu.requests.contains(&Request::Palette));
    assert!(!menu.requests.contains(&Request::Quit));
    assert!(!game.quit);

    // The last game saved was the quick one, in the second slot.
    assert_eq!(game.savegameslot, 1);
    assert_eq!(game.savedescription, "QS");
}
