//! Maps made by chance as the game sees them: it finds the sectors of the
//! text at their places, and draws all of the screen wherever one stands.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::random_map::{random_map, Numbers, SIZE, SQUARES};
use common::shareware_wad;
use common::views::Eyes;
use rustdoom::addons::add_map_data;
use rustdoom::mapmaker::lines::sector_at;
use rustdoom::mapmaker::text::Source;
use rustdoom::mapmaker::{compile, Point};
use rustdoom::play::GameMode;
use rustdoom::rdata::RenderData;

/// How far from all walls one has to stand. Nearer to one than a player
/// gets, the original too may leave something out.
const AWAY: i32 = 16;

fn look_around(seed: u64) -> usize {
    let text = random_map(seed);
    let mut wad = shareware_wad();
    let data = RenderData::new(&wad).unwrap();
    let file = compile(&text, &wad, &data, GameMode::Shareware).unwrap();
    add_map_data(&mut wad, &data, GameMode::Shareware, file, "chance").unwrap();

    let source = Source::parse(&text).unwrap();
    let mut eyes = Eyes::new(&wad, "E1M1");
    let mut numbers = Numbers::new(seed);
    let mut looked = 0;
    for _ in 0..40 {
        let [x, y] = [0; 2].map(|_| numbers.below(SQUARES * SIZE));
        let sector = sector_at(&source, Point { x, y }).unwrap();
        let around = [(AWAY, 0), (-AWAY, 0), (0, AWAY), (0, -AWAY)].map(|(dx, dy)| {
            sector_at(
                &source,
                Point {
                    x: x + dx,
                    y: y + dy,
                },
            )
            .unwrap()
        });
        let Some(sector) = sector.filter(|_| around.iter().all(|&s| s == sector)) else {
            continue;
        };
        assert_eq!(eyes.sector(x, y), sector, "seed {seed}: {x},{y}");
        let degrees = numbers.below(360) as u32;
        let undrawn = eyes.undrawn(x, y, degrees);
        assert_eq!(undrawn, 0, "seed {seed}: {x},{y} at {degrees}");
        looked += 1;
    }
    looked
}

#[test]
fn nothing_is_left_out_of_maps_made_by_chance() {
    let looked: usize = (0..25).map(look_around).sum();
    assert!(looked > 300, "{looked}");
}

#[test]
fn a_wall_that_is_missing_is_seen() {
    let wad = common::spoil::with_e1m1(|map| {
        // The texture in the middle of every side.
        for side in map.lump("SIDEDEFS").chunks_exact_mut(30) {
            side[20..28].copy_from_slice(b"-\0\0\0\0\0\0\0");
        }
    });
    let mut eyes = Eyes::new(&wad, "E1M1");
    assert!(eyes.undrawn(1056, -3616, 90) > 1000);
    let plain = shareware_wad();
    assert_eq!(Eyes::new(&plain, "E1M1").undrawn(1056, -3616, 90), 0);
}
