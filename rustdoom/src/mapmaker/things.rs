//! The things a map can have, by the names the text gives them.

use crate::info::{MOBJINFO, SPRNAMES, STATES};
use crate::wad::Wad;

/// The name and the number of each. Monsters are not among them, nor what
/// only the registered game has a picture of.
pub const THINGS: [(&str, i16); 42] = [
    ("player1", 1),
    ("player2", 2),
    ("player3", 3),
    ("player4", 4),
    ("deathmatch", 11),
    ("teleport", 14),
    // weapons
    ("chainsaw", 2005),
    ("shotgun", 2001),
    ("chaingun", 2002),
    ("rocketlauncher", 2003),
    // ammunition
    ("clip", 2007),
    ("bullets", 2048),
    ("shells", 2008),
    ("shellbox", 2049),
    ("rocket", 2010),
    ("rocketbox", 2046),
    ("backpack", 8),
    // health and armor
    ("stimpack", 2011),
    ("medikit", 2012),
    ("healthbonus", 2014),
    ("armorbonus", 2015),
    ("greenarmor", 2018),
    ("bluearmor", 2019),
    ("soulsphere", 2013),
    // powers
    ("invisibility", 2024),
    ("radiationsuit", 2025),
    ("automap", 2026),
    ("lightamp", 2045),
    // what stands or lies about
    ("barrel", 2035),
    ("lamp", 2028),
    ("techpillar", 48),
    ("candle", 34),
    ("candelabra", 35),
    ("redtorch", 46),
    ("deadplayer", 15),
    ("gibs", 10),
    ("bones", 24),
    ("deadsergeant", 19),
    ("deadtrooper", 18),
    ("deadimp", 20),
    ("deaddemon", 21),
    ("gibbed", 12),
];

/// What has no picture: it marks a place.
const MARKS: [i16; 6] = [1, 2, 3, 4, 11, 14];

/// The number of a thing, if there is one with this name and the game has
/// a picture of it.
pub fn number(name: &str, wad: &Wad) -> Option<i16> {
    let &(_, number) = THINGS.iter().find(|(known, _)| *known == name)?;
    if MARKS.contains(&number) {
        return Some(number);
    }
    let info = MOBJINFO.iter().find(|i| i.doomednum == number as i32)?;
    let sprite = SPRNAMES[STATES[info.spawnstate].sprite];
    let first = |lump| wad.lump_name(lump).starts_with(sprite.as_bytes());
    (0..wad.num_lumps()).any(first).then_some(number)
}
