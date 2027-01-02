//! Wall textures, flats, sprite sizes and light tables, after `r_data.c`.
//!
//! A wall texture is put together from one or more patches, pictures
//! stored in the WAD column by column. Where a column of a texture is
//! covered by a single patch it is read straight from that patch.
//! Where patches overlap, the columns are built once and kept (the
//! "composite").

use crate::fixed::Fixed;
use crate::wad::{lump_name, lump_name_from_bytes, lump_name_str, LumpName, Wad, WadError};

/// Animating textures and planes (`anim_t`).
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
struct Anim {
    istexture: bool,
    basepic: i32,
    numpics: i32,
    speed: i32,
}

/// `animdefs`: floor/ceiling animation sequences, defined by first and
/// last frame, i.e. the flat (64x64 tile) name to be used. The full
/// animation sequence is given using all the flats between the start
/// and end entry, in the order found in the WAD file.
///
/// Whether it is a wall texture, the last name, the first, and the
/// tics each picture shows.
const ANIMDEFS: [(bool, &str, &str, i32); 22] = [
    (false, "NUKAGE3", "NUKAGE1", 8),
    (false, "FWATER4", "FWATER1", 8),
    (false, "SWATER4", "SWATER1", 8),
    (false, "LAVA4", "LAVA1", 8),
    (false, "BLOOD3", "BLOOD1", 8),
    // DOOM II flat animations.
    (false, "RROCK08", "RROCK05", 8),
    (false, "SLIME04", "SLIME01", 8),
    (false, "SLIME08", "SLIME05", 8),
    (false, "SLIME12", "SLIME09", 8),
    (true, "BLODGR4", "BLODGR1", 8),
    (true, "SLADRIP3", "SLADRIP1", 8),
    (true, "BLODRIP4", "BLODRIP1", 8),
    (true, "FIREWALL", "FIREWALA", 8),
    (true, "GSTFONT3", "GSTFONT1", 8),
    (true, "FIRELAVA", "FIRELAV3", 8),
    (true, "FIREMAG3", "FIREMAG1", 8),
    (true, "FIREBLU2", "FIREBLU1", 8),
    (true, "ROCKRED3", "ROCKRED1", 8),
    (true, "BFALL4", "BFALL1", 8),
    (true, "SFALL4", "SFALL1", 8),
    (true, "WFALL4", "WFALL1", 8),
    (true, "DBRAIN4", "DBRAIN1", 8),
];

/// A patch placed in a texture.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TexPatch {
    /// Where the top left of the patch goes in the texture.
    pub originx: i32,
    pub originy: i32,
    /// The lump that holds the patch.
    pub patch: usize,
}

/// A wall texture.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Texture {
    /// Kept for looking textures up, and for switch changing.
    pub name: LumpName,
    pub width: i16,
    pub height: i16,
    /// All the patches, drawn back to front.
    pub patches: Vec<TexPatch>,
    /// For each column: the patch lump it is read from, or -1 for a
    /// column of the composite.
    pub columnlump: Vec<i16>,
    /// For each column: where its pixels start, in that lump or in the
    /// composite.
    pub columnofs: Vec<u16>,
    /// The overlapping columns, built when first asked for.
    pub composite: Option<Vec<u8>>,
    pub compositesize: i32,
    /// Columns repeat across the texture through this mask.
    pub widthmask: i32,
    /// The height as fixed point, for texture pegging.
    pub heightfixed: Fixed,
}

/// Everything `R_InitData` loads.
#[derive(Clone, Debug)]
pub struct RenderData {
    /// The animated pictures this game has (`anims`).
    anims: Vec<Anim>,
    pub textures: Vec<Texture>,
    /// For animated walls: the texture to draw for each texture number.
    pub texturetranslation: Vec<i32>,

    /// Flats are the lumps between `F_START` and `F_END`.
    pub firstflat: i32,
    pub lastflat: i32,
    pub numflats: i32,
    /// For animated floors, as `texturetranslation`.
    pub flattranslation: Vec<i32>,

    /// Sprites are the lumps between `S_START` and `S_END`.
    pub firstspritelump: i32,
    pub lastspritelump: i32,
    pub numspritelumps: i32,
    /// Width and offsets of every sprite lump, for positioning.
    pub spritewidth: Vec<Fixed>,
    pub spriteoffset: Vec<Fixed>,
    pub spritetopoffset: Vec<Fixed>,

    /// The light tables: 34 maps of 256 colors each, or at least the 33
    /// that are used.
    pub colormaps: Vec<u8>,
}

/// Looks up the pictures a map refers to by name.
pub trait PictureLookup {
    /// `R_FlatNumForName`
    fn flat_num_for_name(&self, name: &LumpName) -> Result<i32, WadError>;
    /// `R_TextureNumForName`
    fn texture_num_for_name(&self, name: &LumpName) -> Result<i32, WadError>;
    /// How many flats there are, `numflats` in the original.
    fn flat_count(&self) -> usize {
        0
    }
    /// The height of each texture, `textureheight` in the original.
    fn texture_heights(&self) -> Vec<Fixed> {
        Vec::new()
    }
}

fn short(data: &[u8], at: usize) -> i16 {
    i16::from_le_bytes([data[at], data[at + 1]])
}

fn long(data: &[u8], at: usize) -> i32 {
    i32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
}

/// The most work all textures may be together: for each, its columns
/// times its patches. The shareware game comes to 58,328. A texture's
/// definition is small and can be named any number of times, so without
/// this a small file could ask for any amount of memory and time.
const MAXCOLUMNS: usize = 1 << 22;

/// The light tables the game uses, of 256 colours each: 32 levels of
/// light, and the one of invulnerability.
const COLORMAPS: usize = 33 * 256;

/// A flat is 64 by 64 pixels.
const FLATSIZE: usize = 64 * 64;

fn bad(what: String) -> WadError {
    WadError::BadLump(what)
}

/// The width of a patch lump.
fn patch_width(patch: &[u8]) -> i32 {
    short(patch, 0) as i32
}

/// Where column `x` of a patch lump starts.
fn patch_columnofs(patch: &[u8], x: i32) -> i32 {
    long(patch, 8 + 4 * x as usize)
}

/// The pixels of a patch are trusted to be there when a texture is put
/// together: a patch has a place for each of its columns, and each of
/// these is in the lump. (Where a column ends is seen when it is read.)
fn check_patch(patch: &[u8]) -> bool {
    if patch.len() < 8 {
        return false;
    }
    let columns = patch_width(patch).max(0) as usize;
    patch.len() >= 8 + 4 * columns
        && patch[8..8 + 4 * columns]
            .as_chunks::<4>()
            .0
            .iter()
            .all(|&ofs| (0..patch.len() as i32).contains(&i32::from_le_bytes(ofs)))
}

impl RenderData {
    /// `R_InitData`
    pub fn new(wad: &Wad) -> Result<RenderData, WadError> {
        let textures = init_textures(wad)?;
        let texturetranslation = (0..=textures.len() as i32).collect();

        // R_InitFlats
        let firstflat = wad.get_num_for_name("F_START")? as i32 + 1;
        let lastflat = wad.get_num_for_name("F_END")? as i32 - 1;
        let numflats = lastflat - firstflat + 1;
        let flattranslation = (0..=numflats).collect();

        // R_InitSpriteLumps
        let firstspritelump = wad.get_num_for_name("S_START")? as i32 + 1;
        let lastspritelump = wad.get_num_for_name("S_END")? as i32 - 1;
        let numspritelumps = lastspritelump - firstspritelump + 1;
        let mut spritewidth = Vec::new();
        let mut spriteoffset = Vec::new();
        let mut spritetopoffset = Vec::new();
        for lump in firstspritelump..=lastspritelump {
            let patch = wad.lump(lump as usize);
            if patch.len() < 8 {
                return Err(bad(format!("sprite lump {lump} is cut short")));
            }
            spritewidth.push(Fixed::from_int(short(patch, 0) as i32));
            spriteoffset.push(Fixed::from_int(short(patch, 4) as i32));
            spritetopoffset.push(Fixed::from_int(short(patch, 6) as i32));
        }

        // R_InitColormaps
        let colormaps = wad.lump_by_name("COLORMAP")?.to_vec();
        if colormaps.len() < COLORMAPS {
            return Err(bad("COLORMAP is too short".to_string()));
        }

        let mut data = RenderData {
            anims: Vec::new(),
            textures,
            texturetranslation,
            firstflat,
            lastflat,
            numflats,
            flattranslation,
            firstspritelump,
            lastspritelump,
            numspritelumps,
            spritewidth,
            spriteoffset,
            spritetopoffset,
            colormaps,
        };
        data.init_pic_anims(wad)?;
        Ok(data)
    }

    /// `P_InitPicAnims`: finds the animated pictures that this game
    /// has.
    fn init_pic_anims(&mut self, wad: &Wad) -> Result<(), WadError> {
        for &(istexture, endname, startname, speed) in &ANIMDEFS {
            let (picnum, basepic) = if istexture {
                // different episode ?
                if self.check_texture_num_for_name(&lump_name(startname)) == -1 {
                    continue;
                }
                let end = self.check_texture_num_for_name(&lump_name(endname));
                if end == -1 {
                    return Err(bad(format!("R_TextureNumForName: {endname} not found")));
                }
                (end, self.check_texture_num_for_name(&lump_name(startname)))
            } else {
                let Some(start) = wad.check_num_for_name(startname) else {
                    continue;
                };
                let end = wad.get_num_for_name(endname)?;
                (end as i32 - self.firstflat, start as i32 - self.firstflat)
            };
            let numpics = picnum - basepic + 1;
            let known = istexture || (basepic >= 0 && picnum < self.numflats);
            if numpics < 2 || !known {
                return Err(bad(format!(
                    "P_InitPicAnims: bad cycle from {startname} to {endname}"
                )));
            }
            self.anims.push(Anim {
                istexture,
                basepic,
                numpics,
                speed,
            });
        }
        Ok(())
    }

    /// The part of `P_UpdateSpecials` that animates flats and textures
    /// globally: sets which picture of each cycle shows at a level
    /// time.
    pub fn animate(&mut self, leveltime: i32) {
        for anim in &self.anims {
            for i in anim.basepic..anim.basepic + anim.numpics {
                let pic = anim.basepic + ((leveltime / anim.speed + i) % anim.numpics);
                if anim.istexture {
                    self.texturetranslation[i as usize] = pic;
                } else {
                    self.flattranslation[i as usize] = pic;
                }
            }
        }
    }

    /// `R_CheckTextureNumForName`: the number of a texture, or -1.
    /// A name that starts with `-` means no texture, which is number 0.
    pub fn check_texture_num_for_name(&self, name: &LumpName) -> i32 {
        if name[0] == b'-' {
            return 0;
        }

        self.textures
            .iter()
            .position(|texture| names_match(&texture.name, name))
            .map_or(-1, |i| i as i32)
    }

    /// `R_GetColumn`: the pixels of one column of a texture, from its
    /// top down. The slice runs on past the end of the column.
    pub fn get_column<'a>(&'a mut self, wad: &'a Wad, tex: i32, col: i32) -> &'a [u8] {
        let texture = &mut self.textures[tex as usize];
        let col = (col & texture.widthmask) as usize;
        let lump = texture.columnlump[col];
        let ofs = texture.columnofs[col] as usize;

        // Not ">= 0": a column from lump 0 is taken for a composite one,
        // as in the original. Lump 0 is never a patch.
        if lump > 0 {
            return wad.lump(lump as usize).get(ofs..).unwrap_or(&[]);
        }

        self.composite(wad, tex).get(ofs..).unwrap_or(&[])
    }

    /// A column of a see-through texture as the list of posts it is
    /// stored as in its patch: three bytes before where `get_column`
    /// points.
    ///
    /// Only a column that comes from a single patch has posts. For a
    /// composite column the original reads whatever lies before the
    /// column as if it were posts. Here that is the same for all
    /// columns but the first, which gives `None`.
    pub fn get_masked_column<'a>(
        &'a mut self,
        wad: &'a Wad,
        tex: i32,
        col: i32,
    ) -> Option<&'a [u8]> {
        let texture = &self.textures[tex as usize];
        let col = (col & texture.widthmask) as usize;
        let lump = texture.columnlump[col];
        let start = (texture.columnofs[col] as usize).checked_sub(3)?;

        if lump > 0 {
            return wad.lump(lump as usize).get(start..);
        }

        self.composite(wad, tex).get(start..)
    }

    /// The columns of a texture where patches overlap, built on first
    /// use (`R_GenerateComposite`).
    pub fn composite(&mut self, wad: &Wad, tex: i32) -> &[u8] {
        let texture = &mut self.textures[tex as usize];
        if texture.composite.is_none() {
            texture.composite = Some(generate_composite(texture, wad));
        }
        texture.composite.as_deref().unwrap()
    }
}

/// The loaded render data together with the WAD it came from, which
/// is what looking a picture up by name takes.
pub struct Pictures<'a> {
    pub wad: &'a Wad,
    pub data: &'a RenderData,
}

impl PictureLookup for Pictures<'_> {
    fn flat_count(&self) -> usize {
        self.data.numflats as usize
    }

    fn flat_num_for_name(&self, name: &LumpName) -> Result<i32, WadError> {
        let Some(lump) = self.wad.check_num_for_name(&lump_name_str(name)) else {
            return Err(bad(format!(
                "R_FlatNumForName: {} not found",
                lump_name_str(name)
            )));
        };
        // The original takes any lump, and then looks for its number
        // outside of the table of animated flats.
        let flat = lump as i32 - self.data.firstflat;
        if !(0..self.data.numflats).contains(&flat) || self.wad.lump_length(lump) < FLATSIZE {
            return Err(bad(format!(
                "R_FlatNumForName: {} is not a flat",
                lump_name_str(name)
            )));
        }
        Ok(flat)
    }

    fn texture_num_for_name(&self, name: &LumpName) -> Result<i32, WadError> {
        match self.data.check_texture_num_for_name(name) {
            -1 => Err(bad(format!(
                "R_TextureNumForName: {} not found",
                lump_name_str(name)
            ))),
            i => Ok(i),
        }
    }

    fn texture_heights(&self) -> Vec<Fixed> {
        self.data
            .textures
            .iter()
            .map(|texture| texture.heightfixed)
            .collect()
    }
}

/// Compares two names as `strncasecmp(a, b, 8)` does.
fn names_match(a: &LumpName, b: &LumpName) -> bool {
    for i in 0..8 {
        if !a[i].eq_ignore_ascii_case(&b[i]) {
            return false;
        }
        if a[i] == 0 {
            break;
        }
    }
    true
}

/// `R_InitTextures`: reads the texture definitions from `TEXTURE1` and,
/// if there is one, `TEXTURE2`, which name their patches through the
/// list in `PNAMES`.
fn init_textures(wad: &Wad) -> Result<Vec<Texture>, WadError> {
    // Load the patch names from pnames.lmp.
    let names = wad.lump_by_name("PNAMES")?;
    if names.len() < 4 {
        return Err(bad("PNAMES is cut short".to_string()));
    }
    let nummappatches = long(names, 0).max(0) as usize;
    if names.len() < 4 + nummappatches * 8 {
        return Err(bad("PNAMES is cut short".to_string()));
    }
    let patchlookup: Vec<Option<usize>> = (0..nummappatches)
        .map(|i| {
            let name = lump_name_from_bytes(&names[4 + i * 8..12 + i * 8]);
            wad.check_num_for_name(&lump_name_str(&name))
        })
        .collect();

    // Load the map texture definitions from textures.lmp.
    // The data is contained in one or two lumps,
    //  TEXTURE1 for shareware, plus TEXTURE2 for commercial.
    let mut lumps = vec![wad.lump_by_name("TEXTURE1")?];
    if wad.check_num_for_name("TEXTURE2").is_some() {
        lumps.push(wad.lump_by_name("TEXTURE2")?);
    }

    let mut textures = Vec::new();
    let mut allcolumns = 0;
    for maptex in lumps {
        if maptex.len() < 4 {
            return Err(bad("R_InitTextures: bad texture directory".to_string()));
        }
        let count = long(maptex, 0).max(0) as usize;
        if maptex.len() < 4 + count * 4 {
            return Err(bad("R_InitTextures: bad texture directory".to_string()));
        }

        for i in 0..count {
            let offset = long(maptex, 4 + i * 4);
            if offset < 0 || offset as usize + 22 > maptex.len() {
                return Err(bad("R_InitTextures: bad texture directory".to_string()));
            }
            // name, masked, width, height, an unused pointer, patch count
            let mtexture = &maptex[offset as usize..];
            let name = lump_name_keep(&mtexture[0..8]);
            let width = short(mtexture, 12);
            let height = short(mtexture, 14);
            let patchcount = short(mtexture, 20).max(0) as usize;
            if mtexture.len() < 22 + patchcount * 10 {
                return Err(bad("R_InitTextures: bad texture directory".to_string()));
            }

            // The original goes wrong in its own way on each of these.
            let refused = |why| {
                bad(format!(
                    "R_InitTextures: texture {} {why}",
                    lump_name_str(&lump_name_from_bytes(&name))
                ))
            };
            if width <= 0 || height <= 0 {
                return Err(refused(format!("is {width} by {height}")));
            }
            allcolumns += width as usize * patchcount.max(1);
            if allcolumns > MAXCOLUMNS {
                return Err(refused("is one too many".to_string()));
            }

            // origin x, origin y, patch, and two unused numbers
            let mut patches = Vec::with_capacity(patchcount);
            for mpatch in mtexture[22..22 + patchcount * 10].chunks_exact(10) {
                let number = short(mpatch, 4);
                let patch = patchlookup
                    .get(number as usize)
                    .copied()
                    .flatten()
                    .ok_or_else(|| {
                        bad(format!(
                            "R_InitTextures: Missing patch in texture {}",
                            lump_name_str(&name)
                        ))
                    })?;
                if !check_patch(wad.lump(patch)) {
                    let patch = lump_name_str(wad.lump_name(patch));
                    return Err(refused(format!("has a patch that is cut short: {patch}")));
                }
                patches.push(TexPatch {
                    originx: short(mpatch, 0) as i32,
                    originy: short(mpatch, 2) as i32,
                    patch,
                });
            }

            let mut j = 1;
            while j * 2 <= width as i32 {
                j <<= 1;
            }

            let columns = width as usize;
            textures.push(Texture {
                name,
                width,
                height,
                patches,
                columnlump: vec![0; columns],
                columnofs: vec![0; columns],
                composite: None,
                compositesize: 0,
                widthmask: j - 1,
                heightfixed: Fixed::from_int(height as i32),
            });
        }
    }

    // Precalculate whatever possible.
    for (i, texture) in textures.iter_mut().enumerate() {
        generate_lookup(texture, i, wad)?;
    }

    Ok(textures)
}

/// A texture name as `memcpy` leaves it: all eight bytes, whatever
/// follows a zero.
fn lump_name_keep(bytes: &[u8]) -> LumpName {
    let mut out = [0u8; 8];
    out.copy_from_slice(&bytes[..8]);
    out
}

/// `R_GenerateLookup`: works out, for each column of a texture, whether
/// it can be read straight from a patch or has to be composited.
fn generate_lookup(texture: &mut Texture, texnum: usize, wad: &Wad) -> Result<(), WadError> {
    let width = texture.width as i32;

    // Now count the number of columns
    //  that are covered by more than one patch.
    // Fill in the lump / offset, so columns
    //  with only a single patch are all done.
    let mut patchcount = vec![0u8; width as usize];

    for patch in &texture.patches {
        let realpatch = wad.lump(patch.patch);
        let x1 = patch.originx;
        let x2 = (x1 + patch_width(realpatch)).min(width);
        for x in x1.max(0)..x2 {
            let xi = x as usize;
            patchcount[xi] = patchcount[xi].wrapping_add(1);
            texture.columnlump[xi] = patch.patch as i16;
            texture.columnofs[xi] = (patch_columnofs(realpatch, x - x1) + 3) as u16;
        }
    }

    for x in 0..width as usize {
        if patchcount[x] == 0 {
            // The original prints this and leaves the rest of the
            // texture as it is.
            eprintln!(
                "R_GenerateLookup: column without a patch ({})",
                lump_name_str(&lump_name_from_bytes(&texture.name))
            );
            return Ok(());
        }

        if patchcount[x] > 1 {
            // Use the cached block.
            texture.columnlump[x] = -1;
            texture.columnofs[x] = texture.compositesize as u16;

            if texture.compositesize > 0x10000 - texture.height as i32 {
                return Err(bad(format!("R_GenerateLookup: texture {texnum} is >64k")));
            }
            texture.compositesize += texture.height as i32;
        }
    }

    Ok(())
}

/// `R_GenerateComposite`: using the texture definition, the composite
/// texture is created from the patches, and each column is cached.
fn generate_composite(texture: &Texture, wad: &Wad) -> Vec<u8> {
    // The original does not clear the block, so pixels that no patch
    // covers hold whatever was in memory. Here they are zero.
    let mut block = vec![0u8; texture.compositesize.max(0) as usize];
    let width = texture.width as i32;

    // Composite the columns together.
    for patch in &texture.patches {
        let realpatch = wad.lump(patch.patch);
        let x1 = patch.originx;
        let x2 = (x1 + patch_width(realpatch)).min(width);

        for x in x1.max(0)..x2 {
            let xi = x as usize;
            // Column does not have multiple patches?
            if texture.columnlump[xi] >= 0 {
                continue;
            }

            let patchcol = &realpatch[patch_columnofs(realpatch, x - x1) as usize..];
            draw_column_in_cache(
                patchcol,
                &mut block[texture.columnofs[xi] as usize..],
                patch.originy,
                texture.height as i32,
            );
        }
    }

    block
}

/// `R_DrawColumnInCache`: clips and draws a column from a patch into a
/// column of a composite.
///
/// A patch column is a list of posts, runs of pixels: the row the run
/// starts at, its length, a spare byte, the pixels, and another spare
/// byte. A starting row of 255 ends the list. (So does the end of the
/// lump here; the original goes on into the lump behind it.)
fn draw_column_in_cache(mut patch: &[u8], cache: &mut [u8], originy: i32, cacheheight: i32) {
    while let [topdelta, length, _, source @ ..] = patch {
        if *topdelta == 0xff {
            break;
        }
        let length = *length as usize;
        let source = &source[..length.min(source.len())];
        let mut count = source.len() as i32;
        let mut position = originy + *topdelta as i32;

        if position < 0 {
            count += position;
            position = 0;
        }

        if position + count > cacheheight {
            count = cacheheight - position;
        }

        if count > 0 {
            let (position, count) = (position as usize, count as usize);
            cache[position..position + count].copy_from_slice(&source[..count]);
        }

        patch = patch.get(length + 4..).unwrap_or(&[]);
    }
}
