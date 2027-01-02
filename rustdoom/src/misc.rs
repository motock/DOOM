//! Files the game writes and reads, after `m_misc.c`.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

pub mod net_settings;
pub mod own_settings;
pub mod settings;

/// `M_WriteFile`, but the file is either written whole or left as it
/// was: the bytes go to a new file beside it, which then takes its
/// name.
pub fn write_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    // A link is followed, so that what it points to is replaced.
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mut name = OsString::from(
        path.file_name()
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?,
    );
    name.push(format!(".{}.tmp", std::process::id()));
    let temporary: PathBuf = path.with_file_name(name);

    let written = File::create(&temporary)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&temporary, &path));
    if written.is_err() {
        // Nothing to add when this fails too: the error is the first.
        let _ = fs::remove_file(&temporary);
    }
    written
}

/// The first `limit` bytes of a file, or all of a shorter one.
///
/// Only of an ordinary file: a pipe of that name would keep the game
/// waiting, and a device may never end.
pub fn read_file(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    // Before it is opened, for that alone waits at a pipe.
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    let mut bytes = Vec::new();
    File::open(path)?.take(limit).read_to_end(&mut bytes)?;
    Ok(bytes)
}
