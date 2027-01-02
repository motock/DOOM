//! Maps from other WAD files, as `-file` adds them in `D_DoomMain`.
//!
//! A map of such a file takes the place of the game's map with that name,
//! because the last lump with a name is the one that is found
//! (`W_CheckNumForName`). Everything else still comes from the game's own
//! WAD file: a file with anything in it but maps is refused, since half
//! of what it was made for would be missing.
//!
//! These files come from anywhere. What is wrong with a map is found when
//! its file is added, by setting the map up once, and not in the middle
//! of a game.

use std::fs;
use std::path::Path;

use crate::level::{map_numbers, ML_BLOCKMAP};
use crate::play::{GameMode, GameSettings, Skill, World};
use crate::rdata::{Pictures, RenderData};
use crate::wad::{lump_name_str, Wad, WadError};

/// The lumps of a map, in the order in which they follow its marker.
pub const MAPLUMPS: [&str; 10] = [
    "THINGS", "LINEDEFS", "SIDEDEFS", "VERTEXES", "SEGS", "SSECTORS", "NODES", "SECTORS", "REJECT",
    "BLOCKMAP",
];

/// A file of maps that fit this game.
struct MapFile {
    wad: Wad,
}

impl MapFile {
    /// Reads a file and looks at all that is in it. `shown` names it in
    /// errors.
    fn new(
        data: Vec<u8>,
        shown: &str,
        game: &Wad,
        pictures: &RenderData,
        mode: GameMode,
    ) -> Result<MapFile, WadError> {
        let bad = |what: String| WadError::BadLump(format!("{shown}: {what}"));
        if data.starts_with(b"IWAD") {
            return Err(bad("this is a whole game, not a file of maps".to_string()));
        }
        let mut wad = Wad::new();
        wad.add_wad(data, shown)?;
        if wad.num_lumps() == 0 {
            return Err(bad("there is no map in it".to_string()));
        }

        let name = |lump: usize| lump_name_str(wad.lump_name(lump));
        for marker in (0..wad.num_lumps()).step_by(ML_BLOCKMAP + 1) {
            let map = name(marker);
            let Some((episode, number)) = map_numbers(&map, mode == GameMode::Commercial) else {
                return Err(bad(format!(
                    "{map} is not a map, and only maps can be added"
                )));
            };
            if game.check_num_for_name(&map).is_none() {
                return Err(bad(format!("this game has no map {map} to replace")));
            }
            for (i, wanted) in MAPLUMPS.iter().enumerate() {
                let lump = marker + 1 + i;
                if lump >= wad.num_lumps() || name(lump) != *wanted {
                    return Err(bad(format!("{map} has no lump {wanted} in its place")));
                }
            }

            let pictures = Pictures {
                wad: game,
                data: pictures,
            };
            let settings = GameSettings::single_player(mode, Skill::Medium, episode, number);
            World::new(&wad, &pictures, settings).map_err(|err| bad(format!("{map}: {err}")))?;
        }
        Ok(MapFile { wad })
    }
}

/// Adds the maps of a file to those of the game. `pictures` are those of
/// the game's own file. After an error nothing has been added.
pub fn add_maps(
    game: &mut Wad,
    pictures: &RenderData,
    mode: GameMode,
    path: &Path,
) -> Result<(), WadError> {
    let shown = path.display().to_string();
    let data = fs::read(path).map_err(|err| WadError::Io(shown.clone(), err))?;
    add_map_data(game, pictures, mode, data, &shown)
}

/// The same for a file that is already in memory.
pub fn add_map_data(
    game: &mut Wad,
    pictures: &RenderData,
    mode: GameMode,
    data: Vec<u8>,
    shown: &str,
) -> Result<(), WadError> {
    let file = MapFile::new(data, shown, game, pictures, mode)?;
    game.append(file.wad);
    Ok(())
}

/// Says what is wrong with a file, and adds nothing.
pub fn check_map_data(
    game: &Wad,
    pictures: &RenderData,
    mode: GameMode,
    data: Vec<u8>,
    shown: &str,
) -> Result<(), WadError> {
    MapFile::new(data, shown, game, pictures, mode).map(|_| ())
}
