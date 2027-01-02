//! How the build script finds the libraries of the window.

#[path = "../build/library_dirs.rs"]
mod library_dirs;

use std::ffi::OsString;
use std::path::Path;

use library_dirs::{dirs_in, library_dirs, named_dir};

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

#[test]
fn without_a_program_nothing_is_known() {
    assert_eq!(library_dirs(&[("no-such-program", &[])]), None);
}

#[test]
fn a_directory_that_is_named_is_taken() {
    let here = env!("CARGO_MANIFEST_DIR");
    let dir = named_dir("SDL2_LIB_DIR", Some(here.into()));
    assert_eq!(dir, Ok(Some(here.to_string())));
}

#[test]
fn a_directory_is_named_from_this_package_on() {
    let build = Path::new(env!("CARGO_MANIFEST_DIR")).join("build");
    let dir = named_dir("SDL2_LIB_DIR", Some("build".into()));
    assert_eq!(dir, Ok(Some(build.to_str().unwrap().to_string())));
}

#[test]
fn a_variable_that_is_not_set_or_empty_names_nothing() {
    assert_eq!(named_dir("SDL2_LIB_DIR", None), Ok(None));
    assert_eq!(named_dir("SDL2_LIB_DIR", Some(OsString::new())), Ok(None));
}

#[test]
fn what_is_named_has_to_be_a_directory() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    for wrong in [file.to_str().unwrap(), "no-such-directory"] {
        let err = named_dir("SDL2_LIB_DIR", Some(wrong.into())).unwrap_err();
        assert_eq!(err, format!("SDL2_LIB_DIR: {wrong} is not a directory"));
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
