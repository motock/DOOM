//! What players tell each other about themselves before a game: their
//! names, and which WAD file they have.

use std::collections::hash_map::RandomState;
use std::fmt;
use std::hash::{BuildHasher, Hasher};

use crate::wad::Wad;

/// The most letters in a name.
pub const NAMESIZE: usize = 12;

/// Up to twelve letters that the game can draw: of a player, or of a
/// file.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub struct Name([u8; NAMESIZE]);

impl Name {
    /// Leaves out what can not be drawn, and what is too long.
    pub fn new(text: &str) -> Name {
        let mut name = Name::default();
        let letters = text.bytes().map(|c| c.to_ascii_uppercase());
        for (to, from) in name.0.iter_mut().zip(letters.filter(|&c| drawn(c))) {
            *to = from;
        }
        name
    }

    pub fn is_empty(&self) -> bool {
        self.0[0] == 0
    }

    /// As it goes into a packet: what is behind the end is 0.
    pub fn to_bytes(&self) -> [u8; NAMESIZE] {
        self.0
    }

    /// `None` for what [`Name::to_bytes`] does not give.
    pub fn from_bytes(bytes: [u8; NAMESIZE]) -> Option<Name> {
        let end = bytes.iter().position(|&c| c == 0).unwrap_or(NAMESIZE);
        let (letters, rest) = bytes.split_at(end);
        let whole = letters.iter().all(|&c| drawn(c)) && rest.iter().all(|&c| c == 0);
        whole.then_some(Name(bytes))
    }
}

/// Whether the font has the letter, or it is a space.
fn drawn(c: u8) -> bool {
    (b' '..=b'_').contains(&c)
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for &c in self.0.iter().take_while(|&&c| c != 0) {
            write!(f, "{}", c as char)?;
        }
        Ok(())
    }
}

/// Which WAD file is played: two games with different ones would not
/// stay the same.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct WadId {
    /// The name of the file, to tell a player. It does not matter: the
    /// same file may be called something else.
    pub name: Name,
    /// [`Wad::directory_sum`]
    pub sum: u32,
}

impl WadId {
    pub fn new(wad: &Wad, file: &str) -> WadId {
        WadId {
            name: Name::new(file),
            sum: wad.directory_sum(),
        }
    }
}

/// A number that nobody can guess who has not seen it. Whoever asks
/// for something sends one and takes only answers that have it.
pub fn new_token() -> u64 {
    // The keys of a hash map are the random numbers there are without
    // another crate.
    RandomState::new().build_hasher().finish()
}
