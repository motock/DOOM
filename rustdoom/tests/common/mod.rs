//! What the tests that need the shareware data file share.
#![allow(dead_code)]

use std::path::PathBuf;

use rustdoom::wad::Wad;

pub fn shareware_wad() -> Option<Wad> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(dir) = std::env::var("DOOMWADDIR") {
        dirs.push(dir.into());
    }
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    dirs.push(here.clone());
    dirs.push(here.join(".."));
    dirs.push(here.join("../linuxdoom-1.10"));

    for dir in dirs {
        let path = dir.join("doom1.wad");
        match std::fs::metadata(&path) {
            Ok(meta) if meta.len() == 4196020 => {
                let mut wad = Wad::new();
                wad.add_file(&path).expect("doom1.wad should load");
                return Some(wad);
            }
            _ => continue,
        }
    }

    eprintln!("doom1.wad v1.9 not found: set DOOMWADDIR to run this test");
    None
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
