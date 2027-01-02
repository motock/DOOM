//! A wall that ends 32768 units from the eye: one more than a
//! fixed-point number can hold, so that the distance comes out as the
//! most negative number.

mod common;

use common::spoil::{start, with_e1m1};
use rustdoom::angle::Angle;
use rustdoom::fixed::Fixed;
use rustdoom::rdata::RenderData;
use rustdoom::render::{Renderer, SCREENHEIGHT, SCREENWIDTH};

#[test]
fn a_wall_32768_units_away_is_drawn() {
    // One subsector of one seg, which runs between vertexes 0 and 1.
    let wad = with_e1m1(|map| {
        map.lump("NODES").clear();
        map.put("SSECTORS", 0, &[1, 0]);
        map.put("SEGS", 0, &[0, 1]);
        map.put("VERTEXES", 0, &[16384, 6456, 8387, -5543]);
    });
    let mut world = start(&wad).unwrap();
    let mut data = RenderData::new(&wad).unwrap();
    let mut renderer = Renderer::new(&wad, &data).unwrap();
    let mut screen = vec![0u8; SCREENWIDTH * SCREENHEIGHT];

    let mut view = world.view(0);
    view.x = Fixed::from_int(-16384);
    view.y = Fixed::ZERO;
    view.angle = Angle(0xed8c_0000);
    let scene = world.scene(0);
    renderer.render_player_view(
        &mut world.level,
        &wad,
        &mut data,
        &view,
        &scene,
        &mut screen,
    );

    assert!(screen.iter().any(|&pixel| pixel != 0), "nothing is drawn");
}
