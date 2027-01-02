//! Where a library lies, as programs like `pkg-config` tell it. Apart
//! from the rest of the build script so that it can be tested.

use std::process::Command;

/// The directories that the first of these programs to succeed names
/// with `-L`, or `None` when none of them does. There may be no
/// directories: then the linker finds the library by itself.
pub fn library_dirs(tries: &[(&str, &[&str])]) -> Option<Vec<String>> {
    tries.iter().find_map(|(program, args)| {
        let output = Command::new(program).args(*args).output().ok()?;
        output
            .status
            .success()
            .then(|| dirs_in(&String::from_utf8_lossy(&output.stdout)))
    })
}

/// The directories in the options of a linker. One can follow its `-L`
/// at once or as the next word.
pub fn dirs_in(options: &str) -> Vec<String> {
    let mut dirs = Vec::new();
    let mut words = options.split_whitespace();
    while let Some(word) = words.next() {
        let dir = match word.strip_prefix("-L") {
            Some("") => words.next(),
            dir => dir,
        };
        dirs.extend(dir.map(str::to_string));
    }
    dirs
}
