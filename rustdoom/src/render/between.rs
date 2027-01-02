//! What of the map the renderer draws in another place than the level
//! has it: floors, ceilings and walls that are on their way between two
//! tics. Everything else of the renderer reads them through here.

use super::Cx;
use crate::fixed::Fixed;

/// What the renderer reads of a sector.
#[derive(Copy, Clone)]
pub(super) struct SectorView {
    pub(super) floorheight: Fixed,
    pub(super) ceilingheight: Fixed,
    pub(super) floorpic: i32,
    pub(super) ceilingpic: i32,
    pub(super) lightlevel: i32,
}

pub(super) fn sector_view(cx: &Cx, sector: usize) -> SectorView {
    let s = &cx.level.sectors[sector];
    let heights = cx.scene.heights.get(sector).copied();
    let (floorheight, ceilingheight) = heights.unwrap_or((s.floorheight, s.ceilingheight));
    SectorView {
        floorheight,
        ceilingheight,
        floorpic: s.floorpic as i32,
        ceilingpic: s.ceilingpic as i32,
        lightlevel: s.lightlevel as i32,
    }
}

/// How far the textures of a side are moved along the wall.
pub(super) fn texture_offset(cx: &Cx, side: usize) -> Fixed {
    let offset = cx.scene.offsets.get(side).copied();
    offset.unwrap_or(cx.level.sides[side].textureoffset)
}
