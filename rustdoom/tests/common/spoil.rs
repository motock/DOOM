//! E1M1 with some of its bytes changed, for what the game makes of a
//! map that is not what it should be.

use rustdoom::play::{GameMode, GameSettings, Skill, World};
use rustdoom::rdata::{Pictures, RenderData};
use rustdoom::wad::{lump_name, lump_name_str, Wad, WadError};

/// The lumps of a map by their names, the marker first.
pub struct MapLumps(pub Vec<(String, Vec<u8>)>);

impl MapLumps {
    pub fn lump(&mut self, name: &str) -> &mut Vec<u8> {
        let found = self.0.iter_mut().find(|(lump, _)| lump == name);
        &mut found.unwrap_or_else(|| panic!("no lump {name}")).1
    }

    /// Writes 16 bit numbers into a lump, from this byte on.
    pub fn put(&mut self, name: &str, at: usize, values: &[i16]) {
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.lump(name)[at..at + bytes.len()].copy_from_slice(&bytes);
    }
}

/// A WAD of these lumps, to go on top of another.
pub fn pwad(lumps: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut data = b"PWAD".to_vec();
    data.extend((lumps.len() as i32).to_le_bytes());
    data.extend([0; 4]);
    let mut directory = Vec::new();
    for (name, contents) in lumps {
        directory.extend((data.len() as i32).to_le_bytes());
        directory.extend((contents.len() as i32).to_le_bytes());
        directory.extend(lump_name(name));
        data.extend(contents);
    }
    let at = data.len() as i32;
    data[8..12].copy_from_slice(&at.to_le_bytes());
    data.extend(directory);
    data
}

/// The shareware WAD with E1M1 changed.
pub fn with_e1m1(change: impl FnOnce(&mut MapLumps)) -> Wad {
    let mut wad = super::shareware_wad();
    let marker = wad.get_num_for_name("E1M1").unwrap();
    let mut lumps = MapLumps(
        (marker..=marker + 10)
            .map(|lump| (lump_name_str(wad.lump_name(lump)), wad.lump(lump).to_vec()))
            .collect(),
    );
    change(&mut lumps);
    wad.add_wad(pwad(&lumps.0), "the changed E1M1").unwrap();
    wad
}

/// Starts a game for one player on E1M1.
pub fn start(wad: &Wad) -> Result<World, WadError> {
    let data = RenderData::new(wad)?;
    let pictures = Pictures { wad, data: &data };
    let settings = GameSettings::single_player(GameMode::Shareware, Skill::Hard, 1, 1);
    World::new(wad, &pictures, settings)
}

/// What the game says to E1M1 with this change.
///
/// # Panics
///
/// If it plays it.
pub fn refusal(change: impl FnOnce(&mut MapLumps)) -> String {
    match start(&with_e1m1(change)) {
        Ok(_) => panic!("the map is played"),
        Err(err) => err.to_string(),
    }
}
