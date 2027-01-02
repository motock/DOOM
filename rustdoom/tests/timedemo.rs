//! The tool's `timedemo`, with which the speed of the drawing is
//! measured. How fast it is depends on the computer, and is not tested.

mod common;

use std::process::{Command, Output};

use common::shareware_path;

fn timedemo(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rustdoom"))
        .args(["timedemo".as_ref(), shareware_path().as_os_str()])
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn every_tic_of_the_demo_is_drawn_once() {
    let output = timedemo(&["DEMO3"]);
    let told = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success());
    assert!(
        told.starts_with("2134 tics, 2134 frames in ") && told.ends_with(" frames a second\n"),
        "{told}"
    );
}

#[test]
fn a_demo_that_is_not_there_is_an_error() {
    let output = timedemo(&["DEMO9"]);
    assert!(!output.status.success());
    let told = String::from_utf8(output.stderr).unwrap();
    assert!(told.contains("DEMO9 not found"), "{told}");
}

#[test]
fn a_tic_can_have_more_than_one_frame() {
    let output = timedemo(&["DEMO3", "2"]);
    let told = String::from_utf8(output.stdout).unwrap();
    assert!(told.starts_with("2134 tics, 4268 frames in "), "{told}");
}

#[test]
fn a_number_of_frames_there_can_not_be_is_refused() {
    for number in ["0", "-1", "256", "two"] {
        let output = timedemo(&["DEMO3", number]);
        assert_eq!(output.status.code(), Some(2), "{number}");
        assert!(output.stderr.starts_with(b"usage: "), "{number}");
    }
}
