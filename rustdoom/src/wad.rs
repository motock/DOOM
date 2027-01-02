//! Reading WAD files, after `w_wad.c`.
//!
//! A WAD is DOOM's archive format: a list of named chunks of data
//! called lumps. Several files can be loaded on top of each other, and
//! a lump in a later file takes the place of one with the same name in
//! an earlier file.

use std::fmt;
use std::fs;
use std::io;
use std::path::Path;

/// A lump name: up to eight characters, upper case, padded with zeros.
pub type LumpName = [u8; 8];

/// What can go wrong with a WAD.
#[derive(Debug)]
pub enum WadError {
    /// The file could not be read.
    Io(String, io::Error),
    /// The file does not start with `IWAD` or `PWAD`.
    NotAWad(String),
    /// The file ends before its directory or one of its lumps does.
    Truncated(String),
    /// No lump has this name.
    LumpNotFound(String),
    /// A lump does not hold what it should.
    BadLump(String),
}

impl fmt::Display for WadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WadError::Io(file, err) => write!(f, "couldn't read {file}: {err}"),
            WadError::NotAWad(file) => {
                write!(f, "Wad file {file} doesn't have IWAD or PWAD id")
            }
            WadError::Truncated(file) => write!(f, "Wad file {file} is cut short"),
            WadError::LumpNotFound(name) => write!(f, "W_GetNumForName: {name} not found!"),
            WadError::BadLump(what) => write!(f, "{what}"),
        }
    }
}

impl std::error::Error for WadError {}

/// Makes a lump name from text: cut to eight characters, upper case.
pub fn lump_name(name: &str) -> LumpName {
    let mut out = [0u8; 8];
    for (to, from) in out.iter_mut().zip(name.bytes()) {
        *to = from.to_ascii_uppercase();
    }
    out
}

/// A lump name as stored in a file: everything from the first zero
/// byte on is cleared, as `strncpy` leaves it in the original.
pub fn lump_name_from_bytes(bytes: &[u8]) -> LumpName {
    let mut out = [0u8; 8];
    for (to, &from) in out.iter_mut().zip(bytes) {
        if from == 0 {
            break;
        }
        *to = from;
    }
    out
}

/// A lump name as text, for messages.
pub fn lump_name_str(name: &LumpName) -> String {
    let len = name.iter().position(|&c| c == 0).unwrap_or(8);
    String::from_utf8_lossy(&name[..len]).into_owned()
}

/// Where one lump lives.
#[derive(Clone, Debug)]
struct LumpInfo {
    name: LumpName,
    /// Index into `Wad::files`.
    file: usize,
    position: usize,
    size: usize,
}

/// All the loaded WAD files and the lumps in them.
#[derive(Default)]
pub struct Wad {
    files: Vec<Vec<u8>>,
    lumps: Vec<LumpInfo>,
}

fn read_i32(data: &[u8], at: usize) -> i32 {
    i32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
}

impl Wad {
    pub fn new() -> Wad {
        Wad::default()
    }

    /// `W_AddFile`: loads a file and adds its lumps after those already
    /// there. A file whose name does not end in `wad` becomes one lump,
    /// named after the file.
    pub fn add_file<P: AsRef<Path>>(&mut self, path: P) -> Result<(), WadError> {
        let path = path.as_ref();
        let shown = path.display().to_string();
        let data = fs::read(path).map_err(|err| WadError::Io(shown.clone(), err))?;

        let is_wad = shown.len() >= 3 && shown[shown.len() - 3..].eq_ignore_ascii_case("wad");
        if is_wad {
            self.add_wad(data, &shown)
        } else {
            let base = path.file_stem().map(|s| s.to_string_lossy().into_owned());
            let name = lump_name(&base.unwrap_or_default());
            let file = self.files.len();
            self.lumps.push(LumpInfo {
                name,
                file,
                position: 0,
                size: data.len(),
            });
            self.files.push(data);
            Ok(())
        }
    }

    /// Adds a WAD that is already in memory. `shown` names it in errors.
    pub fn add_wad(&mut self, data: Vec<u8>, shown: &str) -> Result<(), WadError> {
        // Header: the id, the number of lumps, the position of the directory.
        if data.len() < 12 {
            return Err(WadError::Truncated(shown.to_string()));
        }
        if &data[0..4] != b"IWAD" && &data[0..4] != b"PWAD" {
            return Err(WadError::NotAWad(shown.to_string()));
        }

        let numlumps = read_i32(&data, 4);
        let infotableofs = read_i32(&data, 8);
        if numlumps < 0 || infotableofs < 0 {
            return Err(WadError::Truncated(shown.to_string()));
        }
        let (numlumps, infotableofs) = (numlumps as usize, infotableofs as usize);

        // Directory entries: position, size, eight characters of name.
        const ENTRY: usize = 16;
        let end = numlumps
            .checked_mul(ENTRY)
            .and_then(|len| len.checked_add(infotableofs))
            .filter(|&end| end <= data.len())
            .ok_or_else(|| WadError::Truncated(shown.to_string()))?;

        // Nothing is added unless the whole directory is good.
        let file = self.files.len();
        let mut lumps = Vec::with_capacity(numlumps);
        for entry in data[infotableofs..end].chunks_exact(ENTRY) {
            let position = read_i32(entry, 0);
            let size = read_i32(entry, 4);
            if position < 0 || size < 0 {
                return Err(WadError::Truncated(shown.to_string()));
            }
            let (position, size) = (position as usize, size as usize);
            // Empty lumps, such as map markers, may point anywhere.
            if size > 0 && position.checked_add(size).is_none_or(|e| e > data.len()) {
                return Err(WadError::Truncated(shown.to_string()));
            }
            lumps.push(LumpInfo {
                name: lump_name_from_bytes(&entry[8..16]),
                file,
                position,
                size,
            });
        }

        self.lumps.append(&mut lumps);
        self.files.push(data);
        Ok(())
    }

    /// Puts the lumps of other files after those already there, which is
    /// what adding those files one by one does.
    pub(crate) fn append(&mut self, mut other: Wad) {
        for lump in &mut other.lumps {
            lump.file += self.files.len();
        }
        self.files.append(&mut other.files);
        self.lumps.append(&mut other.lumps);
    }

    /// A number that tells one set of files from another: FNV-1a over
    /// the name, the place and the length of every lump, and over what is
    /// in those of the files that were added to the first. Of the first
    /// one that is not looked at: it is a game that everybody has, and
    /// the others may be changed from one day to the next without a lump
    /// getting longer.
    pub fn sum(&self) -> u32 {
        let mut sum: u32 = 2166136261;
        let mut add = |bytes: &[u8]| {
            for &byte in bytes {
                sum = (sum ^ byte as u32).wrapping_mul(16777619);
            }
        };
        for (number, lump) in self.lumps.iter().enumerate() {
            add(&lump.name);
            add(&(lump.position as u32).to_le_bytes());
            add(&(lump.size as u32).to_le_bytes());
            if lump.file > 0 {
                add(self.lump(number));
            }
        }
        sum
    }

    /// How many maps the files have that were added to the first.
    pub fn added_maps(&self) -> usize {
        let things = lump_name("THINGS");
        let added = |lump: &&LumpInfo| lump.file > 0 && lump.name == things;
        self.lumps.iter().filter(added).count()
    }

    /// `W_NumLumps`
    pub fn num_lumps(&self) -> usize {
        self.lumps.len()
    }

    /// `W_CheckNumForName`: the number of the last lump with this name,
    /// in any letter case.
    pub fn check_num_for_name(&self, name: &str) -> Option<usize> {
        let wanted = lump_name(name);
        // Scan backwards so patch lump files take precedence.
        self.lumps.iter().rposition(|lump| lump.name == wanted)
    }

    /// `W_GetNumForName`: as above, but a missing lump is an error.
    pub fn get_num_for_name(&self, name: &str) -> Result<usize, WadError> {
        self.check_num_for_name(name)
            .ok_or_else(|| WadError::LumpNotFound(name.to_string()))
    }

    /// `W_LumpLength`: the size of a lump in bytes.
    pub fn lump_length(&self, lump: usize) -> usize {
        self.lumps[lump].size
    }

    /// The name of a lump.
    pub fn lump_name(&self, lump: usize) -> &LumpName {
        &self.lumps[lump].name
    }

    /// `W_CacheLumpNum`: the contents of a lump.
    pub fn lump(&self, lump: usize) -> &[u8] {
        let info = &self.lumps[lump];
        if info.size == 0 {
            return &[];
        }
        &self.files[info.file][info.position..info.position + info.size]
    }

    /// `W_CacheLumpName`: the contents of the lump with this name.
    pub fn lump_by_name(&self, name: &str) -> Result<&[u8], WadError> {
        Ok(self.lump(self.get_num_for_name(name)?))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Builds a WAD in memory from names and contents.
    pub(crate) fn build_wad(id: &[u8; 4], lumps: &[(&str, &[u8])]) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(id);
        data.extend_from_slice(&(lumps.len() as i32).to_le_bytes());
        data.extend_from_slice(&[0; 4]);

        let mut directory = Vec::new();
        for (name, contents) in lumps {
            directory.extend_from_slice(&(data.len() as i32).to_le_bytes());
            directory.extend_from_slice(&(contents.len() as i32).to_le_bytes());
            directory.extend_from_slice(&lump_name(name));
            data.extend_from_slice(contents);
        }

        let infotableofs = data.len() as i32;
        data[8..12].copy_from_slice(&infotableofs.to_le_bytes());
        data.extend_from_slice(&directory);
        data
    }

    #[test]
    fn names() {
        assert_eq!(&lump_name("e1m1"), b"E1M1\0\0\0\0");
        assert_eq!(&lump_name("averylongname"), b"AVERYLON");
        assert_eq!(&lump_name_from_bytes(b"AB\0junk!"), b"AB\0\0\0\0\0\0");
        assert_eq!(lump_name_str(&lump_name("playpal")), "PLAYPAL");
    }

    #[test]
    fn finds_lumps_in_any_case() {
        let mut wad = Wad::new();
        wad.add_wad(build_wad(b"IWAD", &[("ONE", b"1"), ("TWO", b"22")]), "test")
            .unwrap();

        assert_eq!(wad.num_lumps(), 2);
        assert_eq!(wad.check_num_for_name("two"), Some(1));
        assert_eq!(wad.lump_length(1), 2);
        assert_eq!(wad.lump_by_name("One").unwrap(), b"1");
        assert_eq!(wad.check_num_for_name("three"), None);
        assert!(matches!(
            wad.get_num_for_name("three"),
            Err(WadError::LumpNotFound(_))
        ));
    }

    #[test]
    fn later_files_take_precedence() {
        let mut wad = Wad::new();
        wad.add_wad(
            build_wad(b"IWAD", &[("SAME", b"old"), ("OTHER", b"x")]),
            "a",
        )
        .unwrap();
        wad.add_wad(build_wad(b"PWAD", &[("SAME", b"new")]), "b")
            .unwrap();

        assert_eq!(wad.num_lumps(), 3);
        assert_eq!(wad.get_num_for_name("same").unwrap(), 2);
        assert_eq!(wad.lump_by_name("SAME").unwrap(), b"new");
        assert_eq!(wad.lump(0), b"old");
    }

    #[test]
    fn rejects_bad_files() {
        let mut wad = Wad::new();
        assert!(matches!(
            wad.add_wad(b"NOPE00000000".to_vec(), "x"),
            Err(WadError::NotAWad(_))
        ));
        assert!(matches!(
            wad.add_wad(b"IWAD".to_vec(), "x"),
            Err(WadError::Truncated(_))
        ));

        let mut cut = build_wad(b"IWAD", &[("ONE", b"1")]);
        cut.truncate(cut.len() - 1);
        assert!(matches!(wad.add_wad(cut, "x"), Err(WadError::Truncated(_))));
        assert_eq!(wad.num_lumps(), 0);
    }
}
