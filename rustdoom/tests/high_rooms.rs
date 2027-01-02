//! A room as high as a room can be, seen from the middle: its floor and
//! ceiling are further outside of the view than 16 bits count rows.

mod common;

use common::spoil::{start, with_e1m1};
use rustdoom::angle::Angle;
use rustdoom::fixed::Fixed;
use rustdoom::rdata::RenderData;
use rustdoom::render::{Renderer, SCREENHEIGHT, SCREENWIDTH};

#[test]
fn a_room_as_high_as_can_be_is_drawn() {
    // The sector player 1 starts in: its floor and ceiling.
    let wad = with_e1m1(|map| map.put("SECTORS", 26 * 38, &[i16::MIN, i16::MAX]));
    let mut world = start(&wad).unwrap();
    let mut data = RenderData::new(&wad).unwrap();
    let mut renderer = Renderer::new(&wad, &data).unwrap();
    let scene = world.scene(0);

    for eighth in 0..8 {
        let mut screen = vec![0u8; SCREENWIDTH * SCREENHEIGHT];
        let mut view = world.view(0);
        view.z = Fixed::from_int(41);
        view.angle = Angle(eighth << 29);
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
}
