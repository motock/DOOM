//! How the build script finds the libraries of the window.

#[path = "../build/library_dirs.rs"]
mod library_dirs;

use library_dirs::{dirs_in, library_dirs};

#[test]
fn the_directories_are_taken_from_the_options() {
    assert_eq!(dirs_in("-L/opt/lib -lSDL2"), ["/opt/lib"]);
    assert_eq!(dirs_in("-L /opt/lib -lSDL2"), ["/opt/lib"]);
    assert_eq!(dirs_in("-L/a -lSDL2 -L /b\n"), ["/a", "/b"]);
}

#[test]
fn options_without_a_directory_give_none() {
    for options in ["", "-lSDL2", "-Wl,-rpath,/opt/lib -lSDL2", "-L"] {
        assert!(dirs_in(options).is_empty(), "{options}");
    }
}

#[cfg(unix)]
#[test]
fn the_first_program_that_succeeds_is_believed() {
    let missing: (&str, &[&str]) = ("no-such-program", &[]);
    let failing: (&str, &[&str]) = ("sh", &["-c", "echo -L/wrong; exit 1"]);
    let one: (&str, &[&str]) = ("sh", &["-c", "echo -L/one"]);
    let two: (&str, &[&str]) = ("sh", &["-c", "echo -L/two"]);
    assert_eq!(
        library_dirs(&[missing, failing, one, two]),
        Some(vec!["/one".to_string()])
    );
    assert_eq!(library_dirs(&[missing, failing]), None);
    // It is where the linker looks anyway.
    assert_eq!(
        library_dirs(&[("sh", &["-c", "echo -lSDL2"])]),
        Some(vec![])
    );
}
