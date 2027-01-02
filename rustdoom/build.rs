//! Takes the words of the finale, the menus, the status bar, the map and the heads-up display from the C game's
//! `d_englsh.h` and `dstrings.c`, so that they stay in the one place
//! they have in this repository.

use std::env;
use std::fs;
use std::path::Path;

#[path = "build/library_dirs.rs"]
mod library_dirs;
use library_dirs::{library_dirs, named_dir};

const FINALE: [&str; 27] = [
    "E1TEXT",
    "E2TEXT",
    "E3TEXT",
    "E4TEXT",
    "C1TEXT",
    "C2TEXT",
    "C3TEXT",
    "C4TEXT",
    "C5TEXT",
    "C6TEXT",
    "CC_ZOMBIE",
    "CC_SHOTGUN",
    "CC_HEAVY",
    "CC_IMP",
    "CC_DEMON",
    "CC_LOST",
    "CC_CACO",
    "CC_HELL",
    "CC_BARON",
    "CC_ARACH",
    "CC_PAIN",
    "CC_REVEN",
    "CC_MANCU",
    "CC_ARCH",
    "CC_SPIDER",
    "CC_CYBER",
    "CC_HERO",
];

const MENU: [&str; 22] = [
    "DETAILHI",
    "DETAILLO",
    "LOADNET",
    "QLOADNET",
    "QSAVESPOT",
    "SAVEDEAD",
    "QSPROMPT",
    "QLPROMPT",
    "NEWGAME",
    "NIGHTMARE",
    "SWSTRING",
    "MSGOFF",
    "MSGON",
    "NETEND",
    "ENDGAME",
    "DOSY",
    "GAMMALVL0",
    "GAMMALVL1",
    "GAMMALVL2",
    "GAMMALVL3",
    "GAMMALVL4",
    "EMPTYSTRING",
];

const AUTOMAP: [&str; 6] = [
    "AMSTR_FOLLOWON",
    "AMSTR_FOLLOWOFF",
    "AMSTR_GRIDON",
    "AMSTR_GRIDOFF",
    "AMSTR_MARKEDSPOT",
    "AMSTR_MARKSCLEARED",
];

const PLAY: [&str; 43] = [
    "GOTARMBONUS",
    "GOTARMOR",
    "GOTBACKPACK",
    "GOTBERSERK",
    "GOTBFG9000",
    "GOTCELL",
    "GOTCELLBOX",
    "GOTCHAINGUN",
    "GOTCHAINSAW",
    "GOTCLIP",
    "GOTCLIPBOX",
    "GOTHTHBONUS",
    "GOTINVIS",
    "GOTINVUL",
    "GOTLAUNCHER",
    "GOTMAP",
    "GOTMEGA",
    "GOTMSPHERE",
    "GOTPLASMA",
    "GOTROCKBOX",
    "GOTROCKET",
    "GOTSHELLBOX",
    "GOTSHELLS",
    "GOTSHOTGUN",
    "GOTSHOTGUN2",
    "GOTSTIM",
    "GOTSUIT",
    "GOTSUPER",
    "GOTVISOR",
    "GOTMEDINEED",
    "GOTMEDIKIT",
    "GOTBLUECARD",
    "GOTYELWCARD",
    "GOTREDCARD",
    "GOTBLUESKUL",
    "GOTYELWSKUL",
    "GOTREDSKULL",
    "PD_BLUEO",
    "PD_REDO",
    "PD_YELLOWO",
    "PD_BLUEK",
    "PD_REDK",
    "PD_YELLOWK",
];

const STATUS: [&str; 12] = [
    "STSTR_MUS",
    "STSTR_NOMUS",
    "STSTR_DQDON",
    "STSTR_DQDOFF",
    "STSTR_KFAADDED",
    "STSTR_FAADDED",
    "STSTR_NCON",
    "STSTR_NCOFF",
    "STSTR_BEHOLD",
    "STSTR_BEHOLDX",
    "STSTR_CHOPPERS",
    "STSTR_CLEV",
];

/// The lines of a C file without their `//` comments, which are only
/// looked for outside strings.
fn lines_of(path: &Path) -> Vec<String> {
    println!("cargo:rerun-if-changed={}", path.display());
    let source = fs::read_to_string(path)
        .unwrap_or_else(|err| panic!("the build needs {}: {err}", path.display()));
    source
        .lines()
        .map(|line| {
            let mut inside = false;
            let mut before = '\0';
            for (at, c) in line.char_indices() {
                match c {
                    '"' if before != '\\' => inside = !inside,
                    '/' if !inside && before == '/' => return line[..at - 1].to_string(),
                    _ => {}
                }
                before = if before == '\\' && c == '\\' { '\0' } else { c };
            }
            line.to_string()
        })
        .collect()
}

/// The text a `#define` stands for, on one line.
fn definition(lines: &[String], name: &str) -> Option<String> {
    let start = lines.iter().position(|line| {
        let mut words = line.split_whitespace();
        words.next() == Some("#define") && words.next() == Some(name)
    })?;

    // The definition goes on while lines end with a backslash.
    let mut body = String::new();
    let mut at = start;
    loop {
        let line = lines[at].trim_end();
        let rest = if at == start {
            line.split_once(name).map_or("", |(_, rest)| rest)
        } else {
            line
        };
        let more = rest.ends_with('\\');
        body.push_str(rest.strip_suffix('\\').unwrap_or(rest));
        body.push(' ');
        if !more {
            return Some(body);
        }
        at += 1;
    }
}

/// Puts together the string literals of a piece of C, still with
/// their escapes, and what the names between them stand for.
fn expand(lines: &[String], code: &str, out: &mut String) {
    let mut chars = code.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            while let Some(c) = chars.next() {
                match c {
                    '"' => break,
                    '\\' => {
                        out.push(c);
                        out.extend(chars.next());
                    }
                    _ => out.push(c),
                }
            }
        } else if c.is_ascii_alphabetic() || c == '_' {
            let mut name = String::from(c);
            while let Some(&c) = chars.peek() {
                if !(c.is_ascii_alphanumeric() || c == '_') {
                    break;
                }
                name.push(c);
                chars.next();
            }
            let body = definition(lines, &name).unwrap_or_else(|| panic!("{name} is not defined"));
            expand(lines, &body, out);
        }
    }
}

fn constants(lines: &[String], names: &[&str]) -> String {
    let mut out = String::new();
    for name in names {
        let mut text = String::new();
        expand(lines, name, &mut text);
        out.push_str(&format!("pub const {name}: &str = \"{text}\";\n"));
    }
    out
}

/// The entries of the table `endmsg` in `dstrings.c`.
fn quit_messages(strings: &[String], english: &[String]) -> String {
    let start = strings
        .iter()
        .position(|line| line.contains("endmsg["))
        .expect("dstrings.c has endmsg");
    let table = strings[start + 1..].join("\n");
    let table = &table[table.find('{').expect("the table opens") + 1..];

    // Split at the commas outside strings, up to the closing brace.
    let mut entries = Vec::new();
    let mut entry = String::new();
    let mut inside = false;
    let mut before = '\0';
    for c in table.chars() {
        match c {
            '"' if before != '\\' => inside = !inside,
            ',' | '}' if !inside => {
                if !entry.trim().is_empty() {
                    entries.push(std::mem::take(&mut entry));
                }
                if c == '}' {
                    break;
                }
                before = c;
                continue;
            }
            _ => {}
        }
        entry.push(c);
        before = if before == '\\' && c == '\\' { '\0' } else { c };
    }

    let mut out = format!("pub static ENDMSG: [&str; {}] = [\n", entries.len());
    for entry in entries {
        let mut text = String::new();
        expand(english, &entry, &mut text);
        out.push_str(&format!("    \"{text}\",\n"));
    }
    out.push_str("];\n");
    out
}

/// Tells the linker where SDL2 is, when the window is built: in the
/// directory `SDL2_LIB_DIR`, or else where `sdl2-config`, and then
/// `pkg-config`, say with `-L`. The same for SDL2_mixer and
/// `SDL2_MIXER_LIB_DIR`, when that plays the music.
fn find_sdl2() {
    for name in [
        "PKG_CONFIG_PATH",
        "PKG_CONFIG_LIBDIR",
        "PKG_CONFIG_SYSROOT_DIR",
    ] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    if env::var_os("CARGO_FEATURE_SDL2").is_some()
        && !find_library(
            "SDL2_LIB_DIR",
            &[
                ("sdl2-config", &["--libs"]),
                ("pkg-config", &["--libs", "sdl2"]),
            ],
        )
    {
        // The linker may know the place by itself, so this goes on.
        println!(
            "cargo:warning=neither sdl2-config nor pkg-config says where SDL2 is; \
             is it installed? SDL2_LIB_DIR can name its directory"
        );
    }
    if env::var_os("CARGO_FEATURE_SDL2_MIXER").is_some() {
        // It mostly lies beside SDL2, so nothing is said when this does
        // not find it.
        find_library(
            "SDL2_MIXER_LIB_DIR",
            &[("pkg-config", &["--libs", "SDL2_mixer"])],
        );
    }
}

/// Whether the variable or one of the programs knew the library.
fn find_library(variable: &str, tries: &[(&str, &[&str])]) -> bool {
    println!("cargo:rerun-if-env-changed={variable}");
    let dirs = match named_dir(variable, env::var_os(variable)) {
        Ok(Some(dir)) => Some(vec![dir]),
        Ok(None) => library_dirs(tries),
        Err(err) => panic!("{err}"),
    };
    for dir in dirs.iter().flatten() {
        println!("cargo:rustc-link-search=native={dir}");
    }
    dirs.is_some()
}

fn main() {
    find_sdl2();
    let english = lines_of(Path::new("../linuxdoom-1.10/d_englsh.h"));
    let strings = lines_of(Path::new("../linuxdoom-1.10/dstrings.c"));

    let dir = env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let dir = Path::new(&dir);
    fs::write(dir.join("finale_text.rs"), constants(&english, &FINALE))
        .expect("the output can be written");

    let mut hud = Vec::from(["HUSTR_MSGU".to_string()]);
    for episode in 1..=4 {
        for map in 1..=9 {
            hud.push(format!("HUSTR_E{episode}M{map}"));
        }
    }
    hud.extend((1..=32).map(|map| format!("HUSTR_{map}")));
    hud.extend((0..=9).map(|macro_| format!("HUSTR_CHATMACRO{macro_}")));
    hud.extend((1..=5).map(|n| format!("HUSTR_TALKTOSELF{n}")));
    for colour in ["GREEN", "INDIGO", "BROWN", "RED"] {
        hud.push(format!("HUSTR_PLR{colour}"));
    }
    let hud: Vec<&str> = hud.iter().map(String::as_str).collect();
    fs::write(dir.join("hu_text.rs"), constants(&english, &hud))
        .expect("the output can be written");

    fs::write(dir.join("p_text.rs"), constants(&english, &PLAY))
        .expect("the output can be written");

    fs::write(dir.join("am_text.rs"), constants(&english, &AUTOMAP))
        .expect("the output can be written");

    fs::write(dir.join("st_text.rs"), constants(&english, &STATUS))
        .expect("the output can be written");

    let menu = constants(&english, &MENU) + &quit_messages(&strings, &english);
    fs::write(dir.join("menu_text.rs"), menu).expect("the output can be written");
}
