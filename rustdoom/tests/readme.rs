//! The numbers and names the README tells the players.

mod common;

use std::path::Path;

use rustdoom::mapmaker::compile;
use rustdoom::misc::net_settings::NetSettings;
use rustdoom::net::lobby::find::FINDPORT;
use rustdoom::net::udp::DOOMPORT;
use rustdoom::play::GameMode;
use rustdoom::rdata::RenderData;

#[test]
fn its_map_can_be_made() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md");
    let text = std::fs::read_to_string(file).unwrap();
    let (_, rest) = text.split_once("## Writing a map").expect("the section");
    let (_, rest) = rest.split_once("    # Everything").expect("the map");
    let (map, _) = rest.split_once("\n\nThere is one thing").expect("its end");
    let wad = common::shareware_wad();
    let data = RenderData::new(&wad).unwrap();
    compile(&format!("#{map}"), &wad, &data, GameMode::Shareware).unwrap();
}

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
