//! The settings the C game does not have: those of the menus for
//! playing with others, and whether the game moves smoothly.
//!
//! They are together in the file of [`NetSettings`], which has its name
//! from when there were no others. Each reads what it knows and passes
//! over the rest.

use std::io::{self, ErrorKind};
use std::path::Path;

use super::net_settings::{value, NetSettings, LIMIT};
use super::{read_file, write_file};

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OwnSettings {
    pub net: NetSettings,
    /// Whether frames are drawn between the tics.
    pub smooth: bool,
}

impl Default for OwnSettings {
    fn default() -> OwnSettings {
        OwnSettings {
            net: NetSettings::default(),
            smooth: true,
        }
    }
}

impl OwnSettings {
    pub fn parse(file: &[u8]) -> OwnSettings {
        let text = String::from_utf8_lossy(file);
        OwnSettings {
            net: NetSettings::parse(file),
            // A file from before there was this does not say.
            smooth: value(&text, "smooth") != "0",
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = self.net.to_bytes();
        bytes.extend(format!("smooth {}\n", self.smooth as i32).bytes());
        bytes
    }

    /// Without a file they are what they are to begin with.
    pub fn load(file: &Path) -> io::Result<OwnSettings> {
        match read_file(file, LIMIT) {
            Ok(bytes) => Ok(OwnSettings::parse(&bytes)),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(OwnSettings::default()),
            Err(err) => Err(err),
        }
    }

    pub fn store(&self, file: &Path) -> io::Result<()> {
        write_file(file, &self.to_bytes())
    }
}
