//! Takes the words of the finale from the C game's `d_englsh.h`, so
//! that they stay in the one place they have in this repository.

use std::env;
use std::fs;
use std::path::Path;

const NAMES: [&str; 27] = [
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

/// The string literals of a line of C, still with their escapes.
fn literals(line: &str, out: &mut String) {
    let mut inside = false;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => inside = !inside,
            '\\' if inside => {
                out.push(c);
                out.extend(chars.next());
            }
            _ if inside => out.push(c),
            _ => {}
        }
    }
}

fn main() {
    let header = Path::new("../linuxdoom-1.10/d_englsh.h");
    println!("cargo:rerun-if-changed={}", header.display());
    let source = fs::read_to_string(header)
        .unwrap_or_else(|err| panic!("the finale needs {}: {err}", header.display()));
    let lines: Vec<&str> = source.lines().collect();

    let mut out = String::new();
    for name in NAMES {
        let start = lines
            .iter()
            .position(|line| {
                let mut words = line.split_whitespace();
                words.next() == Some("#define") && words.next() == Some(name)
            })
            .unwrap_or_else(|| panic!("{name} is not in {}", header.display()));

        // The definition goes on while lines end with a backslash.
        let mut text = String::new();
        let mut at = start;
        loop {
            let line = lines[at].trim_end();
            let rest = if at == start {
                line.split_once(name).map_or("", |(_, rest)| rest)
            } else {
                line
            };
            literals(rest, &mut text);
            if !line.ends_with('\\') {
                break;
            }
            at += 1;
        }
        out.push_str(&format!("pub const {name}: &str = \"{text}\";\n"));
    }

    let dir = env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    fs::write(Path::new(&dir).join("finale_text.rs"), out).expect("the output can be written");
}
