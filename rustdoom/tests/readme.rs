//! The numbers and names the README tells the players.

use std::path::Path;

use rustdoom::misc::net_settings::NetSettings;
use rustdoom::net::lobby::find::FINDPORT;
use rustdoom::net::udp::DOOMPORT;

/// The section about the menu for playing with others.
fn section() -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md");
    let text = std::fs::read_to_string(file).unwrap();
    let (_, rest) = text
        .split_once("### With others, from the menu")
        .expect("the section");
    let (section, _) = rest.split_once("\n### ").expect("its end");
    // As one line, for the lines are broken anywhere.
    section.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn it_names_the_ports_that_are_listened_on() {
    let section = section();
    assert!(section.contains(&format!("listens on UDP port {DOOMPORT}")));
    assert!(section.contains(&format!("UDP port {FINDPORT} for those who look")));
}

#[test]
fn it_names_the_file_of_the_name_and_the_address() {
    let file = NetSettings::file(Path::new("~/.doomrc"));
    assert!(section().contains(&format!("`{}`", file.display())));
}
