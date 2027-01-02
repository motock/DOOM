//! What the menus for playing with others keep from one run to the
//! next: the name of the player and the last address that was typed.
//!
//! They are in a file of their own, beside the one of the other
//! settings. That one is shared with the C game, which writes it
//! without what it does not know.

use std::ffi::OsString;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use super::{read_file, write_file};

/// The most bytes that are read: the file has a few short lines.
pub(super) const LIMIT: u64 = 4096;

/// The value of a name: the rest of the first line that begins with it.
/// Empty if there is none.
pub(super) fn value(text: &str, name: &str) -> String {
    let mut lines = text.lines().filter_map(|line| line.split_once(' '));
    let found = lines.find(|(is, _)| *is == name);
    found.map_or(String::new(), |(_, value)| value.trim().to_string())
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct NetSettings {
    pub name: String,
    pub address: String,
}

impl NetSettings {
    /// The file that goes with a file of settings: `.doomrc-net` with
    /// `.doomrc`.
    pub fn file(settings: &Path) -> PathBuf {
        let mut name = OsString::from(settings);
        name.push("-net");
        PathBuf::from(name)
    }

    /// A line for each, its name and its value. What is not known is
    /// passed over, and the first line of a name counts.
    pub fn parse(file: &[u8]) -> NetSettings {
        let text = String::from_utf8_lossy(file);
        NetSettings {
            name: value(&text, "name"),
            address: value(&text, "address"),
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        format!("name {}\naddress {}\n", self.name, self.address).into_bytes()
    }

    /// Without a file there is nothing in them.
    pub fn load(file: &Path) -> io::Result<NetSettings> {
        match read_file(file, LIMIT) {
            Ok(bytes) => Ok(NetSettings::parse(&bytes)),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(NetSettings::default()),
            Err(err) => Err(err),
        }
    }

    pub fn store(&self, file: &Path) -> io::Result<()> {
        write_file(file, &self.to_bytes())
    }
}
