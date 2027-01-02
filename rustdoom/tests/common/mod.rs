//! What the tests that need the shareware data file share.
#![allow(dead_code)]

pub mod lobby;
pub mod menus;
pub mod party;
pub mod random_map;
pub mod saved;
pub mod scenario;
pub mod spoil;
pub mod views;
pub mod walk;
pub mod wires;

use std::path::PathBuf;

use rustdoom::wad::Wad;

/// The shareware WAD, version 1.9.
///
/// # Panics
///
/// If it is not there: a check that was not made has not passed.
pub fn shareware_wad() -> Wad {
    let mut wad = Wad::new();
    wad.add_file(shareware_path())
        .expect("doom1.wad should load");
    wad
}

/// Where the shareware WAD is: in the directory named by `DOOMWADDIR`,
/// in this package, one directory up, or next to the C game.
pub fn shareware_path() -> PathBuf {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(dir) = std::env::var("DOOMWADDIR") {
        dirs.push(dir.into());
    }
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    dirs.push(here.clone());
    dirs.push(here.join(".."));
    dirs.push(here.join("../linuxdoom-1.10"));

    find_shareware(&dirs)
}

pub fn find_shareware(dirs: &[PathBuf]) -> PathBuf {
    dirs.iter()
        .map(|dir| dir.join("doom1.wad"))
        .find(|path| std::fs::metadata(path).is_ok_and(|meta| meta.len() == 4196020))
        .unwrap_or_else(|| {
            panic!("doom1.wad v1.9 (4196020 bytes) not found in {dirs:?}: set DOOMWADDIR")
        })
}

/// 32 bit FNV-1a over 32 bit values, low byte first.
pub struct Hash(pub u32);

impl Hash {
    pub fn add(&mut self, value: i64) {
        let mut value = value as u32;
        for _ in 0..4 {
            self.0 = (self.0 ^ (value & 0xff)).wrapping_mul(16777619);
            value >>= 8;
        }
    }

    pub fn index(&mut self, value: Option<usize>) {
        self.add(value.map_or(-1, |v| v as i64));
    }
}
