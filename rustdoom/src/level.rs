//! Loading a map, after `p_setup.c`.
//!
//! A map is eleven lumps in a row: a marker with the map's name, then
//! its things, lines, sides, vertexes, segs, subsectors, nodes,
//! sectors, reject table and blockmap. This module turns them into the
//! structures the game plays on (`r_defs.h`).
//!
//! Where the original links structures with pointers, these hold
//! indices into the `Level`'s lists.
//!
//! Not done here yet: spawning the map's things, which needs the play
//! simulation.

mod check;

use crate::angle::Angle;
use crate::bbox::{self, BBox, BOXBOTTOM, BOXLEFT, BOXRIGHT, BOXTOP};
use crate::fixed::{Fixed, FRACBITS};
use crate::rdata::PictureLookup;
use crate::wad::{lump_name_from_bytes, Wad, WadError};

// Order of the lumps of a map, counted from its marker.
pub const ML_LABEL: usize = 0;
pub const ML_THINGS: usize = 1;
pub const ML_LINEDEFS: usize = 2;
pub const ML_SIDEDEFS: usize = 3;
pub const ML_VERTEXES: usize = 4;
pub const ML_SEGS: usize = 5;
pub const ML_SSECTORS: usize = 6;
pub const ML_NODES: usize = 7;
pub const ML_SECTORS: usize = 8;
pub const ML_REJECT: usize = 9;
pub const ML_BLOCKMAP: usize = 10;

// Line flags.
/// Solid, is an obstacle.
pub const ML_BLOCKING: i16 = 1;
/// Blocks monsters only.
pub const ML_BLOCKMONSTERS: i16 = 2;
/// Has a back side.
pub const ML_TWOSIDED: i16 = 4;
/// Upper texture unpegged.
pub const ML_DONTPEGTOP: i16 = 8;
/// Lower texture unpegged.
pub const ML_DONTPEGBOTTOM: i16 = 16;
/// Shown as one sided on the map.
pub const ML_SECRET: i16 = 32;
/// Sound does not cross two of these.
pub const ML_SOUNDBLOCK: i16 = 64;
/// Never shown on the map.
pub const ML_DONTDRAW: i16 = 128;
/// Already seen, so shown on the map.
pub const ML_MAPPED: i16 = 256;

/// Set in a node's child number when the child is a subsector.
pub const NF_SUBSECTOR: u16 = 0x8000;

// The blockmap is a grid of 128 unit squares.
pub const MAPBLOCKUNITS: i32 = 128;
pub const MAPBLOCKSHIFT: u32 = FRACBITS + 7;

/// Largest radius of a thing, for the block boxes of sectors.
pub const MAXRADIUS: Fixed = Fixed::from_int(32);

/// A corner of the map.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Vertex {
    pub x: Fixed,
    pub y: Fixed,
}

/// An area of the map with one floor and one ceiling.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Sector {
    pub floorheight: Fixed,
    pub ceilingheight: Fixed,
    /// The flats of the floor and ceiling, counted from the first flat.
    pub floorpic: i16,
    pub ceilingpic: i16,
    pub lightlevel: i16,
    pub special: i16,
    pub tag: i16,
    /// Middle of the sector's bounding box, where its sounds come from.
    pub soundorg: Vertex,
    /// The sector's bounding box in blockmap squares.
    pub blockbox: [i32; 4],
    /// The lines that have this sector on either side.
    pub lines: Vec<usize>,
    /// The thinker moving this sector's floor or ceiling, if one is:
    /// a slot in the list of thinkers of the game being played.
    pub specialdata: Option<usize>,
    /// How far a noise has come into this sector: 0 not at all, 1
    /// freely, 2 through one line that blocks sound.
    pub soundtraversed: i32,
    /// The thing that made the noise, a slot in the list of thinkers.
    pub soundtarget: Option<usize>,
    /// Marks the sector as seen in the sweep with this number.
    pub validcount: i32,
}

/// One side of a line: what the wall looks like.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Side {
    /// Added to the column the texture is read from.
    pub textureoffset: Fixed,
    /// Added to the row the texture is read from.
    pub rowoffset: Fixed,
    /// Texture numbers. Zero means no texture.
    pub toptexture: i16,
    pub bottomtexture: i16,
    pub midtexture: i16,
    /// The sector this side faces.
    pub sector: usize,
}

/// How a line runs, to speed up side tests.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum SlopeType {
    Horizontal,
    Vertical,
    Positive,
    Negative,
}

/// A wall or an invisible border between sectors.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Line {
    pub v1: usize,
    pub v2: usize,
    /// `v2 - v1`, for side checking.
    pub dx: Fixed,
    pub dy: Fixed,
    pub flags: i16,
    pub special: i16,
    pub tag: i16,
    /// The line's sides. The second is -1 if the line has one side.
    pub sidenum: [i16; 2],
    pub bbox: BBox,
    pub slopetype: SlopeType,
    /// The sectors on the front and back, if there is a side there.
    pub frontsector: Option<usize>,
    pub backsector: Option<usize>,
}

/// A piece of a line, as cut up by the node builder for drawing.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Seg {
    pub v1: usize,
    pub v2: usize,
    /// How far along the line this piece starts.
    pub offset: Fixed,
    pub angle: Angle,
    pub sidedef: usize,
    pub linedef: usize,
    pub frontsector: usize,
    /// The sector behind, for pieces of lines flagged as two sided.
    pub backsector: Option<usize>,
}

/// A convex piece of a sector: a run of segs.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SubSector {
    pub sector: usize,
    pub numlines: i16,
    pub firstline: i16,
}

/// A node of the tree that divides the map for drawing.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Node {
    /// The dividing line runs from (x, y) to (x + dx, y + dy).
    pub x: Fixed,
    pub y: Fixed,
    pub dx: Fixed,
    pub dy: Fixed,
    /// The bounding box of each child.
    pub bbox: [BBox; 2],
    /// A node number, or a subsector number with `NF_SUBSECTOR` set.
    pub children: [u16; 2],
}

/// A thing as placed in the map: a monster, an item, a player start.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct MapThing {
    pub x: i16,
    pub y: i16,
    pub angle: i16,
    pub kind: i16,
    pub options: i16,
}

/// The grid that tells which lines cross each 128 unit square.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BlockMap {
    /// The bottom left corner of the grid.
    pub orgx: Fixed,
    pub orgy: Fixed,
    /// Size in squares.
    pub width: i32,
    pub height: i32,
    /// The whole lump as 16 bit numbers. After the four header words
    /// comes one offset for each square, counted from the start of the
    /// lump, to a list of line numbers that ends with -1.
    pub lump: Vec<i16>,
}

impl BlockMap {
    /// The offsets of the squares: `blockmap` in the original.
    pub fn offsets(&self) -> &[i16] {
        &self.lump[4..]
    }
}

/// A loaded map.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Level {
    pub vertexes: Vec<Vertex>,
    pub sectors: Vec<Sector>,
    pub sides: Vec<Side>,
    pub lines: Vec<Line>,
    pub subsectors: Vec<SubSector>,
    pub nodes: Vec<Node>,
    pub segs: Vec<Seg>,
    pub things: Vec<MapThing>,
    pub blockmap: BlockMap,
    /// For every pair of sectors, one bit that is set when monsters in
    /// the one can never see into the other.
    pub reject: Vec<u8>,
}

fn short(data: &[u8], at: usize) -> i16 {
    i16::from_le_bytes([data[at], data[at + 1]])
}

fn fixed(data: &[u8], at: usize) -> Fixed {
    Fixed::from_int(short(data, at) as i32)
}

fn bad(what: String) -> WadError {
    WadError::BadLump(what)
}

/// Checks a number from the map against the length of the list it
/// points into. The original does not check, and reads whatever is
/// there.
fn index(value: i16, len: usize, what: &str) -> Result<usize, WadError> {
    if value >= 0 && (value as usize) < len {
        Ok(value as usize)
    } else {
        Err(bad(format!("{what} {value} is out of range (0..{len})")))
    }
}

/// The name of a map's marker lump: `E1M1`, or `MAP01` for DOOM II.
pub fn map_lump_name(episode: i32, map: i32, commercial: bool) -> String {
    if commercial {
        format!("MAP{map:02}")
    } else {
        format!("E{episode}M{map}")
    }
}

/// The episode and map of a marker lump with this name, or `None` for
/// any other lump.
pub fn map_numbers(name: &str, commercial: bool) -> Option<(i32, i32)> {
    let digit = |c: u8| (c as char).to_digit(10).map(|n| n as i32);
    match *name.to_ascii_uppercase().as_bytes() {
        [b'E', e @ b'1'..=b'9', b'M', m @ b'1'..=b'9'] if !commercial => {
            Some((digit(e)?, digit(m)?))
        }
        [b'M', b'A', b'P', tens, ones] if commercial => {
            Some((1, digit(tens)? * 10 + digit(ones)?)).filter(|&(_, map)| map > 0)
        }
        _ => None,
    }
}

impl Level {
    /// The loading half of `P_SetupLevel`: reads the map whose marker
    /// lump has this name. `pictures` turns the names of wall and floor
    /// pictures into their numbers.
    pub fn load(wad: &Wad, name: &str, pictures: &impl PictureLookup) -> Result<Level, WadError> {
        let lumpnum = wad.get_num_for_name(name)?;
        if lumpnum + ML_BLOCKMAP >= wad.num_lumps() {
            return Err(bad(format!("{name} is not followed by the lumps of a map")));
        }

        // note: most of this ordering is important
        let blockmap = load_blockmap(wad.lump(lumpnum + ML_BLOCKMAP))?;
        let vertexes = load_vertexes(wad.lump(lumpnum + ML_VERTEXES));
        let mut sectors = load_sectors(wad.lump(lumpnum + ML_SECTORS), pictures)?;
        let sides = load_sidedefs(wad.lump(lumpnum + ML_SIDEDEFS), &sectors, pictures)?;
        let lines = load_linedefs(wad.lump(lumpnum + ML_LINEDEFS), &vertexes, &sides)?;
        let mut subsectors = load_subsectors(wad.lump(lumpnum + ML_SSECTORS));
        let nodes = load_nodes(wad.lump(lumpnum + ML_NODES));
        let segs = load_segs(wad.lump(lumpnum + ML_SEGS), &vertexes, &lines, &sides)?;
        let reject = wad.lump(lumpnum + ML_REJECT).to_vec();

        group_lines(
            &mut sectors,
            &mut subsectors,
            &segs,
            &sides,
            &lines,
            &vertexes,
            &blockmap,
        )?;
        check::check_lines(&lines)?;
        check::check_blocklists(&blockmap, lines.len())?;
        check::check_subsectors(&subsectors, segs.len())?;
        check::check_nodes(&nodes, subsectors.len())?;

        let things = load_things(wad.lump(lumpnum + ML_THINGS));

        Ok(Level {
            vertexes,
            sectors,
            sides,
            lines,
            subsectors,
            nodes,
            segs,
            things,
            blockmap,
            reject,
        })
    }
}

/// `P_LoadVertexes`
fn load_vertexes(data: &[u8]) -> Vec<Vertex> {
    data.chunks_exact(4)
        .map(|ml| Vertex {
            x: fixed(ml, 0),
            y: fixed(ml, 2),
        })
        .collect()
}

/// `P_LoadSectors`
fn load_sectors(data: &[u8], pictures: &impl PictureLookup) -> Result<Vec<Sector>, WadError> {
    data.chunks_exact(26)
        .map(|ms| {
            Ok(Sector {
                floorheight: fixed(ms, 0),
                ceilingheight: fixed(ms, 2),
                floorpic: pictures.flat_num_for_name(&lump_name_from_bytes(&ms[4..12]))? as i16,
                ceilingpic: pictures.flat_num_for_name(&lump_name_from_bytes(&ms[12..20]))? as i16,
                lightlevel: short(ms, 20),
                special: short(ms, 22),
                tag: short(ms, 24),
                soundorg: Vertex {
                    x: Fixed::ZERO,
                    y: Fixed::ZERO,
                },
                blockbox: [0; 4],
                lines: Vec::new(),
                specialdata: None,
                soundtraversed: 0,
                soundtarget: None,
                validcount: 0,
            })
        })
        .collect()
}

/// `P_LoadSideDefs`
fn load_sidedefs(
    data: &[u8],
    sectors: &[Sector],
    pictures: &impl PictureLookup,
) -> Result<Vec<Side>, WadError> {
    // The name is looked up as it stands in the lump, all eight bytes.
    let texture = |name: &[u8]| -> Result<i16, WadError> {
        let mut name8 = [0u8; 8];
        name8.copy_from_slice(name);
        Ok(pictures.texture_num_for_name(&name8)? as i16)
    };

    data.chunks_exact(30)
        .map(|msd| {
            Ok(Side {
                textureoffset: fixed(msd, 0),
                rowoffset: fixed(msd, 2),
                toptexture: texture(&msd[4..12])?,
                bottomtexture: texture(&msd[12..20])?,
                midtexture: texture(&msd[20..28])?,
                sector: index(short(msd, 28), sectors.len(), "sidedef sector")?,
            })
        })
        .collect()
}

/// `P_LoadLineDefs`
fn load_linedefs(data: &[u8], vertexes: &[Vertex], sides: &[Side]) -> Result<Vec<Line>, WadError> {
    data.chunks_exact(14)
        .map(|mld| {
            let v1 = index(short(mld, 0), vertexes.len(), "linedef vertex")?;
            let v2 = index(short(mld, 2), vertexes.len(), "linedef vertex")?;
            let (p1, p2) = (vertexes[v1], vertexes[v2]);
            let dx = p2.x - p1.x;
            let dy = p2.y - p1.y;

            let slopetype = if dx == Fixed::ZERO {
                SlopeType::Vertical
            } else if dy == Fixed::ZERO {
                SlopeType::Horizontal
            } else if dy.div(dx) > Fixed::ZERO {
                SlopeType::Positive
            } else {
                SlopeType::Negative
            };

            let mut bbox = [Fixed::ZERO; 4];
            if p1.x < p2.x {
                bbox[BOXLEFT] = p1.x;
                bbox[BOXRIGHT] = p2.x;
            } else {
                bbox[BOXLEFT] = p2.x;
                bbox[BOXRIGHT] = p1.x;
            }
            if p1.y < p2.y {
                bbox[BOXBOTTOM] = p1.y;
                bbox[BOXTOP] = p2.y;
            } else {
                bbox[BOXBOTTOM] = p2.y;
                bbox[BOXTOP] = p1.y;
            }

            let sidenum = [short(mld, 10), short(mld, 12)];
            let sector_of = |side: i16| -> Result<Option<usize>, WadError> {
                if side == -1 {
                    Ok(None)
                } else {
                    Ok(Some(
                        sides[index(side, sides.len(), "linedef side")?].sector,
                    ))
                }
            };

            Ok(Line {
                v1,
                v2,
                dx,
                dy,
                flags: short(mld, 4),
                special: short(mld, 6),
                tag: short(mld, 8),
                sidenum,
                bbox,
                slopetype,
                frontsector: sector_of(sidenum[0])?,
                backsector: sector_of(sidenum[1])?,
            })
        })
        .collect()
}

/// `P_LoadSubsectors`. The sectors are filled in by `group_lines`.
fn load_subsectors(data: &[u8]) -> Vec<SubSector> {
    data.chunks_exact(4)
        .map(|ms| SubSector {
            sector: 0,
            numlines: short(ms, 0),
            firstline: short(ms, 2),
        })
        .collect()
}

/// `P_LoadNodes`
fn load_nodes(data: &[u8]) -> Vec<Node> {
    data.chunks_exact(28)
        .map(|mn| {
            let mut bbox = [[Fixed::ZERO; 4]; 2];
            for (j, child) in bbox.iter_mut().enumerate() {
                for (k, side) in child.iter_mut().enumerate() {
                    *side = fixed(mn, 8 + (j * 4 + k) * 2);
                }
            }
            Node {
                x: fixed(mn, 0),
                y: fixed(mn, 2),
                dx: fixed(mn, 4),
                dy: fixed(mn, 6),
                bbox,
                children: [short(mn, 24) as u16, short(mn, 26) as u16],
            }
        })
        .collect()
}

/// `P_LoadSegs`
fn load_segs(
    data: &[u8],
    vertexes: &[Vertex],
    lines: &[Line],
    sides: &[Side],
) -> Result<Vec<Seg>, WadError> {
    data.chunks_exact(12)
        .map(|ml| {
            let linedef = index(short(ml, 6), lines.len(), "seg linedef")?;
            let ldef = &lines[linedef];
            let side = index(short(ml, 8), 2, "seg side")?;
            let sidedef = index(ldef.sidenum[side], sides.len(), "seg sidedef")?;

            let backsector = if ldef.flags & ML_TWOSIDED != 0 {
                let back = index(ldef.sidenum[side ^ 1], sides.len(), "seg back sidedef")?;
                Some(sides[back].sector)
            } else {
                None
            };

            Ok(Seg {
                v1: index(short(ml, 0), vertexes.len(), "seg vertex")?,
                v2: index(short(ml, 2), vertexes.len(), "seg vertex")?,
                angle: Angle((short(ml, 4) as i32).wrapping_shl(16) as u32),
                offset: fixed(ml, 10),
                sidedef,
                linedef,
                frontsector: sides[sidedef].sector,
                backsector,
            })
        })
        .collect()
}

/// The first half of `P_LoadThings`: reads the things. Spawning them
/// comes with the rest of the game.
fn load_things(data: &[u8]) -> Vec<MapThing> {
    data.chunks_exact(10)
        .map(|mt| MapThing {
            x: short(mt, 0),
            y: short(mt, 2),
            angle: short(mt, 4),
            kind: short(mt, 6),
            options: short(mt, 8),
        })
        .collect()
}

/// `P_LoadBlockMap`
fn load_blockmap(data: &[u8]) -> Result<BlockMap, WadError> {
    let lump: Vec<i16> = data.chunks_exact(2).map(|word| short(word, 0)).collect();
    if lump.len() < 4 {
        return Err(bad("the blockmap is cut short".to_string()));
    }

    // The offsets of the squares have to fit in the lump. That also
    // bounds the memory that goes by the size of the grid.
    let (width, height) = (lump[2] as i32, lump[3] as i32);
    if width <= 0 || height <= 0 || (width * height) as usize > lump.len() - 4 {
        return Err(bad(format!(
            "a blockmap of {width} by {height} squares does not fit in its lump"
        )));
    }

    Ok(BlockMap {
        orgx: Fixed::from_int(lump[0] as i32),
        orgy: Fixed::from_int(lump[1] as i32),
        width,
        height,
        lump,
    })
}

/// `P_GroupLines`: builds sector line lists and subsector sector
/// numbers, and finds block bounding boxes for sectors.
fn group_lines(
    sectors: &mut [Sector],
    subsectors: &mut [SubSector],
    segs: &[Seg],
    sides: &[Side],
    lines: &[Line],
    vertexes: &[Vertex],
    blockmap: &BlockMap,
) -> Result<(), WadError> {
    // look up sector number for each subsector
    for ss in subsectors.iter_mut() {
        let seg = &segs[index(ss.firstline, segs.len(), "subsector seg")?];
        ss.sector = sides[seg.sidedef].sector;
    }

    // build line tables for each sector
    for (i, sector) in sectors.iter_mut().enumerate() {
        let mut bbox = bbox::clear_box();

        for (j, li) in lines.iter().enumerate() {
            if li.frontsector == Some(i) || li.backsector == Some(i) {
                sector.lines.push(j);
                bbox::add_to_box(&mut bbox, vertexes[li.v1].x, vertexes[li.v1].y);
                bbox::add_to_box(&mut bbox, vertexes[li.v2].x, vertexes[li.v2].y);
            }
        }

        // set the degenmobj_t to the middle of the bounding box
        sector.soundorg.x = Fixed((bbox[BOXRIGHT] + bbox[BOXLEFT]).0 / 2);
        sector.soundorg.y = Fixed((bbox[BOXTOP] + bbox[BOXBOTTOM]).0 / 2);

        // adjust bounding box to map blocks
        let block = (bbox[BOXTOP] - blockmap.orgy + MAXRADIUS).0 >> MAPBLOCKSHIFT;
        sector.blockbox[BOXTOP] = if block >= blockmap.height {
            blockmap.height - 1
        } else {
            block
        };

        let block = (bbox[BOXBOTTOM] - blockmap.orgy - MAXRADIUS).0 >> MAPBLOCKSHIFT;
        sector.blockbox[BOXBOTTOM] = if block < 0 { 0 } else { block };

        let block = (bbox[BOXRIGHT] - blockmap.orgx + MAXRADIUS).0 >> MAPBLOCKSHIFT;
        sector.blockbox[BOXRIGHT] = if block >= blockmap.width {
            blockmap.width - 1
        } else {
            block
        };

        let block = (bbox[BOXLEFT] - blockmap.orgx - MAXRADIUS).0 >> MAPBLOCKSHIFT;
        sector.blockbox[BOXLEFT] = if block < 0 { 0 } else { block };
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wad::tests::build_wad;
    use crate::wad::LumpName;

    /// Numbers pictures by the last character of their names.
    struct ByLastDigit;

    fn last_digit(name: &LumpName) -> i32 {
        let len = name.iter().position(|&c| c == 0).unwrap_or(8);
        match name[..len].last() {
            Some(c) if c.is_ascii_digit() => (c - b'0') as i32,
            _ => 0,
        }
    }

    impl PictureLookup for ByLastDigit {
        fn flat_num_for_name(&self, name: &LumpName) -> Result<i32, WadError> {
            Ok(last_digit(name))
        }
        fn texture_num_for_name(&self, name: &LumpName) -> Result<i32, WadError> {
            Ok(last_digit(name))
        }
    }

    fn shorts(values: &[i16]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    fn name8(name: &str) -> [u8; 8] {
        crate::wad::lump_name(name)
    }

    /// A square room, 256 units on a side, made of one sector.
    fn square_room() -> Wad {
        let vertexes = shorts(&[0, 0, 0, 256, 256, 256, 256, 0]);

        let mut sectors = shorts(&[0, 128]);
        sectors.extend_from_slice(&name8("FLOOR4_8"));
        sectors.extend_from_slice(&name8("CEIL3_5"));
        sectors.extend_from_slice(&shorts(&[160, 0, 7]));

        let mut sidedefs = shorts(&[8, -4]);
        sidedefs.extend_from_slice(&name8("-"));
        sidedefs.extend_from_slice(&name8("-"));
        sidedefs.extend_from_slice(&name8("STARTAN3"));
        sidedefs.extend_from_slice(&shorts(&[0]));

        // Four walls, clockwise, all with the one side.
        let mut linedefs = Vec::new();
        let mut segs = Vec::new();
        for (i, (v1, v2)) in [(0, 1), (1, 2), (2, 3), (3, 0)].into_iter().enumerate() {
            linedefs.extend_from_slice(&shorts(&[v1, v2, ML_BLOCKING, 0, 0, 0, -1]));
            segs.extend_from_slice(&shorts(&[v1, v2, 0x4000, i as i16, 0, 0]));
        }

        let ssectors = shorts(&[4, 0]);
        let things = shorts(&[128, 128, 90, 1, 7]);
        // One square at (0, 0), holding all four lines.
        let blockmap = shorts(&[0, 0, 2, 2, 8, 8, 8, 8, 0, 0, 1, 2, 3, -1]);

        let mut wad = Wad::new();
        wad.add_wad(
            build_wad(
                b"PWAD",
                &[
                    ("E1M1", b""),
                    ("THINGS", &things),
                    ("LINEDEFS", &linedefs),
                    ("SIDEDEFS", &sidedefs),
                    ("VERTEXES", &vertexes),
                    ("SEGS", &segs),
                    ("SSECTORS", &ssectors),
                    ("NODES", b""),
                    ("SECTORS", &sectors),
                    ("REJECT", &[0]),
                    ("BLOCKMAP", &blockmap),
                ],
            ),
            "room",
        )
        .unwrap();
        wad
    }

    #[test]
    fn map_names() {
        assert_eq!(map_lump_name(1, 5, false), "E1M5");
        assert_eq!(map_lump_name(1, 7, true), "MAP07");
        assert_eq!(map_lump_name(1, 31, true), "MAP31");
    }

    #[test]
    fn numbers_of_map_names() {
        assert_eq!(map_numbers("e1m5", false), Some((1, 5)));
        assert_eq!(map_numbers("MAP31", true), Some((1, 31)));
        for (name, commercial) in [
            ("E1M5", true),
            ("MAP31", false),
            ("E0M1", false),
            ("E1M0", false),
            ("E1M10", false),
            ("MAP00", true),
            ("MAP1", true),
            ("DEMO1", false),
            ("", false),
        ] {
            assert_eq!(map_numbers(name, commercial), None, "{name}");
        }
    }

    #[test]
    fn loads_a_room() {
        let level = Level::load(&square_room(), "e1m1", &ByLastDigit).unwrap();

        assert_eq!(level.vertexes.len(), 4);
        assert_eq!(
            level.vertexes[2],
            Vertex {
                x: Fixed::from_int(256),
                y: Fixed::from_int(256)
            }
        );

        let sector = &level.sectors[0];
        assert_eq!(sector.ceilingheight, Fixed::from_int(128));
        assert_eq!((sector.floorpic, sector.ceilingpic), (8, 5));
        assert_eq!((sector.lightlevel, sector.tag), (160, 7));
        assert_eq!(sector.lines, vec![0, 1, 2, 3]);
        assert_eq!(
            sector.soundorg,
            Vertex {
                x: Fixed::from_int(128),
                y: Fixed::from_int(128)
            }
        );
        // Top, bottom, left, right, held to the two by two grid.
        assert_eq!(sector.blockbox, [1, 0, 0, 1]);

        let side = &level.sides[0];
        assert_eq!(
            (side.textureoffset, side.rowoffset),
            (Fixed::from_int(8), Fixed::from_int(-4))
        );
        assert_eq!((side.toptexture, side.midtexture), (0, 3));

        let west = &level.lines[0];
        assert_eq!((west.dx, west.dy), (Fixed::ZERO, Fixed::from_int(256)));
        assert_eq!(west.slopetype, SlopeType::Vertical);
        assert_eq!(level.lines[1].slopetype, SlopeType::Horizontal);
        assert_eq!((west.frontsector, west.backsector), (Some(0), None));
        assert_eq!(west.bbox[BOXTOP], Fixed::from_int(256));

        let seg = &level.segs[3];
        assert_eq!(seg.angle, crate::angle::ANG90);
        assert_eq!((seg.linedef, seg.frontsector, seg.backsector), (3, 0, None));

        assert_eq!(level.subsectors[0].sector, 0);
        assert_eq!(
            level.things,
            vec![MapThing {
                x: 128,
                y: 128,
                angle: 90,
                kind: 1,
                options: 7
            }]
        );
        assert_eq!((level.blockmap.width, level.blockmap.height), (2, 2));
        assert_eq!(level.blockmap.offsets()[0], 8);
    }

    #[test]
    fn a_missing_map_is_an_error() {
        assert!(matches!(
            Level::load(&square_room(), "E1M2", &ByLastDigit),
            Err(WadError::LumpNotFound(_))
        ));
    }
}
