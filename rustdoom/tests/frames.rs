//! Draws three maps from 240 view points and compares every picture
//! with the one the C game draws.
//!
//! The files in `tests/frames` were written by linuxdoom-1.10 under a
//! debugger: it was stopped at its first frame of a map, with things
//! and the weapon turned off, and made to draw the view from the places
//! of the map's things, at three angles each. A line holds x, y, z and
//! angle of the view, the subsector that point is in, and a hash of the
//! pixels of the view window. Lines that start with `#` give the size
//! of the view and the state of the map at that moment: lights have
//! begun to flicker by then.
//!
//! Needs the shareware `doom1.wad`; see `tests/shareware.rs`.

mod common;

use common::shareware_wad;
use rustdoom::angle::Angle;
use rustdoom::fixed::Fixed;
use rustdoom::level::Level;
use rustdoom::rdata::{Pictures, RenderData};
use rustdoom::render::{point_in_subsector, Renderer, View, SCREENHEIGHT, SCREENWIDTH};

fn check_map(name: &str, views: &str, expected: usize) {
    let Some(wad) = shareware_wad() else { return };
    let mut data = RenderData::new(&wad).unwrap();
    let mut level = Level::load(
        &wad,
        name,
        &Pictures {
            wad: &wad,
            data: &data,
        },
    )
    .unwrap();
    let mut renderer = Renderer::new(&wad, &data).unwrap();
    let mut screen = vec![0u8; SCREENWIDTH * SCREENHEIGHT];

    let mut count = 0;
    for line in views.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();

        if words[0] == "#" {
            let numbers = |from: usize| words[from..].iter().map(|w| w.parse::<i32>().unwrap());
            match words[1] {
                "blocks" => renderer.set_view_size(words[2].parse().unwrap()),
                "sector" => {
                    let v: Vec<i32> = numbers(2).collect();
                    let sector = &mut level.sectors[v[0] as usize];
                    sector.floorheight = Fixed(v[1]);
                    sector.ceilingheight = Fixed(v[2]);
                    sector.lightlevel = v[3] as i16;
                    sector.floorpic = v[4] as i16;
                    sector.ceilingpic = v[5] as i16;
                }
                "textrans" => {
                    for (i, v) in numbers(2).enumerate() {
                        data.texturetranslation[i] = v;
                    }
                }
                "flattrans" => {
                    for (i, v) in numbers(2).enumerate() {
                        data.flattranslation[i] = v;
                    }
                }
                other => panic!("unknown line: {other}"),
            }
            continue;
        }

        let number = |i: usize| -> i64 { words[i].parse().unwrap() };
        let view = View {
            x: Fixed(number(0) as i32),
            y: Fixed(number(1) as i32),
            z: Fixed(number(2) as i32),
            angle: Angle(number(3) as u32),
            extralight: 0,
            fixedcolormap: 0,
        };

        assert_eq!(
            point_in_subsector(&level, view.x, view.y),
            number(4) as usize,
            "{name} view {count}: subsector"
        );

        renderer.render_player_view(&mut level, &wad, &mut data, &view, &mut screen);

        let (left, top, width, height) = renderer.view_window();
        let mut hash: u32 = 2166136261;
        for row in top..top + height {
            for &pixel in &screen[row * SCREENWIDTH + left..row * SCREENWIDTH + left + width] {
                hash = (hash ^ pixel as u32).wrapping_mul(16777619);
            }
        }
        assert_eq!(
            format!("{hash:08x}"),
            words[5],
            "{name} view {count}: picture"
        );
        count += 1;
    }

    assert_eq!(count, expected, "{name}: views checked");
}

#[test]
fn e1m1_draws_as_in_the_c_game() {
    check_map("E1M1", include_str!("frames/E1M1.txt"), 60);
}

#[test]
fn e1m5_draws_as_in_the_c_game() {
    check_map("E1M5", include_str!("frames/E1M5.txt"), 126);
}

#[test]
fn e1m8_draws_as_in_the_c_game() {
    check_map("E1M8", include_str!("frames/E1M8.txt"), 54);
}
