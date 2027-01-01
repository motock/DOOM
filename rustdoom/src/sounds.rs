//! The tables of sound effects and music, after `sounds.c`. The names
//! are those of lumps in the WAD file: `DS` goes before the name of a
//! sound effect and `D_` before that of a piece of music.

pub mod channels;
pub mod mixer;
pub mod player;

use crate::info::SFX_PISTOL;

/// SoundFX struct (`sfxinfo_t`).
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct SfxInfo {
    /// up to 6-character name
    pub name: &'static str,
    /// Sfx singularity (only one at a time)
    pub singularity: bool,
    /// Sfx priority
    pub priority: i32,
    /// referenced sound if a link
    pub link: Option<usize>,
    /// pitch if a link
    pub pitch: i32,
    /// volume if a link
    pub volume: i32,
}

const fn sfx(
    name: &'static str,
    singularity: bool,
    priority: i32,
    link: Option<usize>,
    pitch: i32,
    volume: i32,
) -> SfxInfo {
    SfxInfo {
        name,
        singularity,
        priority,
        link,
        pitch,
        volume,
    }
}

/// Information about all the sfx (`S_sfx`), by the `SFX_` numbers.
pub static S_SFX: [SfxInfo; 109] = [
    // S_sfx[0] needs to be a dummy for odd reasons.
    sfx("none", false, 0, None, -1, -1),
    sfx("pistol", false, 64, None, -1, -1),
    sfx("shotgn", false, 64, None, -1, -1),
    sfx("sgcock", false, 64, None, -1, -1),
    sfx("dshtgn", false, 64, None, -1, -1),
    sfx("dbopn", false, 64, None, -1, -1),
    sfx("dbcls", false, 64, None, -1, -1),
    sfx("dbload", false, 64, None, -1, -1),
    sfx("plasma", false, 64, None, -1, -1),
    sfx("bfg", false, 64, None, -1, -1),
    sfx("sawup", false, 64, None, -1, -1),
    sfx("sawidl", false, 118, None, -1, -1),
    sfx("sawful", false, 64, None, -1, -1),
    sfx("sawhit", false, 64, None, -1, -1),
    sfx("rlaunc", false, 64, None, -1, -1),
    sfx("rxplod", false, 70, None, -1, -1),
    sfx("firsht", false, 70, None, -1, -1),
    sfx("firxpl", false, 70, None, -1, -1),
    sfx("pstart", false, 100, None, -1, -1),
    sfx("pstop", false, 100, None, -1, -1),
    sfx("doropn", false, 100, None, -1, -1),
    sfx("dorcls", false, 100, None, -1, -1),
    sfx("stnmov", false, 119, None, -1, -1),
    sfx("swtchn", false, 78, None, -1, -1),
    sfx("swtchx", false, 78, None, -1, -1),
    sfx("plpain", false, 96, None, -1, -1),
    sfx("dmpain", false, 96, None, -1, -1),
    sfx("popain", false, 96, None, -1, -1),
    sfx("vipain", false, 96, None, -1, -1),
    sfx("mnpain", false, 96, None, -1, -1),
    sfx("pepain", false, 96, None, -1, -1),
    sfx("slop", false, 78, None, -1, -1),
    sfx("itemup", true, 78, None, -1, -1),
    sfx("wpnup", true, 78, None, -1, -1),
    sfx("oof", false, 96, None, -1, -1),
    sfx("telept", false, 32, None, -1, -1),
    sfx("posit1", true, 98, None, -1, -1),
    sfx("posit2", true, 98, None, -1, -1),
    sfx("posit3", true, 98, None, -1, -1),
    sfx("bgsit1", true, 98, None, -1, -1),
    sfx("bgsit2", true, 98, None, -1, -1),
    sfx("sgtsit", true, 98, None, -1, -1),
    sfx("cacsit", true, 98, None, -1, -1),
    sfx("brssit", true, 94, None, -1, -1),
    sfx("cybsit", true, 92, None, -1, -1),
    sfx("spisit", true, 90, None, -1, -1),
    sfx("bspsit", true, 90, None, -1, -1),
    sfx("kntsit", true, 90, None, -1, -1),
    sfx("vilsit", true, 90, None, -1, -1),
    sfx("mansit", true, 90, None, -1, -1),
    sfx("pesit", true, 90, None, -1, -1),
    sfx("sklatk", false, 70, None, -1, -1),
    sfx("sgtatk", false, 70, None, -1, -1),
    sfx("skepch", false, 70, None, -1, -1),
    sfx("vilatk", false, 70, None, -1, -1),
    sfx("claw", false, 70, None, -1, -1),
    sfx("skeswg", false, 70, None, -1, -1),
    sfx("pldeth", false, 32, None, -1, -1),
    sfx("pdiehi", false, 32, None, -1, -1),
    sfx("podth1", false, 70, None, -1, -1),
    sfx("podth2", false, 70, None, -1, -1),
    sfx("podth3", false, 70, None, -1, -1),
    sfx("bgdth1", false, 70, None, -1, -1),
    sfx("bgdth2", false, 70, None, -1, -1),
    sfx("sgtdth", false, 70, None, -1, -1),
    sfx("cacdth", false, 70, None, -1, -1),
    sfx("skldth", false, 70, None, -1, -1),
    sfx("brsdth", false, 32, None, -1, -1),
    sfx("cybdth", false, 32, None, -1, -1),
    sfx("spidth", false, 32, None, -1, -1),
    sfx("bspdth", false, 32, None, -1, -1),
    sfx("vildth", false, 32, None, -1, -1),
    sfx("kntdth", false, 32, None, -1, -1),
    sfx("pedth", false, 32, None, -1, -1),
    sfx("skedth", false, 32, None, -1, -1),
    sfx("posact", true, 120, None, -1, -1),
    sfx("bgact", true, 120, None, -1, -1),
    sfx("dmact", true, 120, None, -1, -1),
    sfx("bspact", true, 100, None, -1, -1),
    sfx("bspwlk", true, 100, None, -1, -1),
    sfx("vilact", true, 100, None, -1, -1),
    sfx("noway", false, 78, None, -1, -1),
    sfx("barexp", false, 60, None, -1, -1),
    sfx("punch", false, 64, None, -1, -1),
    sfx("hoof", false, 70, None, -1, -1),
    sfx("metal", false, 70, None, -1, -1),
    sfx("chgun", false, 64, Some(SFX_PISTOL), 150, 0),
    sfx("tink", false, 60, None, -1, -1),
    sfx("bdopn", false, 100, None, -1, -1),
    sfx("bdcls", false, 100, None, -1, -1),
    sfx("itmbk", false, 100, None, -1, -1),
    sfx("flame", false, 32, None, -1, -1),
    sfx("flamst", false, 32, None, -1, -1),
    sfx("getpow", false, 60, None, -1, -1),
    sfx("bospit", false, 70, None, -1, -1),
    sfx("boscub", false, 70, None, -1, -1),
    sfx("bossit", false, 70, None, -1, -1),
    sfx("bospn", false, 70, None, -1, -1),
    sfx("bosdth", false, 70, None, -1, -1),
    sfx("manatk", false, 70, None, -1, -1),
    sfx("mandth", false, 70, None, -1, -1),
    sfx("sssit", false, 70, None, -1, -1),
    sfx("ssdth", false, 70, None, -1, -1),
    sfx("keenpn", false, 70, None, -1, -1),
    sfx("keendt", false, 70, None, -1, -1),
    sfx("skeact", false, 70, None, -1, -1),
    sfx("skesit", false, 70, None, -1, -1),
    sfx("skeatk", false, 70, None, -1, -1),
    sfx("radio", false, 60, None, -1, -1),
];

/// Information about all the music (`S_music`), by the `MUS_` numbers;
/// the first is no music.
pub static S_MUSIC: [&str; 68] = [
    "", "e1m1", "e1m2", "e1m3", "e1m4", "e1m5", "e1m6", "e1m7", "e1m8", "e1m9", "e2m1", "e2m2",
    "e2m3", "e2m4", "e2m5", "e2m6", "e2m7", "e2m8", "e2m9", "e3m1", "e3m2", "e3m3", "e3m4", "e3m5",
    "e3m6", "e3m7", "e3m8", "e3m9", "inter", "intro", "bunny", "victor", "introa", "runnin",
    "stalks", "countd", "betwee", "doom", "the_da", "shawn", "ddtblu", "in_cit", "dead", "stlks2",
    "theda2", "doom2", "ddtbl2", "runni2", "dead2", "stlks3", "romero", "shawn2", "messag",
    "count2", "ddtbl3", "ampie", "theda3", "adrian", "messg2", "romer2", "tense", "shawn3",
    "openin", "evil", "ultima", "read_m", "dm2ttl", "dm2int",
];

/// Identifiers for all music in game.
pub const MUS_NONE: usize = 0;
pub const MUS_E1M1: usize = 1;
pub const MUS_E1M2: usize = 2;
pub const MUS_E1M3: usize = 3;
pub const MUS_E1M4: usize = 4;
pub const MUS_E1M5: usize = 5;
pub const MUS_E1M6: usize = 6;
pub const MUS_E1M7: usize = 7;
pub const MUS_E1M8: usize = 8;
pub const MUS_E1M9: usize = 9;
pub const MUS_E2M1: usize = 10;
pub const MUS_E2M2: usize = 11;
pub const MUS_E2M3: usize = 12;
pub const MUS_E2M4: usize = 13;
pub const MUS_E2M5: usize = 14;
pub const MUS_E2M6: usize = 15;
pub const MUS_E2M7: usize = 16;
pub const MUS_E2M8: usize = 17;
pub const MUS_E2M9: usize = 18;
pub const MUS_E3M1: usize = 19;
pub const MUS_E3M2: usize = 20;
pub const MUS_E3M3: usize = 21;
pub const MUS_E3M4: usize = 22;
pub const MUS_E3M5: usize = 23;
pub const MUS_E3M6: usize = 24;
pub const MUS_E3M7: usize = 25;
pub const MUS_E3M8: usize = 26;
pub const MUS_E3M9: usize = 27;
pub const MUS_INTER: usize = 28;
pub const MUS_INTRO: usize = 29;
pub const MUS_BUNNY: usize = 30;
pub const MUS_VICTOR: usize = 31;
pub const MUS_INTROA: usize = 32;
pub const MUS_RUNNIN: usize = 33;
pub const MUS_STALKS: usize = 34;
pub const MUS_COUNTD: usize = 35;
pub const MUS_BETWEE: usize = 36;
pub const MUS_DOOM: usize = 37;
pub const MUS_THE_DA: usize = 38;
pub const MUS_SHAWN: usize = 39;
pub const MUS_DDTBLU: usize = 40;
pub const MUS_IN_CIT: usize = 41;
pub const MUS_DEAD: usize = 42;
pub const MUS_STLKS2: usize = 43;
pub const MUS_THEDA2: usize = 44;
pub const MUS_DOOM2: usize = 45;
pub const MUS_DDTBL2: usize = 46;
pub const MUS_RUNNI2: usize = 47;
pub const MUS_DEAD2: usize = 48;
pub const MUS_STLKS3: usize = 49;
pub const MUS_ROMERO: usize = 50;
pub const MUS_SHAWN2: usize = 51;
pub const MUS_MESSAG: usize = 52;
pub const MUS_COUNT2: usize = 53;
pub const MUS_DDTBL3: usize = 54;
pub const MUS_AMPIE: usize = 55;
pub const MUS_THEDA3: usize = 56;
pub const MUS_ADRIAN: usize = 57;
pub const MUS_MESSG2: usize = 58;
pub const MUS_ROMER2: usize = 59;
pub const MUS_TENSE: usize = 60;
pub const MUS_SHAWN3: usize = 61;
pub const MUS_OPENIN: usize = 62;
pub const MUS_EVIL: usize = 63;
pub const MUS_ULTIMA: usize = 64;
pub const MUS_READ_M: usize = 65;
pub const MUS_DM2TTL: usize = 66;
pub const MUS_DM2INT: usize = 67;
pub const NUMMUSIC: usize = 68;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::info::{NUMSFX, SFX_CHGUN};

    #[test]
    fn the_tables_are_whole() {
        assert_eq!(S_SFX.len(), NUMSFX);
        assert_eq!(S_MUSIC.len(), NUMMUSIC);
        assert_eq!(S_SFX[SFX_CHGUN].link, Some(SFX_PISTOL));
        assert_eq!(S_SFX[SFX_PISTOL].name, "pistol");
        assert_eq!(S_MUSIC[MUS_E1M1], "e1m1");
    }
}
