//! The renderer: draws the view of a map into the 320 by 200 screen.
//!
//! After `r_main.c`, `r_bsp.c`, `r_segs.c`, `r_plane.c`, `r_draw.c` and
//! `r_sky.c`. The state those files keep in global variables is held in
//! a `Renderer`.
//!
//! A frame is drawn in three passes. The map's BSP tree is walked front
//! to back, and walls are drawn column by column as they are met, while
//! the shape of each floor and ceiling seen is noted. Then floors and
//! ceilings are drawn row by row. Last come the things, the walls one
//! can see through, such as gratings, and the player's weapon (see
//! `things`).
//!
//! In low detail mode the view has half as many columns, and each is
//! drawn two pixels wide. The original has drawing functions of their
//! own for it (`R_DrawColumnLow` and the like); here the same ones
//! draw a column `Renderer::pixels` wide.

mod things;

pub use things::{Scene, ThingView, WeaponView};

use crate::angle::{Angle, ANG180, ANG270, ANG90, ANGLETOFINESHIFT, FINEANGLES};
use crate::bbox::{BBox, BOXBOTTOM, BOXLEFT, BOXRIGHT, BOXTOP};
use crate::fixed::{Fixed, FRACBITS, FRACUNIT};
use crate::level::{Level, Node, ML_DONTPEGBOTTOM, ML_DONTPEGTOP, ML_MAPPED, NF_SUBSECTOR};
use crate::rdata::{PictureLookup, Pictures, RenderData};
use crate::tables::{
    fine_cosine, fine_sine, fine_tangent, fine_tangent_past_end, slope_div, tan_to_angle, DBITS,
    SLOPERANGE,
};
use crate::wad::{lump_name, Wad, WadError};

pub const SCREENWIDTH: usize = 320;
pub const SCREENHEIGHT: usize = 200;

/// Height of the status bar.
const SBARHEIGHT: i32 = 32;

/// Fineangles in the screen width: 90 degrees.
const FIELDOFVIEW: usize = 2048;

// Lighting. Walls are lit by their scale on screen, floors by distance.
const LIGHTLEVELS: usize = 16;
const LIGHTSEGSHIFT: u32 = 4;
const MAXLIGHTSCALE: usize = 48;
const LIGHTSCALESHIFT: u32 = 12;
const MAXLIGHTZ: usize = 128;
const LIGHTZSHIFT: u32 = 20;
/// Number of diminishing brightness levels.
const NUMCOLORMAPS: i32 = 32;
const DISTMAP: i32 = 2;

const MAXDRAWSEGS: usize = 256;
const MAXVISPLANES: usize = 128;
const MAXOPENINGS: usize = SCREENWIDTH * 64;
const MAXSEGS: usize = 32;

// Silhouette, needed for clipping segs (mainly) and sprites.
const SIL_BOTTOM: i32 = 1;
const SIL_TOP: i32 = 2;
const SIL_BOTH: i32 = 3;

const ANGLETOSKYSHIFT: u32 = 22;

const HEIGHTBITS: u32 = 12;
const HEIGHTUNIT: i32 = 1 << HEIGHTBITS;

/// Marks a column of a see-through wall as drawn.
const MAXSHORT: i16 = 0x7fff;

/// Where the view is drawn from: what `R_SetupFrame` takes from the
/// player.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct View {
    pub x: Fixed,
    pub y: Fixed,
    /// The height of the eyes.
    pub z: Fixed,
    pub angle: Angle,
    /// Added to every light level: the flash of a gun.
    pub extralight: i32,
    /// When not zero, everything is drawn with this one light table:
    /// the light goggles, invulnerability.
    pub fixedcolormap: i32,
}

/// What a frame is drawn from and into.
struct Cx<'a> {
    level: &'a mut Level,
    wad: &'a Wad,
    data: &'a mut RenderData,
    scene: &'a Scene,
    screen: &'a mut [u8],
}

/// How a column is drawn (`colfunc`).
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum ColFunc {
    /// `R_DrawColumn`
    Base,
    /// `R_DrawFuzzColumn`: the shadow of a thing.
    Fuzz,
    /// `R_DrawTranslatedColumn`, with where its table begins in
    /// `translationtables`.
    Translated(usize),
}

/// A run of screen columns that is closed off by solid walls.
#[derive(Copy, Clone, Default)]
struct ClipRange {
    first: i32,
    last: i32,
}

/// A list with one number for each screen column, as kept by a wall
/// for clipping what is drawn behind it.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum ClipRef {
    None,
    /// Every column holds the height of the view.
    ScreenHeight,
    /// Every column holds -1.
    NegOne,
    /// Column `x` is at `openings[base + x]`.
    Openings(isize),
    /// The lists made for the sprite being drawn.
    SpriteBottom,
    SpriteTop,
}

/// A piece of wall as it was drawn, kept for clipping and for drawing
/// see-through textures afterwards.
#[derive(Copy, Clone, Debug)]
struct DrawSeg {
    curline: usize,
    x1: i32,
    x2: i32,
    scale1: Fixed,
    scale2: Fixed,
    scalestep: Fixed,
    /// 0=none, 1=bottom, 2=top, 3=both
    silhouette: i32,
    /// Do not clip sprites above this.
    bsilheight: Fixed,
    /// Do not clip sprites below this.
    tsilheight: Fixed,
    sprtopclip: ClipRef,
    sprbottomclip: ClipRef,
    /// Where the texture columns of a see-through wall are kept:
    /// column `x` is at `openings[base + x]`.
    maskedtexturecol: Option<isize>,
}

/// The part of the screen that one floor or ceiling covers.
#[derive(Clone)]
struct Visplane {
    height: Fixed,
    picnum: i32,
    lightlevel: i32,
    minx: i32,
    maxx: i32,
    /// First and last row for each column, with a spare column on
    /// either side: column `x` is at `x + 1`. A top of 255 means the
    /// column is empty.
    top: [u8; SCREENWIDTH + 2],
    bottom: [u8; SCREENWIDTH + 2],
}

/// The state of the renderer.
pub struct Renderer {
    // The size of the view, set by `set_view_size`.
    scaledviewwidth: i32,
    viewwidth: i32,
    viewheight: i32,
    viewwindowx: i32,
    viewwindowy: i32,
    centerx: i32,
    centery: i32,
    centerxfrac: Fixed,
    centeryfrac: Fixed,
    projection: Fixed,
    /// 0 for high detail, 1 for low.
    detailshift: u32,

    // Tables that depend on the size of the view.
    /// Maps a view angle to a screen column.
    viewangletox: Vec<i32>,
    /// The view angle of each screen column, and of the right edge.
    xtoviewangle: [Angle; SCREENWIDTH + 1],
    clipangle: Angle,
    yslope: [Fixed; SCREENHEIGHT],
    distscale: [Fixed; SCREENWIDTH],
    /// For each light level and wall scale: the light table to use, as
    /// an offset into `colormaps`.
    scalelight: [[usize; MAXLIGHTSCALE]; LIGHTLEVELS],
    /// For each light level and distance: the same, for floors.
    zlight: [[usize; MAXLIGHTZ]; LIGHTLEVELS],
    pspritescale: Fixed,
    pspriteiscale: Fixed,

    colormaps: Vec<u8>,

    /// The flat that marks a ceiling as open sky.
    pub skyflatnum: i32,
    /// The texture drawn there.
    pub skytexture: i32,
    skytexturemid: Fixed,

    // The view of this frame.
    viewx: Fixed,
    viewy: Fixed,
    viewz: Fixed,
    viewangle: Angle,
    viewcos: Fixed,
    viewsin: Fixed,
    extralight: i32,
    fixedcolormap: Option<usize>,
    /// Counts the frames drawn.
    pub framecount: i32,
    /// Counts the subsectors of the last frame.
    pub sscount: i32,

    // r_bsp
    solidsegs: [ClipRange; MAXSEGS + 2],
    newend: usize,
    drawsegs: Vec<DrawSeg>,
    curline: usize,
    frontsector: usize,
    backsector: Option<usize>,
    floorplane: Option<usize>,
    ceilingplane: Option<usize>,

    // r_plane
    visplanes: Vec<Visplane>,
    openings: Vec<i16>,
    lastopening: usize,
    /// For each column, where the open part of the screen ends.
    floorclip: [i16; SCREENWIDTH],
    ceilingclip: [i16; SCREENWIDTH],
    spanstart: [i32; SCREENHEIGHT],
    planezlight: usize,
    planeheight: Fixed,
    basexscale: Fixed,
    baseyscale: Fixed,
    cachedheight: [Fixed; SCREENHEIGHT],
    cacheddistance: [Fixed; SCREENHEIGHT],
    cachedxstep: [Fixed; SCREENHEIGHT],
    cachedystep: [Fixed; SCREENHEIGHT],

    // r_segs: the wall being drawn.
    segtextured: bool,
    markfloor: bool,
    markceiling: bool,
    maskedtexture: bool,
    toptexture: i32,
    bottomtexture: i32,
    midtexture: i32,
    rw_normalangle: Angle,
    rw_angle1: Angle,
    rw_x: i32,
    rw_stopx: i32,
    rw_centerangle: Angle,
    rw_offset: Fixed,
    rw_distance: Fixed,
    rw_scale: Fixed,
    rw_scalestep: Fixed,
    rw_midtexturemid: Fixed,
    rw_toptexturemid: Fixed,
    rw_bottomtexturemid: Fixed,
    worldtop: i32,
    worldbottom: i32,
    worldhigh: i32,
    worldlow: i32,
    pixhigh: Fixed,
    pixlow: Fixed,
    pixhighstep: Fixed,
    pixlowstep: Fixed,
    topfrac: Fixed,
    topstep: Fixed,
    bottomfrac: Fixed,
    bottomstep: Fixed,
    /// The row of `scalelight` walls are lit from.
    walllights: usize,
    maskedtexturecol: isize,

    // r_draw: the column being drawn.
    dc_colormap: usize,
    dc_x: i32,
    dc_yl: i32,
    dc_yh: i32,
    dc_iscale: Fixed,
    dc_texturemid: Fixed,

    // r_draw: the span being drawn.
    ds_y: i32,
    ds_x1: i32,
    ds_x2: i32,
    ds_colormap: usize,
    ds_xfrac: Fixed,
    ds_yfrac: Fixed,
    ds_xstep: Fixed,
    ds_ystep: Fixed,

    // r_things: see-through walls.
    mfloorclip: ClipRef,
    mceilingclip: ClipRef,
    spryscale: Fixed,
    sprtopscreen: Fixed,

    // r_things
    /// The frames of every sprite.
    sprites: Vec<Vec<things::SpriteFrame>>,
    vissprites: Vec<things::VisSprite>,
    /// For each sector, the frame its things were last added in.
    spritesectors: Vec<i32>,
    sprclipbot: [i16; SCREENWIDTH],
    sprcliptop: [i16; SCREENWIDTH],
    colfunc: ColFunc,
    /// Where the shadow drawing is in its table of offsets.
    pub fuzzpos: usize,
    translationtables: Vec<u8>,
}

const FUZZTABLE: usize = 50;

/// Which neighbour a pixel of a shadow is taken from: the one below
/// (true) or above.
const FUZZBELOW: [bool; FUZZTABLE] = {
    const T: bool = true;
    const F: bool = false;
    [
        T, F, T, F, T, T, F, T, T, F, T, T, T, F, T, T, T, F, F, F, F, T, F, F, T, T, T, T, F, T,
        F, T, T, F, F, T, T, F, F, F, F, T, T, T, T, F, T, T, F, T,
    ]
};

/// `finesine[index]` for an index worked out in a signed number, as
/// `R_ScaleFromGlobalAngle` does. An angle a hair past 180 degrees
/// comes out negative there, and the original then reads the memory
/// before the sine table, which holds the end of the tangent table.
fn fine_sine_signed(index: i32) -> Fixed {
    if index >= 0 {
        fine_sine(index as usize)
    } else {
        fine_tangent((FINEANGLES as i32 / 2 + index) as usize)
    }
}

/// `R_PointOnSide`: which side of a node's dividing line a point is
/// on. Returns 0 for the front and 1 for the back.
pub fn point_on_side(x: Fixed, y: Fixed, node: &Node) -> usize {
    point_on_line_side(x, y, node.x, node.y, node.dx, node.dy)
}

/// The body that `R_PointOnSide` and `R_PointOnSegSide` share.
fn point_on_line_side(x: Fixed, y: Fixed, lx: Fixed, ly: Fixed, ldx: Fixed, ldy: Fixed) -> usize {
    if ldx.0 == 0 {
        if x <= lx {
            return (ldy.0 > 0) as usize;
        }
        return (ldy.0 < 0) as usize;
    }
    if ldy.0 == 0 {
        if y <= ly {
            return (ldx.0 < 0) as usize;
        }
        return (ldx.0 > 0) as usize;
    }

    let dx = x - lx;
    let dy = y - ly;

    // Try to quickly decide by looking at sign bits.
    if (ldy.0 ^ ldx.0 ^ dx.0 ^ dy.0) < 0 {
        if (ldy.0 ^ dx.0) < 0 {
            // (left is negative)
            return 1;
        }
        return 0;
    }

    let left = (ldy >> FRACBITS).mul(dx);
    let right = dy.mul(ldx >> FRACBITS);

    if right < left {
        // front side
        return 0;
    }
    // back side
    1
}

/// `R_PointInSubsector`: the subsector a point of the map is in.
pub fn point_in_subsector(level: &Level, x: Fixed, y: Fixed) -> usize {
    // single subsector is a special case
    if level.nodes.is_empty() {
        return 0;
    }

    let mut nodenum = (level.nodes.len() - 1) as u16;
    while nodenum & NF_SUBSECTOR == 0 {
        let node = &level.nodes[nodenum as usize];
        nodenum = node.children[point_on_side(x, y, node)];
    }
    (nodenum & !NF_SUBSECTOR) as usize
}

/// `R_PointToAngle` with the view point given: the angle from one point
/// to another. `R_PointToAngle2` in the original.
pub fn point_to_angle2(x1: Fixed, y1: Fixed, x2: Fixed, y2: Fixed) -> Angle {
    let mut x = (x2 - x1).0;
    let mut y = (y2 - y1).0;

    if x == 0 && y == 0 {
        return Angle(0);
    }

    let tan = |num: i32, den: i32| tan_to_angle(slope_div(num as u32, den as u32));

    if x >= 0 {
        if y >= 0 {
            if x > y {
                // octant 0
                tan(y, x)
            } else {
                // octant 1
                ANG90 - Angle(1) - tan(x, y)
            }
        } else {
            y = y.wrapping_neg();
            if x > y {
                // octant 8
                -tan(y, x)
            } else {
                // octant 7
                ANG270 + tan(x, y)
            }
        }
    } else {
        x = x.wrapping_neg();
        if y >= 0 {
            if x > y {
                // octant 3
                ANG180 - Angle(1) - tan(y, x)
            } else {
                // octant 2
                ANG90 + tan(x, y)
            }
        } else {
            y = y.wrapping_neg();
            if x > y {
                // octant 4
                ANG180 + tan(y, x)
            } else {
                // octant 5
                ANG270 - Angle(1) - tan(x, y)
            }
        }
    }
}

// The corners of a bounding box to look at, for each of the nine places
// the view point can be in around it.
const CHECKCOORD: [[usize; 4]; 12] = [
    [3, 0, 2, 1],
    [3, 0, 2, 0],
    [3, 1, 2, 0],
    [0, 0, 0, 0],
    [2, 0, 2, 1],
    [0, 0, 0, 0],
    [3, 1, 3, 0],
    [0, 0, 0, 0],
    [2, 0, 3, 1],
    [2, 1, 3, 1],
    [2, 1, 3, 0],
    [0, 0, 0, 0],
];

/// What the renderer reads of a sector.
#[derive(Copy, Clone)]
struct SectorView {
    floorheight: Fixed,
    ceilingheight: Fixed,
    floorpic: i32,
    ceilingpic: i32,
    lightlevel: i32,
}

fn sector_view(level: &Level, sector: usize) -> SectorView {
    let s = &level.sectors[sector];
    SectorView {
        floorheight: s.floorheight,
        ceilingheight: s.ceilingheight,
        floorpic: s.floorpic as i32,
        ceilingpic: s.ceilingpic as i32,
        lightlevel: s.lightlevel as i32,
    }
}

impl Renderer {
    /// `R_Init`, less the loading of the data: sets up a full size view
    /// with the sky of the first episode.
    pub fn new(wad: &Wad, data: &RenderData) -> Result<Renderer, WadError> {
        let pictures = Pictures { wad, data };
        let skyflatnum = pictures.flat_num_for_name(&lump_name("F_SKY1"))?;
        let skytexture = pictures.texture_num_for_name(&lump_name("SKY1"))?;

        let empty_seg = ClipRange::default();
        let mut renderer = Renderer {
            scaledviewwidth: 0,
            viewwidth: 0,
            viewheight: 0,
            viewwindowx: 0,
            viewwindowy: 0,
            centerx: 0,
            centery: 0,
            centerxfrac: Fixed::ZERO,
            centeryfrac: Fixed::ZERO,
            projection: Fixed::ZERO,
            detailshift: 0,
            viewangletox: vec![0; FINEANGLES / 2],
            xtoviewangle: [Angle(0); SCREENWIDTH + 1],
            clipangle: Angle(0),
            yslope: [Fixed::ZERO; SCREENHEIGHT],
            distscale: [Fixed::ZERO; SCREENWIDTH],
            scalelight: [[0; MAXLIGHTSCALE]; LIGHTLEVELS],
            zlight: [[0; MAXLIGHTZ]; LIGHTLEVELS],
            pspritescale: Fixed::ZERO,
            pspriteiscale: Fixed::ZERO,
            colormaps: data.colormaps.clone(),
            skyflatnum,
            skytexture,
            // R_InitSkyMap
            skytexturemid: Fixed::from_int(100),
            viewx: Fixed::ZERO,
            viewy: Fixed::ZERO,
            viewz: Fixed::ZERO,
            viewangle: Angle(0),
            viewcos: Fixed::ZERO,
            viewsin: Fixed::ZERO,
            extralight: 0,
            fixedcolormap: None,
            framecount: 0,
            sscount: 0,
            solidsegs: [empty_seg; MAXSEGS + 2],
            newend: 0,
            drawsegs: Vec::with_capacity(MAXDRAWSEGS),
            curline: 0,
            frontsector: 0,
            backsector: None,
            floorplane: None,
            ceilingplane: None,
            visplanes: Vec::with_capacity(MAXVISPLANES),
            openings: vec![0; MAXOPENINGS],
            lastopening: 0,
            floorclip: [0; SCREENWIDTH],
            ceilingclip: [0; SCREENWIDTH],
            spanstart: [0; SCREENHEIGHT],
            planezlight: 0,
            planeheight: Fixed::ZERO,
            basexscale: Fixed::ZERO,
            baseyscale: Fixed::ZERO,
            cachedheight: [Fixed::ZERO; SCREENHEIGHT],
            cacheddistance: [Fixed::ZERO; SCREENHEIGHT],
            cachedxstep: [Fixed::ZERO; SCREENHEIGHT],
            cachedystep: [Fixed::ZERO; SCREENHEIGHT],
            segtextured: false,
            markfloor: false,
            markceiling: false,
            maskedtexture: false,
            toptexture: 0,
            bottomtexture: 0,
            midtexture: 0,
            rw_normalangle: Angle(0),
            rw_angle1: Angle(0),
            rw_x: 0,
            rw_stopx: 0,
            rw_centerangle: Angle(0),
            rw_offset: Fixed::ZERO,
            rw_distance: Fixed::ZERO,
            rw_scale: Fixed::ZERO,
            rw_scalestep: Fixed::ZERO,
            rw_midtexturemid: Fixed::ZERO,
            rw_toptexturemid: Fixed::ZERO,
            rw_bottomtexturemid: Fixed::ZERO,
            worldtop: 0,
            worldbottom: 0,
            worldhigh: 0,
            worldlow: 0,
            pixhigh: Fixed::ZERO,
            pixlow: Fixed::ZERO,
            pixhighstep: Fixed::ZERO,
            pixlowstep: Fixed::ZERO,
            topfrac: Fixed::ZERO,
            topstep: Fixed::ZERO,
            bottomfrac: Fixed::ZERO,
            bottomstep: Fixed::ZERO,
            walllights: 0,
            maskedtexturecol: 0,
            dc_colormap: 0,
            dc_x: 0,
            dc_yl: 0,
            dc_yh: 0,
            dc_iscale: Fixed::ZERO,
            dc_texturemid: Fixed::ZERO,
            ds_y: 0,
            ds_x1: 0,
            ds_x2: 0,
            ds_colormap: 0,
            ds_xfrac: Fixed::ZERO,
            ds_yfrac: Fixed::ZERO,
            ds_xstep: Fixed::ZERO,
            ds_ystep: Fixed::ZERO,
            mfloorclip: ClipRef::None,
            mceilingclip: ClipRef::None,
            spryscale: Fixed::ZERO,
            sprtopscreen: Fixed::ZERO,
            sprites: things::init_sprite_defs(wad, data, &crate::info::SPRNAMES)?,
            vissprites: Vec::new(),
            spritesectors: Vec::new(),
            sprclipbot: [0; SCREENWIDTH],
            sprcliptop: [0; SCREENWIDTH],
            colfunc: ColFunc::Base,
            fuzzpos: 0,
            translationtables: things::init_translation_tables(),
        };

        renderer.set_view_size(10, 0);
        renderer.init_light_tables();
        Ok(renderer)
    }

    /// The part of the screen the view is drawn in: left, top, width
    /// and height.
    pub fn view_window(&self) -> (usize, usize, usize, usize) {
        (
            self.viewwindowx as usize,
            self.viewwindowy as usize,
            self.scaledviewwidth as usize,
            self.viewheight as usize,
        )
    }

    /// `R_ExecuteSetViewSize`: sets the size of the view, from 3
    /// (smallest) to 10 (as wide as the screen, above the status bar)
    /// and 11 (the whole screen), and its detail, 0 for high and 1 for
    /// low.
    pub fn set_view_size(&mut self, blocks: i32, detail: u32) {
        if blocks == 11 {
            self.scaledviewwidth = SCREENWIDTH as i32;
            self.viewheight = SCREENHEIGHT as i32;
        } else {
            self.scaledviewwidth = blocks * 32;
            self.viewheight = (blocks * 168 / 10) & !7;
        }

        self.detailshift = detail;
        self.viewwidth = self.scaledviewwidth >> self.detailshift;

        self.centery = self.viewheight / 2;
        self.centerx = self.viewwidth / 2;
        self.centerxfrac = Fixed::from_int(self.centerx);
        self.centeryfrac = Fixed::from_int(self.centery);
        self.projection = self.centerxfrac;

        // R_InitBuffer
        self.viewwindowx = (SCREENWIDTH as i32 - self.scaledviewwidth) >> 1;
        self.viewwindowy = if self.scaledviewwidth == SCREENWIDTH as i32 {
            0
        } else {
            (SCREENHEIGHT as i32 - SBARHEIGHT - self.viewheight) >> 1
        };

        self.init_texture_mapping();

        // psprite scales
        self.pspritescale = Fixed(FRACUNIT.0 * self.viewwidth / SCREENWIDTH as i32);
        self.pspriteiscale = Fixed(FRACUNIT.0 * SCREENWIDTH as i32 / self.viewwidth);

        // planes
        for i in 0..self.viewheight {
            let dy = Fixed(((i - self.viewheight / 2) << FRACBITS) + FRACUNIT.0 / 2).abs();
            let num = Fixed((self.viewwidth << self.detailshift) / 2 * FRACUNIT.0);
            self.yslope[i as usize] = num.div(dy);
        }

        for i in 0..self.viewwidth as usize {
            let cosadj = fine_cosine(self.xtoviewangle[i].fine()).abs();
            self.distscale[i] = FRACUNIT.div(cosadj);
        }

        // Calculate the light levels to use
        //  for each level / scale combination.
        for i in 0..LIGHTLEVELS {
            let startmap = ((LIGHTLEVELS - 1 - i) * 2) as i32 * NUMCOLORMAPS / LIGHTLEVELS as i32;
            for j in 0..MAXLIGHTSCALE {
                let level = startmap
                    - j as i32 * SCREENWIDTH as i32
                        / (self.viewwidth << self.detailshift)
                        / DISTMAP;
                self.scalelight[i][j] = level.clamp(0, NUMCOLORMAPS - 1) as usize * 256;
            }
        }
    }

    /// `R_InitTextureMapping`
    fn init_texture_mapping(&mut self) {
        // Use tangent table to generate viewangletox:
        //  viewangletox will give the next greatest x
        //  after the view angle.
        //
        // Calc focallength
        //  so FIELDOFVIEW angles covers SCREENWIDTH.
        let focallength = self
            .centerxfrac
            .div(fine_tangent(FINEANGLES / 4 + FIELDOFVIEW / 2));

        for i in 0..FINEANGLES / 2 {
            let tangent = fine_tangent(i);
            let t = if tangent > Fixed(FRACUNIT.0 * 2) {
                -1
            } else if tangent < Fixed(-FRACUNIT.0 * 2) {
                self.viewwidth + 1
            } else {
                let t = tangent.mul(focallength);
                let t = (self.centerxfrac - t + FRACUNIT - Fixed(1)).0 >> FRACBITS;
                t.clamp(-1, self.viewwidth + 1)
            };
            self.viewangletox[i] = t;
        }

        // Scan viewangletox[] to generate xtoviewangle[]:
        //  xtoviewangle will give the smallest view angle
        //  that maps to x.
        for x in 0..=self.viewwidth {
            let mut i = 0;
            while self.viewangletox[i] > x {
                i += 1;
            }
            self.xtoviewangle[x as usize] = Angle((i as u32) << ANGLETOFINESHIFT) - ANG90;
        }

        // Take out the fencepost cases from viewangletox.
        for t in self.viewangletox.iter_mut() {
            if *t == -1 {
                *t = 0;
            } else if *t == self.viewwidth + 1 {
                *t = self.viewwidth;
            }
        }

        self.clipangle = self.xtoviewangle[0];
    }

    /// `R_InitLightTables`: the light table to use for each light level
    /// and distance. Only inits the zlight table, because the
    /// scalelight table changes with view size.
    fn init_light_tables(&mut self) {
        for i in 0..LIGHTLEVELS {
            let startmap = ((LIGHTLEVELS - 1 - i) * 2) as i32 * NUMCOLORMAPS / LIGHTLEVELS as i32;
            for j in 0..MAXLIGHTZ {
                let scale = Fixed::from_int(SCREENWIDTH as i32 / 2)
                    .div(Fixed(((j + 1) as i32) << LIGHTZSHIFT));
                let scale = scale.0 >> LIGHTSCALESHIFT;
                let level = startmap - scale / DISTMAP;
                self.zlight[i][j] = level.clamp(0, NUMCOLORMAPS - 1) as usize * 256;
            }
        }
    }

    /// `R_PointToAngle`: the angle from the view point to a point.
    fn point_to_angle(&self, x: Fixed, y: Fixed) -> Angle {
        point_to_angle2(self.viewx, self.viewy, x, y)
    }

    /// `R_PointToDist`: the distance from the view point to a point.
    fn point_to_dist(&self, x: Fixed, y: Fixed) -> Fixed {
        let mut dx = (x - self.viewx).abs();
        let mut dy = (y - self.viewy).abs();

        if dy > dx {
            std::mem::swap(&mut dx, &mut dy);
        }

        // At most one, but for two cases in which the original reads far
        // outside the table: the point is the view point itself, or it
        // is 32768 units away, which is no positive number. Use the
        // table's end.
        let slope = ((dy.div(dx).0 >> DBITS) as u32).min(SLOPERANGE);
        let angle = (tan_to_angle(slope) + ANG90).fine();

        // use as cosine
        dx.div(fine_sine(angle))
    }

    /// `R_ScaleFromGlobalAngle`: the texture mapping scale for the
    /// current line (horizontal span) at the given angle. `rw_distance`
    /// must be calculated first.
    fn scale_from_global_angle(&self, visangle: Angle) -> Fixed {
        let anglea = (ANG90 + (visangle - self.viewangle)).0 as i32;
        let angleb = (ANG90 + (visangle - self.rw_normalangle)).0 as i32;

        // both sines are allways positive
        let sinea = fine_sine_signed(anglea >> ANGLETOFINESHIFT);
        let sineb = fine_sine_signed(angleb >> ANGLETOFINESHIFT);
        let num = self.projection.mul(sineb) << self.detailshift;
        let den = self.rw_distance.mul(sinea);

        if den.0 > num.0 >> 16 {
            let scale = num.div(den);
            if scale > Fixed::from_int(64) {
                Fixed::from_int(64)
            } else if scale.0 < 256 {
                Fixed(256)
            } else {
                scale
            }
        } else {
            Fixed::from_int(64)
        }
    }

    /// `R_SetupFrame`
    fn setup_frame(&mut self, view: &View) {
        self.viewx = view.x;
        self.viewy = view.y;
        self.viewangle = view.angle;
        self.extralight = view.extralight;
        self.viewz = view.z;

        self.viewsin = fine_sine(self.viewangle.fine());
        self.viewcos = fine_cosine(self.viewangle.fine());

        self.sscount = 0;

        self.fixedcolormap = if view.fixedcolormap != 0 {
            Some(view.fixedcolormap as usize * 256)
        } else {
            None
        };

        self.framecount += 1;
    }

    /// `R_RenderPlayerView`: draws the view into `screen`, which holds
    /// 320 by 200 pixels in rows. Only the view window is written.
    ///
    /// Lines that are drawn get flagged as seen, for the map.
    pub fn render_player_view(
        &mut self,
        level: &mut Level,
        wad: &Wad,
        data: &mut RenderData,
        view: &View,
        scene: &Scene,
        screen: &mut [u8],
    ) {
        assert_eq!(screen.len(), SCREENWIDTH * SCREENHEIGHT);
        let mut cx = Cx {
            level,
            wad,
            data,
            scene,
            screen,
        };

        self.setup_frame(view);

        // Clear buffers.
        self.clear_clip_segs();
        self.drawsegs.clear();
        self.clear_planes();
        self.vissprites.clear();

        // The head node is the last node output.
        let root = cx.level.nodes.len() as i32 - 1;
        self.render_bsp_node(&mut cx, root);

        self.draw_planes(&mut cx);

        self.draw_masked(&mut cx);
    }

    //
    // r_bsp
    //

    /// `R_ClearClipSegs`
    fn clear_clip_segs(&mut self) {
        self.solidsegs[0] = ClipRange {
            first: -0x7fffffff,
            last: -1,
        };
        self.solidsegs[1] = ClipRange {
            first: self.viewwidth,
            last: 0x7fffffff,
        };
        self.newend = 2;
    }

    /// `R_ClipSolidWallSegment`: does handle solid walls, single sided
    /// LineDefs (middle texture) that entirely block the view.
    fn clip_solid_wall_segment(&mut self, cx: &mut Cx, first: i32, last: i32) {
        // Find the first range that touches the range
        //  (adjacent pixels are touching).
        let mut start = 0;
        while self.solidsegs[start].last < first - 1 {
            start += 1;
        }

        if first < self.solidsegs[start].first {
            if last < self.solidsegs[start].first - 1 {
                // Post is entirely visible (above start),
                //  so insert a new clippost.
                self.store_wall_range(cx, first, last);
                let mut next = self.newend;
                self.newend += 1;

                while next != start {
                    self.solidsegs[next] = self.solidsegs[next - 1];
                    next -= 1;
                }
                self.solidsegs[next] = ClipRange { first, last };
                return;
            }

            // There is a fragment above *start.
            let end = self.solidsegs[start].first - 1;
            self.store_wall_range(cx, first, end);
            // Now adjust the clip size.
            self.solidsegs[start].first = first;
        }

        // Bottom contained in start?
        if last <= self.solidsegs[start].last {
            return;
        }

        let mut next = start;
        let mut crunch = false;
        while last >= self.solidsegs[next + 1].first - 1 {
            // There is a fragment between two posts.
            let (from, to) = (
                self.solidsegs[next].last + 1,
                self.solidsegs[next + 1].first - 1,
            );
            self.store_wall_range(cx, from, to);
            next += 1;

            if last <= self.solidsegs[next].last {
                // Bottom is contained in next.
                // Adjust the clip size.
                self.solidsegs[start].last = self.solidsegs[next].last;
                crunch = true;
                break;
            }
        }

        if !crunch {
            // There is a fragment after *next.
            let from = self.solidsegs[next].last + 1;
            self.store_wall_range(cx, from, last);
            // Adjust the clip size.
            self.solidsegs[start].last = last;
        }

        // Remove start+1 to next from the clip list,
        // because start now covers their area.
        if next == start {
            // Post just extended past the bottom of one post.
            return;
        }

        // As the original, this also copies the entry after the last
        // one. Nothing reads it: the list ends at the entry before.
        loop {
            let done = next == self.newend;
            next += 1;
            if done {
                break;
            }
            // Remove a post.
            start += 1;
            self.solidsegs[start] = self.solidsegs[next];
        }

        self.newend = start + 1;
    }

    /// `R_ClipPassWallSegment`: clips the given range of columns, but
    /// does not include it in the clip list. Does handle windows, e.g.
    /// LineDefs with upper and lower texture.
    fn clip_pass_wall_segment(&mut self, cx: &mut Cx, first: i32, last: i32) {
        // Find the first range that touches the range
        //  (adjacent pixels are touching).
        let mut start = 0;
        while self.solidsegs[start].last < first - 1 {
            start += 1;
        }

        if first < self.solidsegs[start].first {
            if last < self.solidsegs[start].first - 1 {
                // Post is entirely visible (above start).
                self.store_wall_range(cx, first, last);
                return;
            }

            // There is a fragment above *start.
            let end = self.solidsegs[start].first - 1;
            self.store_wall_range(cx, first, end);
        }

        // Bottom contained in start?
        if last <= self.solidsegs[start].last {
            return;
        }

        while last >= self.solidsegs[start + 1].first - 1 {
            // There is a fragment between two posts.
            let (from, to) = (
                self.solidsegs[start].last + 1,
                self.solidsegs[start + 1].first - 1,
            );
            self.store_wall_range(cx, from, to);
            start += 1;

            if last <= self.solidsegs[start].last {
                return;
            }
        }

        // There is a fragment after *next.
        let from = self.solidsegs[start].last + 1;
        self.store_wall_range(cx, from, last);
    }

    /// Clips a pair of view angles to the edges of the view and turns
    /// them into screen columns. `None` when nothing is left. The body
    /// that `R_AddLine` and `R_CheckBBox` share.
    fn angles_to_columns(
        &self,
        mut angle1: Angle,
        mut angle2: Angle,
        span: Angle,
    ) -> Option<(i32, i32)> {
        let clip2 = Angle(self.clipangle.0.wrapping_mul(2));

        let mut tspan = angle1 + self.clipangle;
        if tspan.0 > clip2.0 {
            tspan -= clip2;

            // Totally off the left edge?
            if tspan.0 >= span.0 {
                return None;
            }
            angle1 = self.clipangle;
        }

        tspan = self.clipangle - angle2;
        if tspan.0 > clip2.0 {
            tspan -= clip2;

            // Totally off the left edge?
            if tspan.0 >= span.0 {
                return None;
            }
            angle2 = -self.clipangle;
        }

        // The seg is in the view range,
        // but not necessarily visible.
        let x1 = self.viewangletox[(angle1 + ANG90).fine()];
        let x2 = self.viewangletox[(angle2 + ANG90).fine()];
        Some((x1, x2))
    }

    /// `R_AddLine`: clips the given segment and adds any visible pieces
    /// to the line list.
    fn add_line(&mut self, cx: &mut Cx, line: usize) {
        self.curline = line;

        let seg = &cx.level.segs[line];
        let v1 = cx.level.vertexes[seg.v1];
        let v2 = cx.level.vertexes[seg.v2];
        let seg_backsector = seg.backsector;
        let midtexture = cx.level.sides[seg.sidedef].midtexture;

        // OPTIMIZE: quickly reject orthogonal back sides.
        let mut angle1 = self.point_to_angle(v1.x, v1.y);
        let mut angle2 = self.point_to_angle(v2.x, v2.y);

        // Clip to view edges.
        // OPTIMIZE: make constant out of 2*clipangle (FIELDOFVIEW).
        let span = angle1 - angle2;

        // Back side? I.e. backface culling?
        if span.0 >= ANG180.0 {
            return;
        }

        // Global angle needed by segcalc.
        self.rw_angle1 = angle1;
        angle1 -= self.viewangle;
        angle2 -= self.viewangle;

        let Some((x1, x2)) = self.angles_to_columns(angle1, angle2, span) else {
            return;
        };

        // Does not cross a pixel?
        if x1 == x2 {
            return;
        }

        self.backsector = seg_backsector;

        let solid = match self.backsector {
            // Single sided line?
            None => true,
            Some(backsector) => {
                let back = sector_view(cx.level, backsector);
                let front = sector_view(cx.level, self.frontsector);

                if back.ceilingheight <= front.floorheight
                    || back.floorheight >= front.ceilingheight
                {
                    // Closed door.
                    true
                } else if back.ceilingheight != front.ceilingheight
                    || back.floorheight != front.floorheight
                {
                    // Window.
                    false
                } else if back.ceilingpic == front.ceilingpic
                    && back.floorpic == front.floorpic
                    && back.lightlevel == front.lightlevel
                    && midtexture == 0
                {
                    // Reject empty lines used for triggers
                    //  and special events.
                    // Identical floor and ceiling on both sides,
                    // identical light levels on both sides,
                    // and no middle texture.
                    return;
                } else {
                    false
                }
            }
        };

        if solid {
            self.clip_solid_wall_segment(cx, x1, x2 - 1);
        } else {
            self.clip_pass_wall_segment(cx, x1, x2 - 1);
        }
    }

    /// `R_CheckBBox`: checks BSP node/subtree bounding box. Returns
    /// true if some part of the bbox might be visible.
    fn check_bbox(&self, bspcoord: &BBox) -> bool {
        // Find the corners of the box
        // that define the edges from current viewpoint.
        let boxx = if self.viewx <= bspcoord[BOXLEFT] {
            0
        } else if self.viewx < bspcoord[BOXRIGHT] {
            1
        } else {
            2
        };

        let boxy = if self.viewy >= bspcoord[BOXTOP] {
            0
        } else if self.viewy > bspcoord[BOXBOTTOM] {
            1
        } else {
            2
        };

        let boxpos = (boxy << 2) + boxx;
        if boxpos == 5 {
            return true;
        }

        let x1 = bspcoord[CHECKCOORD[boxpos][0]];
        let y1 = bspcoord[CHECKCOORD[boxpos][1]];
        let x2 = bspcoord[CHECKCOORD[boxpos][2]];
        let y2 = bspcoord[CHECKCOORD[boxpos][3]];

        // check clip list for an open space
        let angle1 = self.point_to_angle(x1, y1) - self.viewangle;
        let angle2 = self.point_to_angle(x2, y2) - self.viewangle;

        let span = angle1 - angle2;

        // Sitting on a line?
        if span.0 >= ANG180.0 {
            return true;
        }

        let Some((sx1, mut sx2)) = self.angles_to_columns(angle1, angle2, span) else {
            return false;
        };

        // Does not cross a pixel.
        if sx1 == sx2 {
            return false;
        }
        sx2 -= 1;

        let mut start = 0;
        while self.solidsegs[start].last < sx2 {
            start += 1;
        }

        // The clippost contains the new span?
        !(sx1 >= self.solidsegs[start].first && sx2 <= self.solidsegs[start].last)
    }

    /// `R_Subsector`: determines floor/ceiling planes, and draws the
    /// lines of the subsector.
    fn subsector(&mut self, cx: &mut Cx, num: usize) {
        self.sscount += 1;
        let sub = &cx.level.subsectors[num];
        self.frontsector = sub.sector;
        let count = sub.numlines as i32;
        let firstline = sub.firstline as i32;
        let front = sector_view(cx.level, self.frontsector);

        self.floorplane = if front.floorheight < self.viewz {
            Some(self.find_plane(front.floorheight, front.floorpic, front.lightlevel))
        } else {
            None
        };

        self.ceilingplane =
            if front.ceilingheight > self.viewz || front.ceilingpic == self.skyflatnum {
                Some(self.find_plane(front.ceilingheight, front.ceilingpic, front.lightlevel))
            } else {
                None
            };

        self.add_sprites(cx, self.frontsector);

        for line in firstline..firstline + count {
            self.add_line(cx, line as usize);
        }
    }

    /// `R_RenderBSPNode`: renders all subsectors below a given node,
    /// traversing subtree recursively. Just call with BSP root.
    fn render_bsp_node(&mut self, cx: &mut Cx, bspnum: i32) {
        // Found a subsector?
        if bspnum & NF_SUBSECTOR as i32 != 0 {
            if bspnum == -1 {
                self.subsector(cx, 0);
            } else {
                self.subsector(cx, (bspnum & !(NF_SUBSECTOR as i32)) as usize);
            }
            return;
        }

        let bsp = &cx.level.nodes[bspnum as usize];
        let children = bsp.children;
        let bbox = bsp.bbox;

        // Decide which side the view point is on.
        let side = point_on_side(self.viewx, self.viewy, bsp);

        // Recursively divide front space.
        self.render_bsp_node(cx, children[side] as i32);

        // Possibly divide back space.
        if self.check_bbox(&bbox[side ^ 1]) {
            self.render_bsp_node(cx, children[side ^ 1] as i32);
        }
    }

    //
    // r_segs
    //

    /// The light table for a wall at this scale.
    fn wall_light(&self, scale: Fixed) -> usize {
        if let Some(fixed) = self.fixedcolormap {
            return fixed;
        }
        let index = ((scale.0 >> LIGHTSCALESHIFT) as u32).min(MAXLIGHTSCALE as u32 - 1);
        self.scalelight[self.walllights][index as usize]
    }

    /// Picks the row of light tables for the walls of the front sector.
    /// Walls that run east-west are drawn darker and walls that run
    /// north-south brighter.
    fn set_wall_lights(&mut self, cx: &Cx) {
        let seg = &cx.level.segs[self.curline];
        let v1 = cx.level.vertexes[seg.v1];
        let v2 = cx.level.vertexes[seg.v2];
        let lightlevel = cx.level.sectors[self.frontsector].lightlevel as i32;

        let mut lightnum = (lightlevel >> LIGHTSEGSHIFT) + self.extralight;
        if v1.y == v2.y {
            lightnum -= 1;
        } else if v1.x == v2.x {
            lightnum += 1;
        }

        self.walllights = lightnum.clamp(0, LIGHTLEVELS as i32 - 1) as usize;
    }

    /// The number a clip list holds for a column.
    fn clip_at(&self, clip: ClipRef, x: i32) -> i32 {
        match clip {
            ClipRef::ScreenHeight => self.viewheight,
            ClipRef::NegOne => -1,
            ClipRef::Openings(base) => self.openings[(base + x as isize) as usize] as i32,
            ClipRef::SpriteBottom => self.sprclipbot[x as usize] as i32,
            ClipRef::SpriteTop => self.sprcliptop[x as usize] as i32,
            ClipRef::None => panic!("a wall is drawn without its clip list"),
        }
    }

    /// `R_StoreWallRange`: a wall segment will be drawn between start
    /// and stop pixels (inclusive).
    fn store_wall_range(&mut self, cx: &mut Cx, start: i32, stop: i32) {
        // don't overflow and crash
        if self.drawsegs.len() == MAXDRAWSEGS {
            return;
        }

        let seg = cx.level.segs[self.curline].clone();
        let side = cx.level.sides[seg.sidedef].clone();
        let v1 = cx.level.vertexes[seg.v1];
        let front = sector_view(cx.level, self.frontsector);
        let back = self.backsector.map(|sector| sector_view(cx.level, sector));

        // mark the segment as visible for auto map
        cx.level.lines[seg.linedef].flags |= ML_MAPPED;
        let flags = cx.level.lines[seg.linedef].flags;

        let textureheight = |cx: &Cx, texture: i16| cx.data.textures[texture as usize].heightfixed;
        let translation = |cx: &Cx, texture: i16| cx.data.texturetranslation[texture as usize];

        // calculate rw_distance for scale calculation
        self.rw_normalangle = seg.angle + ANG90;
        let mut offsetangle =
            Angle(((self.rw_normalangle - self.rw_angle1).0 as i32).wrapping_abs() as u32);

        if offsetangle.0 > ANG90.0 {
            offsetangle = ANG90;
        }

        let distangle = ANG90 - offsetangle;
        let hyp = self.point_to_dist(v1.x, v1.y);
        let sineval = fine_sine(distangle.fine());
        self.rw_distance = hyp.mul(sineval);

        self.rw_x = start;
        self.rw_stopx = stop + 1;

        let mut ds = DrawSeg {
            curline: self.curline,
            x1: start,
            x2: stop,
            scale1: Fixed::ZERO,
            scale2: Fixed::ZERO,
            scalestep: Fixed::ZERO,
            silhouette: 0,
            bsilheight: Fixed::ZERO,
            tsilheight: Fixed::ZERO,
            sprtopclip: ClipRef::None,
            sprbottomclip: ClipRef::None,
            maskedtexturecol: None,
        };

        // calculate scale at both ends and step
        self.rw_scale =
            self.scale_from_global_angle(self.viewangle + self.xtoviewangle[start as usize]);
        ds.scale1 = self.rw_scale;

        if stop > start {
            ds.scale2 =
                self.scale_from_global_angle(self.viewangle + self.xtoviewangle[stop as usize]);
            self.rw_scalestep = Fixed((ds.scale2 - self.rw_scale).0 / (stop - start));
            ds.scalestep = self.rw_scalestep;
        } else {
            ds.scale2 = ds.scale1;
        }

        // calculate texture boundaries
        //  and decide if floor / ceiling marks are needed
        self.worldtop = (front.ceilingheight - self.viewz).0;
        self.worldbottom = (front.floorheight - self.viewz).0;

        self.midtexture = 0;
        self.toptexture = 0;
        self.bottomtexture = 0;
        self.maskedtexture = false;

        match back {
            None => {
                // single sided line
                self.midtexture = translation(cx, side.midtexture);
                // a single sided line is terminal, so it must mark ends
                self.markfloor = true;
                self.markceiling = true;
                if flags & ML_DONTPEGBOTTOM != 0 {
                    let vtop = front.floorheight + textureheight(cx, side.midtexture);
                    // bottom of texture at bottom
                    self.rw_midtexturemid = vtop - self.viewz;
                } else {
                    // top of texture at top
                    self.rw_midtexturemid = Fixed(self.worldtop);
                }
                self.rw_midtexturemid += side.rowoffset;

                ds.silhouette = SIL_BOTH;
                ds.sprtopclip = ClipRef::ScreenHeight;
                ds.sprbottomclip = ClipRef::NegOne;
                ds.bsilheight = Fixed::MAX;
                ds.tsilheight = Fixed::MIN;
            }
            Some(back) => {
                // two sided line
                if front.floorheight > back.floorheight {
                    ds.silhouette = SIL_BOTTOM;
                    ds.bsilheight = front.floorheight;
                } else if back.floorheight > self.viewz {
                    ds.silhouette = SIL_BOTTOM;
                    ds.bsilheight = Fixed::MAX;
                }

                if front.ceilingheight < back.ceilingheight {
                    ds.silhouette |= SIL_TOP;
                    ds.tsilheight = front.ceilingheight;
                } else if back.ceilingheight < self.viewz {
                    ds.silhouette |= SIL_TOP;
                    ds.tsilheight = Fixed::MIN;
                }

                if back.ceilingheight <= front.floorheight {
                    ds.sprbottomclip = ClipRef::NegOne;
                    ds.bsilheight = Fixed::MAX;
                    ds.silhouette |= SIL_BOTTOM;
                }

                if back.floorheight >= front.ceilingheight {
                    ds.sprtopclip = ClipRef::ScreenHeight;
                    ds.tsilheight = Fixed::MIN;
                    ds.silhouette |= SIL_TOP;
                }

                self.worldhigh = (back.ceilingheight - self.viewz).0;
                self.worldlow = (back.floorheight - self.viewz).0;

                // hack to allow height changes in outdoor areas
                if front.ceilingpic == self.skyflatnum && back.ceilingpic == self.skyflatnum {
                    self.worldtop = self.worldhigh;
                }

                self.markfloor = self.worldlow != self.worldbottom
                    || back.floorpic != front.floorpic
                    || back.lightlevel != front.lightlevel;

                self.markceiling = self.worldhigh != self.worldtop
                    || back.ceilingpic != front.ceilingpic
                    || back.lightlevel != front.lightlevel;

                if back.ceilingheight <= front.floorheight
                    || back.floorheight >= front.ceilingheight
                {
                    // closed door
                    self.markceiling = true;
                    self.markfloor = true;
                }

                if self.worldhigh < self.worldtop {
                    // top texture
                    self.toptexture = translation(cx, side.toptexture);
                    if flags & ML_DONTPEGTOP != 0 {
                        // top of texture at top
                        self.rw_toptexturemid = Fixed(self.worldtop);
                    } else {
                        let vtop = back.ceilingheight + textureheight(cx, side.toptexture);
                        // bottom of texture
                        self.rw_toptexturemid = vtop - self.viewz;
                    }
                }
                if self.worldlow > self.worldbottom {
                    // bottom texture
                    self.bottomtexture = translation(cx, side.bottomtexture);

                    if flags & ML_DONTPEGBOTTOM != 0 {
                        // bottom of texture at bottom
                        // top of texture at top
                        self.rw_bottomtexturemid = Fixed(self.worldtop);
                    } else {
                        // top of texture at top
                        self.rw_bottomtexturemid = Fixed(self.worldlow);
                    }
                }
                self.rw_toptexturemid += side.rowoffset;
                self.rw_bottomtexturemid += side.rowoffset;

                // allocate space for masked texture tables
                if side.midtexture != 0 {
                    // masked midtexture
                    self.maskedtexture = true;
                    self.maskedtexturecol = self.lastopening as isize - self.rw_x as isize;
                    ds.maskedtexturecol = Some(self.maskedtexturecol);
                    self.lastopening += (self.rw_stopx - self.rw_x) as usize;
                }
            }
        }

        // calculate rw_offset (only needed for textured lines)
        self.segtextured = self.midtexture != 0
            || self.toptexture != 0
            || self.bottomtexture != 0
            || self.maskedtexture;

        if self.segtextured {
            let between = self.rw_normalangle - self.rw_angle1;
            let mut offsetangle = between;

            if offsetangle.0 > ANG180.0 {
                offsetangle = -offsetangle;
            }

            if offsetangle.0 > ANG90.0 {
                offsetangle = ANG90;
            }

            let sineval = fine_sine(offsetangle.fine());
            self.rw_offset = hyp.mul(sineval);

            if between.0 < ANG180.0 {
                self.rw_offset = -self.rw_offset;
            }

            self.rw_offset += side.textureoffset + seg.offset;
            self.rw_centerangle = ANG90 + self.viewangle - self.rw_normalangle;

            // calculate light table
            //  use different light tables
            //  for horizontal / vertical / diagonal
            // OPTIMIZE: get rid of LIGHTSEGSHIFT globally
            if self.fixedcolormap.is_none() {
                self.set_wall_lights(cx);
            }
        }

        // if a floor / ceiling plane is on the wrong side
        //  of the view plane, it is definitely invisible
        //  and doesn't need to be marked.
        if front.floorheight >= self.viewz {
            // above view plane
            self.markfloor = false;
        }

        if front.ceilingheight <= self.viewz && front.ceilingpic != self.skyflatnum {
            // below view plane
            self.markceiling = false;
        }

        // calculate incremental stepping values for texture edges
        self.worldtop >>= 4;
        self.worldbottom >>= 4;

        let centery4 = self.centeryfrac >> 4;

        self.topstep = -self.rw_scalestep.mul(Fixed(self.worldtop));
        self.topfrac = centery4 - Fixed(self.worldtop).mul(self.rw_scale);

        self.bottomstep = -self.rw_scalestep.mul(Fixed(self.worldbottom));
        self.bottomfrac = centery4 - Fixed(self.worldbottom).mul(self.rw_scale);

        if back.is_some() {
            self.worldhigh >>= 4;
            self.worldlow >>= 4;

            if self.worldhigh < self.worldtop {
                self.pixhigh = centery4 - Fixed(self.worldhigh).mul(self.rw_scale);
                self.pixhighstep = -self.rw_scalestep.mul(Fixed(self.worldhigh));
            }

            if self.worldlow > self.worldbottom {
                self.pixlow = centery4 - Fixed(self.worldlow).mul(self.rw_scale);
                self.pixlowstep = -self.rw_scalestep.mul(Fixed(self.worldlow));
            }
        }

        // render it
        if self.markceiling {
            let plane = self
                .ceilingplane
                .expect("a ceiling is marked without its plane");
            self.ceilingplane = Some(self.check_plane(plane, self.rw_x, self.rw_stopx - 1));
        }

        if self.markfloor {
            let plane = self
                .floorplane
                .expect("a floor is marked without its plane");
            self.floorplane = Some(self.check_plane(plane, self.rw_x, self.rw_stopx - 1));
        }

        self.render_seg_loop(cx);

        // save sprite clipping info
        let count = (self.rw_stopx - start) as usize;
        let from = start as usize;

        if (ds.silhouette & SIL_TOP != 0 || self.maskedtexture) && ds.sprtopclip == ClipRef::None {
            self.openings[self.lastopening..self.lastopening + count]
                .copy_from_slice(&self.ceilingclip[from..from + count]);
            ds.sprtopclip = ClipRef::Openings(self.lastopening as isize - start as isize);
            self.lastopening += count;
        }

        if (ds.silhouette & SIL_BOTTOM != 0 || self.maskedtexture)
            && ds.sprbottomclip == ClipRef::None
        {
            self.openings[self.lastopening..self.lastopening + count]
                .copy_from_slice(&self.floorclip[from..from + count]);
            ds.sprbottomclip = ClipRef::Openings(self.lastopening as isize - start as isize);
            self.lastopening += count;
        }

        if self.maskedtexture && ds.silhouette & SIL_TOP == 0 {
            ds.silhouette |= SIL_TOP;
            ds.tsilheight = Fixed::MIN;
        }
        if self.maskedtexture && ds.silhouette & SIL_BOTTOM == 0 {
            ds.silhouette |= SIL_BOTTOM;
            ds.bsilheight = Fixed::MAX;
        }

        self.drawsegs.push(ds);
    }

    /// `R_RenderSegLoop`: draws zero, one, or two textures (and
    /// possibly a masked texture) for walls. Can draw or mark the
    /// starting pixel of floor and ceiling textures.
    fn render_seg_loop(&mut self, cx: &mut Cx) {
        let mut texturecolumn = 0;

        while self.rw_x < self.rw_stopx {
            let x = self.rw_x as usize;
            let ceilingclip = self.ceilingclip[x] as i32;
            let floorclip = self.floorclip[x] as i32;

            // mark floor / ceiling areas
            let mut yl = (self.topfrac.0.wrapping_add(HEIGHTUNIT - 1)) >> HEIGHTBITS;

            // no space above wall?
            if yl < ceilingclip + 1 {
                yl = ceilingclip + 1;
            }

            if self.markceiling {
                let top = ceilingclip + 1;
                let mut bottom = yl - 1;

                if bottom >= floorclip {
                    bottom = floorclip - 1;
                }

                if top <= bottom {
                    let plane = &mut self.visplanes[self.ceilingplane.unwrap()];
                    plane.top[x + 1] = top as u8;
                    plane.bottom[x + 1] = bottom as u8;
                }
            }

            let mut yh = self.bottomfrac.0 >> HEIGHTBITS;

            if yh >= floorclip {
                yh = floorclip - 1;
            }

            if self.markfloor {
                let mut top = yh + 1;
                let bottom = floorclip - 1;
                if top <= ceilingclip {
                    top = ceilingclip + 1;
                }
                if top <= bottom {
                    let plane = &mut self.visplanes[self.floorplane.unwrap()];
                    plane.top[x + 1] = top as u8;
                    plane.bottom[x + 1] = bottom as u8;
                }
            }

            // texturecolumn and lighting are independent of wall tiers
            if self.segtextured {
                // calculate texture offset
                let angle = (self.rw_centerangle + self.xtoviewangle[x]).fine();
                texturecolumn = (self.rw_offset
                    - fine_tangent_past_end(angle).mul(self.rw_distance))
                .0 >> FRACBITS;
                // calculate lighting
                self.dc_colormap = self.wall_light(self.rw_scale);
                self.dc_x = self.rw_x;
                self.dc_iscale = Fixed((0xffffffffu32 / self.rw_scale.0 as u32) as i32);
            }

            // draw the wall tiers
            if self.midtexture != 0 {
                // single sided line
                self.dc_yl = yl;
                self.dc_yh = yh;
                self.dc_texturemid = self.rw_midtexturemid;
                let source = cx.data.get_column(cx.wad, self.midtexture, texturecolumn);
                self.draw_column(cx.screen, source);

                // dont draw anything more for this column, since
                // a midtexture blocks the view
                self.ceilingclip[x] = self.viewheight as i16;
                self.floorclip[x] = -1;
            } else {
                // two sided line
                if self.toptexture != 0 {
                    // top wall
                    let mut mid = self.pixhigh.0 >> HEIGHTBITS;
                    self.pixhigh += self.pixhighstep;

                    if mid >= floorclip {
                        mid = floorclip - 1;
                    }

                    if mid >= yl {
                        self.dc_yl = yl;
                        self.dc_yh = mid;
                        self.dc_texturemid = self.rw_toptexturemid;
                        let source = cx.data.get_column(cx.wad, self.toptexture, texturecolumn);
                        self.draw_column(cx.screen, source);
                        self.ceilingclip[x] = mid as i16;
                    } else {
                        self.ceilingclip[x] = (yl - 1) as i16;
                    }
                } else {
                    // no top wall
                    if self.markceiling {
                        self.ceilingclip[x] = (yl - 1) as i16;
                    }
                }

                if self.bottomtexture != 0 {
                    // bottom wall
                    let mut mid = (self.pixlow.0.wrapping_add(HEIGHTUNIT - 1)) >> HEIGHTBITS;
                    self.pixlow += self.pixlowstep;

                    // no space above wall?
                    let ceilingclip = self.ceilingclip[x] as i32;
                    if mid <= ceilingclip {
                        mid = ceilingclip + 1;
                    }

                    if mid <= yh {
                        self.dc_yl = mid;
                        self.dc_yh = yh;
                        self.dc_texturemid = self.rw_bottomtexturemid;
                        let source = cx
                            .data
                            .get_column(cx.wad, self.bottomtexture, texturecolumn);
                        self.draw_column(cx.screen, source);
                        self.floorclip[x] = mid as i16;
                    } else {
                        self.floorclip[x] = (yh + 1) as i16;
                    }
                } else {
                    // no bottom wall
                    if self.markfloor {
                        self.floorclip[x] = (yh + 1) as i16;
                    }
                }

                if self.maskedtexture {
                    // save texturecol
                    //  for backdrawing of masked mid texture
                    let at = (self.maskedtexturecol + self.rw_x as isize) as usize;
                    self.openings[at] = texturecolumn as i16;
                }
            }

            self.rw_scale += self.rw_scalestep;
            self.topfrac += self.topstep;
            self.bottomfrac += self.bottomstep;
            self.rw_x += 1;
        }
    }

    /// `R_RenderMaskedSegRange`: draws the see-through middle texture
    /// of a two sided wall.
    fn render_masked_seg_range(&mut self, cx: &mut Cx, ds: DrawSeg, x1: i32, x2: i32) {
        // Calculate light table.
        // Use different light tables
        //   for horizontal / vertical / diagonal. Diagonal?
        // OPTIMIZE: get rid of LIGHTSEGSHIFT globally
        self.curline = ds.curline;
        let seg = cx.level.segs[self.curline].clone();
        let side = cx.level.sides[seg.sidedef].clone();
        self.frontsector = seg.frontsector;
        self.backsector = seg.backsector;
        let front = sector_view(cx.level, self.frontsector);
        let back = sector_view(
            cx.level,
            seg.backsector.expect("a see-through wall has two sides"),
        );
        let texnum = cx.data.texturetranslation[side.midtexture as usize];
        let flags = cx.level.lines[seg.linedef].flags;

        self.set_wall_lights(cx);

        let maskedtexturecol = ds.maskedtexturecol.expect("not a see-through wall");

        self.rw_scalestep = ds.scalestep;
        self.spryscale = ds.scale1 + Fixed((x1 - ds.x1).wrapping_mul(self.rw_scalestep.0));
        self.mfloorclip = ds.sprbottomclip;
        self.mceilingclip = ds.sprtopclip;

        // find positioning
        if flags & ML_DONTPEGBOTTOM != 0 {
            self.dc_texturemid = front.floorheight.max(back.floorheight);
            self.dc_texturemid =
                self.dc_texturemid + cx.data.textures[texnum as usize].heightfixed - self.viewz;
        } else {
            self.dc_texturemid = front.ceilingheight.min(back.ceilingheight);
            self.dc_texturemid = self.dc_texturemid - self.viewz;
        }
        self.dc_texturemid += side.rowoffset;

        // draw the columns
        for x in x1..=x2 {
            self.dc_x = x;
            let at = (maskedtexturecol + x as isize) as usize;
            let column = self.openings[at];

            // calculate lighting
            if column != MAXSHORT {
                self.dc_colormap = self.wall_light(self.spryscale);

                self.sprtopscreen = self.centeryfrac - self.dc_texturemid.mul(self.spryscale);
                self.dc_iscale = Fixed((0xffffffffu32 / self.spryscale.0 as u32) as i32);

                // draw the texture
                if let Some(posts) = cx.data.get_masked_column(cx.wad, texnum, column as i32) {
                    self.draw_masked_column(cx.screen, posts);
                }
                self.openings[at] = MAXSHORT;
            }
            self.spryscale += self.rw_scalestep;
        }
    }

    /// `R_DrawMaskedColumn`: draws a column that has gaps, given as a
    /// list of posts. Used for sprites and masked mid textures.
    fn draw_masked_column(&mut self, screen: &mut [u8], mut column: &[u8]) {
        let basetexturemid = self.dc_texturemid;

        while column.len() >= 4 && column[0] != 0xff {
            let topdelta = column[0] as i32;
            let length = column[1] as usize;

            // calculate unclipped screen coordinates
            //  for post
            let topscreen = self
                .sprtopscreen
                .0
                .wrapping_add(self.spryscale.0.wrapping_mul(topdelta));
            let bottomscreen = topscreen.wrapping_add(self.spryscale.0.wrapping_mul(length as i32));

            self.dc_yl = topscreen.wrapping_add(FRACUNIT.0 - 1) >> FRACBITS;
            self.dc_yh = bottomscreen.wrapping_sub(1) >> FRACBITS;

            let floorclip = self.clip_at(self.mfloorclip, self.dc_x);
            let ceilingclip = self.clip_at(self.mceilingclip, self.dc_x);
            if self.dc_yh >= floorclip {
                self.dc_yh = floorclip - 1;
            }
            if self.dc_yl <= ceilingclip {
                self.dc_yl = ceilingclip + 1;
            }

            if self.dc_yl <= self.dc_yh {
                self.dc_texturemid = basetexturemid - Fixed::from_int(topdelta);

                // Drawn by either R_DrawColumn
                //  or (SHADOW) R_DrawFuzzColumn.
                match self.colfunc {
                    ColFunc::Base => self.draw_column(screen, &column[3..]),
                    ColFunc::Fuzz => self.draw_fuzz_column(screen),
                    ColFunc::Translated(table) => {
                        self.draw_translated_column(screen, &column[3..], table)
                    }
                }
            }

            match column.get(length + 4..) {
                Some(rest) => column = rest,
                None => break,
            }
        }

        self.dc_texturemid = basetexturemid;
    }

    //
    // r_plane
    //

    /// `R_ClearPlanes`: at begining of frame.
    fn clear_planes(&mut self) {
        // opening / clipping determination
        for i in 0..self.viewwidth as usize {
            self.floorclip[i] = self.viewheight as i16;
            self.ceilingclip[i] = -1;
        }

        self.visplanes.clear();
        self.lastopening = 0;

        // texture calculation
        self.cachedheight = [Fixed::ZERO; SCREENHEIGHT];

        // left to right mapping
        let angle = (self.viewangle - ANG90).fine();

        // scale will be unit scale at SCREENWIDTH/2 distance
        self.basexscale = fine_cosine(angle).div(self.centerxfrac);
        self.baseyscale = -fine_sine(angle).div(self.centerxfrac);
    }

    fn new_visplane(
        &mut self,
        height: Fixed,
        picnum: i32,
        lightlevel: i32,
        minx: i32,
        maxx: i32,
    ) -> usize {
        if self.visplanes.len() == MAXVISPLANES {
            panic!("R_FindPlane: no more visplanes");
        }

        // The spare columns are never set in the original, and stay 0
        // there; its planes start out as zeros.
        let mut top = [0xff; SCREENWIDTH + 2];
        top[0] = 0;
        top[SCREENWIDTH + 1] = 0;
        self.visplanes.push(Visplane {
            height,
            picnum,
            lightlevel,
            minx,
            maxx,
            top,
            bottom: [0; SCREENWIDTH + 2],
        });
        self.visplanes.len() - 1
    }

    /// `R_FindPlane`: the plane for a floor or ceiling of this height,
    /// picture and light, which sectors that look alike share.
    fn find_plane(&mut self, mut height: Fixed, picnum: i32, mut lightlevel: i32) -> usize {
        if picnum == self.skyflatnum {
            // all skys map together
            height = Fixed::ZERO;
            lightlevel = 0;
        }

        let found = self.visplanes.iter().position(|check| {
            height == check.height && picnum == check.picnum && lightlevel == check.lightlevel
        });
        if let Some(check) = found {
            return check;
        }

        self.new_visplane(height, picnum, lightlevel, SCREENWIDTH as i32, -1)
    }

    /// `R_CheckPlane`: makes sure a plane is free between two columns,
    /// by starting a new one like it when it is not.
    fn check_plane(&mut self, pl: usize, start: i32, stop: i32) -> usize {
        let plane = &mut self.visplanes[pl];

        let (intrl, unionl) = if start < plane.minx {
            (plane.minx, start)
        } else {
            (start, plane.minx)
        };
        let (intrh, unionh) = if stop > plane.maxx {
            (plane.maxx, stop)
        } else {
            (stop, plane.maxx)
        };

        let mut x = intrl;
        while x <= intrh {
            if plane.top[(x + 1) as usize] != 0xff {
                break;
            }
            x += 1;
        }

        if x > intrh {
            plane.minx = unionl;
            plane.maxx = unionh;

            // use the same one
            return pl;
        }

        // make a new visplane
        let (height, picnum, lightlevel) = (plane.height, plane.picnum, plane.lightlevel);
        self.new_visplane(height, picnum, lightlevel, start, stop)
    }

    /// `R_MapPlane`: draws one row of a floor or ceiling between two
    /// columns.
    fn map_plane(&mut self, screen: &mut [u8], source: &[u8], y: i32, x1: i32, x2: i32) {
        let row = y as usize;
        let distance;

        if self.planeheight != self.cachedheight[row] {
            self.cachedheight[row] = self.planeheight;
            distance = self.planeheight.mul(self.yslope[row]);
            self.cacheddistance[row] = distance;
            self.ds_xstep = distance.mul(self.basexscale);
            self.cachedxstep[row] = self.ds_xstep;
            self.ds_ystep = distance.mul(self.baseyscale);
            self.cachedystep[row] = self.ds_ystep;
        } else {
            distance = self.cacheddistance[row];
            self.ds_xstep = self.cachedxstep[row];
            self.ds_ystep = self.cachedystep[row];
        }

        let length = distance.mul(self.distscale[x1 as usize]);
        let angle = (self.viewangle + self.xtoviewangle[x1 as usize]).fine();
        self.ds_xfrac = self.viewx + fine_cosine(angle).mul(length);
        self.ds_yfrac = -self.viewy - fine_sine(angle).mul(length);

        self.ds_colormap = match self.fixedcolormap {
            Some(fixed) => fixed,
            None => {
                let index = ((distance.0 >> LIGHTZSHIFT) as u32).min(MAXLIGHTZ as u32 - 1);
                self.zlight[self.planezlight][index as usize]
            }
        };

        self.ds_y = y;
        self.ds_x1 = x1;
        self.ds_x2 = x2;

        self.draw_span(screen, source);
    }

    /// `R_MakeSpans`: given the rows two neighbouring columns of a
    /// plane cover, draws the rows that end and notes where new ones
    /// start.
    #[allow(clippy::too_many_arguments)]
    fn make_spans(
        &mut self,
        screen: &mut [u8],
        source: &[u8],
        x: i32,
        mut t1: i32,
        mut b1: i32,
        mut t2: i32,
        mut b2: i32,
    ) {
        while t1 < t2 && t1 <= b1 {
            self.map_plane(screen, source, t1, self.spanstart[t1 as usize], x - 1);
            t1 += 1;
        }
        while b1 > b2 && b1 >= t1 {
            self.map_plane(screen, source, b1, self.spanstart[b1 as usize], x - 1);
            b1 -= 1;
        }

        while t2 < t1 && t2 <= b2 {
            self.spanstart[t2 as usize] = x;
            t2 += 1;
        }
        while b2 > b1 && b2 >= t2 {
            self.spanstart[b2 as usize] = x;
            b2 -= 1;
        }
    }

    /// `R_DrawPlanes`: at the end of each frame.
    fn draw_planes(&mut self, cx: &mut Cx) {
        for i in 0..self.visplanes.len() {
            let (minx, maxx) = (self.visplanes[i].minx, self.visplanes[i].maxx);
            if minx > maxx {
                continue;
            }
            let picnum = self.visplanes[i].picnum;

            // sky flat
            if picnum == self.skyflatnum {
                self.dc_iscale = self.pspriteiscale >> self.detailshift;

                // Sky is allways drawn full bright,
                //  i.e. colormaps[0] is used.
                // Because of this hack, sky is not affected
                //  by INVUL inverse mapping.
                self.dc_colormap = 0;
                self.dc_texturemid = self.skytexturemid;
                for x in minx..=maxx {
                    self.dc_yl = self.visplanes[i].top[(x + 1) as usize] as i32;
                    self.dc_yh = self.visplanes[i].bottom[(x + 1) as usize] as i32;

                    if self.dc_yl <= self.dc_yh {
                        let angle =
                            (self.viewangle + self.xtoviewangle[x as usize]).0 >> ANGLETOSKYSHIFT;
                        self.dc_x = x;
                        let source = cx.data.get_column(cx.wad, self.skytexture, angle as i32);
                        self.draw_column(cx.screen, source);
                    }
                }
                continue;
            }

            // regular flat
            let lump = cx.data.firstflat + cx.data.flattranslation[picnum as usize];
            let wad = cx.wad;
            let source = wad.lump(lump as usize);

            self.planeheight = (self.visplanes[i].height - self.viewz).abs();
            let light = (self.visplanes[i].lightlevel >> LIGHTSEGSHIFT) + self.extralight;
            self.planezlight = light.clamp(0, LIGHTLEVELS as i32 - 1) as usize;

            self.visplanes[i].top[(maxx + 2) as usize] = 0xff;
            self.visplanes[i].top[minx as usize] = 0xff;

            let stop = maxx + 1;

            for x in minx..=stop {
                let plane = &self.visplanes[i];
                let (t1, b1) = (plane.top[x as usize], plane.bottom[x as usize]);
                let (t2, b2) = (plane.top[(x + 1) as usize], plane.bottom[(x + 1) as usize]);
                self.make_spans(
                    cx.screen, source, x, t1 as i32, b1 as i32, t2 as i32, b2 as i32,
                );
            }
        }
    }

    //
    // r_draw
    //

    /// Where a column of the view has its left pixel in the screen.
    fn screen_at(&self, x: i32, y: i32) -> usize {
        let x = self.viewwindowx + (x << self.detailshift);
        (y + self.viewwindowy) as usize * SCREENWIDTH + x as usize
    }

    /// How many pixels wide a column is drawn: two in low detail.
    fn pixels(&self) -> usize {
        1 << self.detailshift
    }

    /// `R_DrawColumn`: a column is a vertical slice/span from a wall
    /// texture that, given the DOOM style restrictions on the view
    /// orientation, will always have constant z depth. Thus a special
    /// case loop for very fast rendering can be used.
    ///
    /// The source is read through a mask of 127, so a texture of
    /// another height repeats oddly, as in the original. Where the
    /// original would read past the end of the data, this reads zeros.
    fn draw_column(&self, screen: &mut [u8], source: &[u8]) {
        let count = self.dc_yh - self.dc_yl;

        // Zero length, column does not exceed a pixel.
        if count < 0 {
            return;
        }

        let colormap = &self.colormaps[self.dc_colormap..self.dc_colormap + 256];
        let pixels = self.pixels();
        let mut dest = self.screen_at(self.dc_x, self.dc_yl);

        // Determine scaling,
        //  which is the only mapping to be done.
        let fracstep = self.dc_iscale;
        let mut frac =
            self.dc_texturemid + Fixed((self.dc_yl - self.centery).wrapping_mul(fracstep.0));

        // Inner loop that does the actual texture mapping,
        //  e.g. a DDA-lile scaling.
        for _ in 0..=count {
            // Re-map color indices from wall texture column
            //  using a lighting/special effects LUT.
            let texel = source
                .get(((frac.0 >> FRACBITS) & 127) as usize)
                .copied()
                .unwrap_or(0);
            screen[dest..dest + pixels].fill(colormap[texel as usize]);

            dest += SCREENWIDTH;
            frac += fracstep;
        }
    }

    /// `R_DrawFuzzColumn`: framebuffer postprocessing. Creates a fuzzy
    /// image by copying pixels from adjacent ones to left and right.
    /// Used with an all black colormap, this could create the SHADOW
    /// effect, i.e. spectres and invisible players.
    fn draw_fuzz_column(&mut self, screen: &mut [u8]) {
        // Adjust borders. Low...
        if self.dc_yl == 0 {
            self.dc_yl = 1;
        }

        // .. and high.
        if self.dc_yh == self.viewheight - 1 {
            self.dc_yh = self.viewheight - 2;
        }

        let count = self.dc_yh - self.dc_yl;

        // Zero length.
        if count < 0 {
            return;
        }

        let pixels = self.pixels();
        let mut dest = self.screen_at(self.dc_x, self.dc_yl);

        // Looks like an attempt at dithering, using the colormap #6
        //  (of 0-31, a bit brighter than average).
        for _ in 0..=count {
            // Lookup framebuffer, and retrieve a pixel that is either
            //  one column left or right of the current one. Add index
            //  from colormap to index.
            for dest in dest..dest + pixels {
                let from = if FUZZBELOW[self.fuzzpos] {
                    dest + SCREENWIDTH
                } else {
                    dest.wrapping_sub(SCREENWIDTH)
                };
                let pixel = screen.get(from).copied().unwrap_or(0);
                screen[dest] = self.colormaps[6 * 256 + pixel as usize];
            }

            // Clamp table lookup index.
            self.fuzzpos += 1;
            if self.fuzzpos == FUZZTABLE {
                self.fuzzpos = 0;
            }

            dest += SCREENWIDTH;
        }
    }

    /// `R_DrawTranslatedColumn`: used to draw player sprites with the
    /// green colorramp mapped to others. Could be used with different
    /// translation tables, e.g. the lighter colored version of the
    /// BaronOfHell, the HellKnight, uses identical sprites, kinda
    /// brightened up.
    fn draw_translated_column(&self, screen: &mut [u8], source: &[u8], table: usize) {
        let count = self.dc_yh - self.dc_yl;
        if count < 0 {
            return;
        }

        let colormap = &self.colormaps[self.dc_colormap..self.dc_colormap + 256];
        let translation = &self.translationtables[table..table + 256];
        let pixels = self.pixels();
        let mut dest = self.screen_at(self.dc_x, self.dc_yl);

        // Looks familiar.
        let fracstep = self.dc_iscale;
        let mut frac =
            self.dc_texturemid + Fixed((self.dc_yl - self.centery).wrapping_mul(fracstep.0));

        // Here we do an additional index re-mapping.
        for _ in 0..=count {
            // Translation tables are used to map certain colorramps
            //  to other ones, used with PLAY sprites. Thus the "green"
            //  ramp of the player 0 sprite is mapped to gray, red,
            //  black/indigo.
            let texel = source
                .get((frac.0 >> FRACBITS) as usize)
                .copied()
                .unwrap_or(0);
            screen[dest..dest + pixels].fill(colormap[translation[texel as usize] as usize]);
            dest += SCREENWIDTH;

            frac += fracstep;
        }
    }

    /// `R_DrawSpan`: draws a row of a floor or ceiling. With DOOM style
    /// restrictions on view orientation, floors and ceilings have
    /// constant z depth along each row. Flats are 64 by 64 pixels.
    fn draw_span(&self, screen: &mut [u8], source: &[u8]) {
        let colormap = &self.colormaps[self.ds_colormap..self.ds_colormap + 256];
        let mut xfrac = self.ds_xfrac;
        let mut yfrac = self.ds_yfrac;
        let pixels = self.pixels();
        let mut dest = self.screen_at(self.ds_x1, self.ds_y);

        // We do not check for zero spans here?
        let count = self.ds_x2 - self.ds_x1;

        for _ in 0..=count.max(0) {
            // Current texture index in u,v.
            let spot = ((yfrac.0 >> (16 - 6)) & (63 * 64)) + ((xfrac.0 >> 16) & 63);

            // Lookup pixel from flat texture tile,
            //  re-index using light/colormap.
            let texel = source.get(spot as usize).copied().unwrap_or(0);
            screen[dest..dest + pixels].fill(colormap[texel as usize]);
            dest += pixels;

            // Next step in u,v.
            xfrac += self.ds_xstep;
            yfrac += self.ds_ystep;
        }
    }
}
