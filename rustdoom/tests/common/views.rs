//! Looks at a map from some places, for spots at which nothing is drawn:
//! there the screen keeps what was on it before (a "hall of mirrors").

use rustdoom::angle::Angle;
use rustdoom::fixed::Fixed;
use rustdoom::level::Level;
use rustdoom::rdata::{Pictures, RenderData};
use rustdoom::render::{point_in_subsector, Renderer, Scene, View, SCREENHEIGHT, SCREENWIDTH};
use rustdoom::wad::Wad;

/// How high the eyes of a player are.
const VIEWHEIGHT: i32 = 41;

pub struct Eyes<'a> {
    wad: &'a Wad,
    data: RenderData,
    pub level: Level,
    renderer: Renderer,
    scene: Scene,
}

impl<'a> Eyes<'a> {
    pub fn new(wad: &'a Wad, map: &str) -> Eyes<'a> {
        let data = RenderData::new(wad).unwrap();
        let pictures = Pictures { wad, data: &data };
        let level = Level::load(wad, map, &pictures).unwrap();
        let mut renderer = Renderer::new(wad, &data).unwrap();
        renderer.set_view_size(11, 0);
        let scene = Scene {
            things: vec![Vec::new(); level.sectors.len()],
            ..Scene::default()
        };
        Eyes {
            wad,
            data,
            level,
            renderer,
            scene,
        }
    }

    /// The sector of a place.
    pub fn sector(&self, x: i32, y: i32) -> usize {
        let (x, y) = (Fixed::from_int(x), Fixed::from_int(y));
        self.level.subsectors[point_in_subsector(&self.level, x, y)].sector
    }

    /// How many spots of the screen are not drawn by who stands there and
    /// looks in this direction, in degrees.
    pub fn undrawn(&mut self, x: i32, y: i32, degrees: u32) -> usize {
        let floor = self.level.sectors[self.sector(x, y)].floorheight;
        let view = View {
            x: Fixed::from_int(x),
            y: Fixed::from_int(y),
            z: floor + Fixed::from_int(VIEWHEIGHT),
            angle: Angle((degrees as u64 * (1 << 32) / 360) as u32),
            extralight: 0,
            fixedcolormap: 0,
        };
        // What is drawn is the same whatever was there before.
        let [black, white] = [0, 4].map(|before| {
            let mut screen = vec![before; SCREENWIDTH * SCREENHEIGHT];
            self.renderer.render_player_view(
                &mut self.level,
                self.wad,
                &mut self.data,
                &view,
                &self.scene,
                &mut screen,
            );
            screen
        });
        let different = black.iter().zip(&white).filter(|(a, b)| a != b);
        different.count()
    }
}
