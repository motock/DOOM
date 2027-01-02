//! Files that are not what they should be: lumps of a map, files of maps,
//! pictures, saved games and demos with bytes changed, cut short or left
//! out.
//!
//! Whatever is in them, the game either refuses them with an error or
//! plays on in some way. It does not panic, it does not hang, and it
//! does not ask for memory without bound. Nothing is said here about
//! which of the two it does; the tests of the modules do that.
//!
//! Each case is made from a number, its seed, and a failure names it:
//!
//!     FUZZ_SEED=1234 FUZZ_CASES=1 cargo test --test fuzz maps
//!
//! plays that one again. The long run is
//!
//!     cargo test --test fuzz -- --ignored
//!
//! with `FUZZ_CASES` for another number of cases than 5,000 of each
//! kind, and `FUZZ_SEED` for the first. This is best done without
//! `--release`: in a debug build arithmetic that overflows is a panic
//! too.

mod common;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::Duration;

use common::spoil::{pwad, with_e1m1};
use common::{shareware_path, shareware_wad};
use rustdoom::addons::add_map_data;
use rustdoom::automap::KEY_TAB;
use rustdoom::doom::Doom;
use rustdoom::game::{Event, KEY_RCTRL, KEY_UPARROW};
use rustdoom::play::{GameMode, Skill};
use rustdoom::rdata::RenderData;
use rustdoom::wad::{lump_name_str, Wad, WadError};

/// No case takes a tenth of this, even in a debug build on a busy
/// machine.
const TIME: Duration = Duration::from_secs(60);

/// Numbers that look random and are the same each time (xorshift).
struct Numbers(u64);

impl Numbers {
    fn new(seed: u64) -> Numbers {
        Numbers((seed + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15))
    }

    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % limit
    }
}

/// Spoils some bytes, in one of several ways.
fn spoil(data: &mut Vec<u8>, numbers: &mut Numbers) {
    if data.len() < 2 {
        return;
    }
    let way = numbers.below(16);
    let times = [1, 1, 2, 4, 16][numbers.below(5)];
    match way {
        0 => data.clear(),
        1 => data.truncate(numbers.below(data.len())),
        // The start, where the sizes and offsets are.
        2..=4 => {
            for _ in 0..times {
                let at = numbers.below(data.len().min(32));
                data[at] = numbers.below(256) as u8;
            }
        }
        5..=8 => {
            for _ in 0..times {
                let at = numbers.below(data.len());
                data[at] = numbers.below(256) as u8;
            }
        }
        // Most fields are 16 bits wide.
        _ => {
            for _ in 0..times {
                let at = numbers.below(data.len() / 2) * 2;
                // One from elsewhere in the lump mostly makes sense.
                let other = numbers.below(data.len() / 2) * 2;
                let word = match numbers.below(12) {
                    0 => 0xffff,
                    1 => 0x7fff,
                    2 => 0x8000,
                    3 => 0,
                    4 => 1,
                    5 => 20000,
                    6..=9 => u16::from_le_bytes([data[other], data[other + 1]]),
                    _ => numbers.below(65536) as u16,
                };
                data[at..at + 2].copy_from_slice(&word.to_le_bytes());
            }
        }
    }
}

/// Plays some tics, drawing now and then, walking and shooting, with a
/// look at the map.
fn play(doom: &mut Doom, tics: usize) -> Result<(), WadError> {
    for tic in 0..tics {
        match tic {
            2 => {
                doom.post_event(Event::KeyDown(KEY_UPARROW));
                doom.post_event(Event::KeyDown(KEY_RCTRL));
                doom.post_event(Event::KeyDown(b' '.into()));
            }
            12 | 16 => doom.post_event(Event::KeyDown(KEY_TAB)),
            _ => {}
        }
        doom.tick()?;
        doom.wipegamestate = Some(doom.game.state);
        if tic < 2 || tic % 7 == 0 {
            doom.display()?;
        }
    }
    Ok(())
}

/// E1M1 with one or two of its lumps spoiled.
fn map_case(seed: u64) -> Result<(), WadError> {
    let mut numbers = Numbers::new(seed);
    let wad = with_e1m1(|map| {
        for _ in 0..1 + numbers.below(2) {
            // The first is the marker, which is empty.
            let lump = 1 + numbers.below(10);
            spoil(&mut map.0[lump].1, &mut numbers);
        }
    });

    let mut doom = Doom::new(&wad, GameMode::Shareware)?;
    doom.start_game(Skill::Hard, 1, 1);
    play(&mut doom, 50)
}

/// A file of two maps, as `-file` takes it, with something in it spoiled:
/// its head, its directory or what is in the maps.
fn addon_case(seed: u64) -> Result<(), WadError> {
    let mut wad = shareware_wad();
    let mut numbers = Numbers::new(seed);
    let first = wad.get_num_for_name("E1M1").unwrap();
    let lumps: Vec<_> = (first..first + 22)
        .map(|lump| (lump_name_str(wad.lump_name(lump)), wad.lump(lump).to_vec()))
        .collect();
    let mut file = pwad(&lumps);
    let directory = file.len() - 16 * lumps.len();
    match numbers.below(4) {
        0 => {
            let mut head = file[..12].to_vec();
            spoil(&mut head, &mut numbers);
            file.splice(..12, head);
        }
        1 | 2 => {
            let mut entries = file.split_off(directory);
            spoil(&mut entries, &mut numbers);
            file.extend(entries);
        }
        _ => spoil(&mut file, &mut numbers),
    }

    let pictures = RenderData::new(&wad)?;
    add_map_data(&mut wad, &pictures, GameMode::Shareware, file, "spoiled")?;
    let mut doom = Doom::new(&wad, GameMode::Shareware)?;
    doom.start_game(Skill::Hard, 1, 1 + numbers.below(2) as i32);
    play(&mut doom, 30)
}

/// A spoiled picture, or a list or table that pictures need.
fn picture_case(seed: u64) -> Result<(), WadError> {
    const NAMES: [&str; 20] = [
        "PNAMES", "TEXTURE1", "TEXTURE1", "TEXTURE1", "COLORMAP", "PLAYPAL", "WALL00_3", "W13_1",
        "DOOR2_4", "SW1S0", "FLOOR4_8", "NUKAGE1", "F_SKY1", "TROOA1", "PISGA0", "STBAR",
        "STFST01", "STCFN065", "AMMNUM0", "STTNUM0",
    ];
    let mut wad = shareware_wad();
    let mut numbers = Numbers::new(seed);
    let name = NAMES[numbers.below(NAMES.len())];
    let lump = wad.get_num_for_name(name)?;

    // In its place: flats and sprites count from the start of their
    // lists, which another WAD on top would not change.
    let mut file = std::fs::read(shareware_path()).unwrap();
    let mut contents = wad.lump(lump).to_vec();
    let before = contents.len();
    spoil(&mut contents, &mut numbers);
    let entry = i32::from_le_bytes(file[8..12].try_into().unwrap()) as usize + 16 * lump;
    let at = i32::from_le_bytes(file[entry..entry + 4].try_into().unwrap()) as usize;
    file[at..at + contents.len()].copy_from_slice(&contents);
    if contents.len() != before {
        file[entry + 4..entry + 8].copy_from_slice(&(contents.len() as i32).to_le_bytes());
    }
    wad = Wad::new();
    wad.add_wad(file, "spoiled")?;

    let mut doom = Doom::new(&wad, GameMode::Shareware)?;
    doom.start_game(Skill::Hard, 1, 1 + numbers.below(3) as i32);
    play(&mut doom, 30)
}

/// A spoiled saved game, loaded over the one that it was made of.
fn save_case(seed: u64) -> Result<(), WadError> {
    let wad = shareware_wad();
    let mut numbers = Numbers::new(seed);

    let mut doom = Doom::new(&wad, GameMode::Shareware)?;
    doom.start_game(Skill::Hard, 1, 1 + numbers.below(3) as i32);
    for _ in 0..20 + numbers.below(60) {
        doom.tick()?;
    }
    doom.game.do_save_game();
    let (_, mut save) = doom.game.saved.take().unwrap();
    for _ in 0..1 + numbers.below(3) {
        spoil(&mut save, &mut numbers);
    }

    doom.game.load_game(save);
    doom.tick()?;
    let refused = doom.menu.message_shown();
    // Refused or not, there is a game to go on with.
    play(&mut doom, 50)?;
    if refused {
        return Err(WadError::BadLump("the saved game".to_string()));
    }
    Ok(())
}

/// A spoiled demo.
fn demo_case(seed: u64) -> Result<(), WadError> {
    let wad = shareware_wad();
    let mut numbers = Numbers::new(seed);
    let mut demo = wad
        .lump_by_name(["DEMO1", "DEMO2", "DEMO3"][numbers.below(3)])?
        .to_vec();
    demo.truncate(13 + 4 * 400);
    for _ in 0..1 + numbers.below(3) {
        spoil(&mut demo, &mut numbers);
    }

    let mut doom = Doom::new(&wad, GameMode::Shareware)?;
    doom.game.advancedemo = false;
    doom.game.defered_play_demo(demo);
    play(&mut doom, 400)
}

fn setting(name: &str) -> Option<u64> {
    std::env::var(name).ok().map(|v| v.parse().unwrap())
}

/// Runs the cases of one kind and names the ones that went wrong.
fn run(case: fn(u64) -> Result<(), WadError>, cases: u64) {
    let first = setting("FUZZ_SEED").unwrap_or(0);
    let cases = setting("FUZZ_CASES").unwrap_or(cases);
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get() as u64);

    let (mut played, mut refused) = (0, 0);
    let mut wrong = Vec::new();
    let mut waiting = Vec::new();
    for seed in first..first + cases {
        let (done, outcome) = channel();
        std::thread::Builder::new()
            // That of a program's first thread.
            .stack_size(8 << 20)
            .spawn(move || {
                let result = catch_unwind(AssertUnwindSafe(|| case(seed)));
                let _ = done.send(result.map_err(|_| ()));
            })
            .unwrap();
        waiting.push((seed, outcome));

        let last = seed + 1 == first + cases;
        while !waiting.is_empty() && (last || waiting.len() as u64 >= workers) {
            let (seed, outcome) = waiting.remove(0);
            match outcome.recv_timeout(TIME) {
                Ok(Ok(Ok(()))) => played += 1,
                Ok(Ok(Err(_))) => refused += 1,
                Ok(Err(())) => wrong.push(format!("seed {seed} panicked")),
                Err(RecvTimeoutError::Timeout) => wrong.push(format!("seed {seed} hangs")),
                Err(RecvTimeoutError::Disconnected) => wrong.push(format!("seed {seed} died")),
            }
        }
    }

    println!("{played} played, {refused} refused, {} wrong", wrong.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

const SHORT: u64 = 48;
const LONG: u64 = 5000;

#[test]
fn spoiled_maps_are_refused_or_played() {
    run(map_case, SHORT);
}

#[test]
fn spoiled_files_of_maps_are_refused_or_played() {
    run(addon_case, SHORT);
}

#[test]
fn spoiled_pictures_are_refused_or_drawn() {
    run(picture_case, SHORT);
}

#[test]
fn spoiled_saves_are_refused_or_loaded() {
    run(save_case, SHORT);
}

#[test]
fn spoiled_demos_are_refused_or_played() {
    run(demo_case, SHORT);
}

#[test]
#[ignore = "takes minutes"]
fn many_spoiled_maps() {
    run(map_case, LONG);
}

#[test]
#[ignore = "takes minutes"]
fn many_spoiled_files_of_maps() {
    run(addon_case, LONG);
}

#[test]
#[ignore = "takes minutes"]
fn many_spoiled_pictures() {
    run(picture_case, LONG);
}

#[test]
#[ignore = "takes minutes"]
fn many_spoiled_saves() {
    run(save_case, LONG);
}

#[test]
#[ignore = "takes minutes"]
fn many_spoiled_demos() {
    run(demo_case, LONG);
}
