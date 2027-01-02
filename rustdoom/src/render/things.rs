//! Things and the player's weapon, after `r_things.c`: refresh of
//! things, i.e. objects represented by sprites.
//!
//! Sprite rotation 0 is facing the viewer, rotation 1 is one angle turn
//! CLOCKWISE around the axis. This is not the same as the angle, which
//! increases counter clockwise (protractor). There was a lot of stuff
//! grabbed wrong, so the original changed it...
//!
//! The renderer does not know the play simulation: what is to be drawn
//! is handed to it as a `Scene`.

use super::{
    point_on_line_side, ClipRef, ColFunc, Cx, Renderer, LIGHTLEVELS, LIGHTSCALESHIFT,
    LIGHTSEGSHIFT, MAXLIGHTSCALE, SCREENWIDTH, SIL_BOTTOM, SIL_TOP,
};
use crate::angle::{Angle, ANG45};
use crate::fixed::{Fixed, FRACBITS, FRACUNIT};
use crate::info::{FF_FRAMEMASK, FF_FULLBRIGHT, MF_SHADOW, MF_TRANSLATION, MF_TRANSSHIFT};
use crate::rdata::RenderData;
use crate::wad::{Wad, WadError};

const MINZ: Fixed = Fixed(FRACUNIT.0 * 4);
const BASEYCENTER: i32 = 100;

/// A thing as the renderer needs it.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct ThingView {
    pub x: Fixed,
    pub y: Fixed,
    pub z: Fixed,
    pub angle: Angle,
    /// Which sprite, as an index into the names given to the renderer.
    pub sprite: usize,
    /// Which frame of it, with `FF_FULLBRIGHT` perhaps.
    pub frame: i32,
    /// The thing's flags, for `MF_SHADOW` and the colors of a player.
    pub flags: i32,
}

/// An overlay of the player: the weapon or its flash.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct WeaponView {
    pub sprite: usize,
    pub frame: i32,
    pub sx: Fixed,
    pub sy: Fixed,
}

/// What there is to draw in a map besides the map, and where the parts
/// of the map are that move.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Scene {
    /// For each sector, the things in it, in the order of its list.
    pub things: Vec<Vec<ThingView>>,
    /// The weapon in the player's hand and its flash.
    pub weapon: Vec<WeaponView>,
    /// How light the sector is that the player stands in.
    pub weapon_light: i32,
    /// The player is hard to see (`pw_invisibility`), and so is the
    /// weapon.
    pub weapon_shadow: bool,
    /// For each sector, the heights its floor and its ceiling are drawn
    /// at, for a frame between two tics. Empty when they are drawn
    /// where the level has them.
    pub heights: Vec<(Fixed, Fixed)>,
    /// For each side, how far its textures are moved along the wall: the
    /// same for walls that scroll.
    pub offsets: Vec<Fixed>,
}

/// One frame of a sprite (`spriteframe_t`): a patch for each of eight
/// directions it can be seen from.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub(super) struct SpriteFrame {
    /// If false use 0 for any position. Note: as eight entries are
    /// available, we might as well insert the same name eight times.
    rotate: Option<bool>,
    /// Lump to use for view angles 0-7, counted from the first sprite.
    lump: [i32; 8],
    /// Flip bit (1 = flip) to use for view angles 0-7.
    flip: [bool; 8],
}

const NO_FRAME: SpriteFrame = SpriteFrame {
    rotate: None,
    lump: [-1; 8],
    flip: [false; 8],
};

/// A sprite that is in view (`vissprite_t`).
#[derive(Copy, Clone, Debug)]
pub(super) struct VisSprite {
    x1: i32,
    x2: i32,
    // for line side calculation
    gx: Fixed,
    gy: Fixed,
    // global bottom / top for silhouette clipping
    gz: Fixed,
    gzt: Fixed,
    // horizontal position of x1
    startfrac: Fixed,
    scale: Fixed,
    // negative if flipped
    xiscale: Fixed,
    texturemid: Fixed,
    patch: i32,
    // for color translation and shadow draw,
    //  maxbright frames as well
    /// `None` draws the shadow of it.
    colormap: Option<usize>,
    mobjflags: i32,
}

/// The name of a frame or rotation in the error messages.
fn letter(base: u8, index: usize) -> char {
    (base + index as u8) as char
}

/// `R_InstallSpriteLump`: local function for `R_InitSprites`.
fn install_sprite_lump(
    frames: &mut Vec<SpriteFrame>,
    name: &str,
    lump: i32,
    frame: usize,
    rotation: usize,
    flipped: bool,
) -> Result<(), WadError> {
    if frame >= 29 || rotation > 8 {
        return Err(WadError::BadLump(format!(
            "R_InstallSpriteLump: Bad frame characters in lump {lump}"
        )));
    }

    if frames.len() <= frame {
        frames.resize(frame + 1, NO_FRAME);
    }
    let temp = &mut frames[frame];

    if rotation == 0 {
        // the lump should be used for all rotations
        if temp.rotate == Some(false) {
            return Err(WadError::BadLump(format!(
                "R_InitSprites: Sprite {name} frame {} has multip rot=0 lump",
                letter(b'A', frame)
            )));
        }

        if temp.rotate == Some(true) {
            return Err(WadError::BadLump(format!(
                "R_InitSprites: Sprite {name} frame {} has rotations and a rot=0 lump",
                letter(b'A', frame)
            )));
        }

        temp.rotate = Some(false);
        temp.lump = [lump; 8];
        temp.flip = [flipped; 8];
        return Ok(());
    }

    // the lump is only used for one rotation
    if temp.rotate == Some(false) {
        return Err(WadError::BadLump(format!(
            "R_InitSprites: Sprite {name} frame {} has rotations and a rot=0 lump",
            letter(b'A', frame)
        )));
    }

    temp.rotate = Some(true);

    // make 0 based
    let rotation = rotation - 1;
    if temp.lump[rotation] != -1 {
        return Err(WadError::BadLump(format!(
            "R_InitSprites: Sprite {name} : {} : {} has two lumps mapped to it",
            letter(b'A', frame),
            letter(b'1', rotation)
        )));
    }

    temp.lump[rotation] = lump;
    temp.flip[rotation] = flipped;
    Ok(())
}

/// `R_InitSpriteDefs`: pass a null terminated list of sprite names
/// (4 chars exactly) to be used. Builds the sprite rotation matrixes to
/// account for horizontally flipped sprites. Will report an error if
/// the lumps are inconsistant. Only called at startup.
///
/// Sprite lump names are 4 characters for the actor, a letter for the
/// frame, and a number for the rotation. A sprite that is flippable
/// will have an additional letter/number appended. The rotation
/// character can be 0 to signify no rotations.
///
/// A sprite replaced by a later file is found only where it stands in
/// the first one, as in the unmodified game.
pub(super) fn init_sprite_defs(
    wad: &Wad,
    data: &RenderData,
    names: &[&str],
) -> Result<Vec<Vec<SpriteFrame>>, WadError> {
    let mut sprites = Vec::with_capacity(names.len());

    // scan all the lump names for each of the names,
    //  noting the highest frame letter.
    // Just compare 4 characters as ints
    for name in names {
        let mut frames: Vec<SpriteFrame> = Vec::new();

        // scan the lumps,
        //  filling in the frames for whatever is found
        for l in data.firstspritelump..=data.lastspritelump {
            let lump = wad.lump_name(l as usize);
            if &lump[..4] != name.as_bytes() {
                continue;
            }

            let frame = lump[4].wrapping_sub(b'A') as usize;
            let rotation = lump[5].wrapping_sub(b'0') as usize;
            let relative = l - data.firstspritelump;
            install_sprite_lump(&mut frames, name, relative, frame, rotation, false)?;

            if lump[6] != 0 {
                let frame = lump[6].wrapping_sub(b'A') as usize;
                let rotation = lump[7].wrapping_sub(b'0') as usize;
                install_sprite_lump(&mut frames, name, relative, frame, rotation, true)?;
            }
        }

        // check the frames that were found for completeness
        for (index, frame) in frames.iter().enumerate() {
            match frame.rotate {
                // no rotations were found for that frame at all
                None => {
                    return Err(WadError::BadLump(format!(
                        "R_InitSprites: No patches found for {name} frame {}",
                        letter(b'A', index)
                    )))
                }
                // only the first rotation is needed
                Some(false) => {}
                // must have all 8 frames
                Some(true) => {
                    if frame.lump.contains(&-1) {
                        return Err(WadError::BadLump(format!(
                            "R_InitSprites: Sprite {name} frame {} is missing rotations",
                            letter(b'A', index)
                        )));
                    }
                }
            }
        }

        sprites.push(frames);
    }

    Ok(sprites)
}

/// `R_InitTranslationTables`: creates the translation tables to map
/// the green color ramp to gray, brown, red. Assumes a given structure
/// of the PLAYPAL. Could be read from a lump instead.
pub(super) fn init_translation_tables() -> Vec<u8> {
    let mut tables = vec![0u8; 256 * 3];

    // translate just the 16 green colors
    for i in 0..256 {
        if (0x70..=0x7f).contains(&i) {
            // map green ramp to gray, brown, red
            tables[i] = 0x60 + (i & 0xf) as u8;
            tables[i + 256] = 0x40 + (i & 0xf) as u8;
            tables[i + 512] = 0x20 + (i & 0xf) as u8;
        } else {
            // Keep all other colors as is.
            tables[i] = i as u8;
            tables[i + 256] = i as u8;
            tables[i + 512] = i as u8;
        }
    }
    tables
}

impl Renderer {
    /// The row of `scalelight` for a sector this light.
    fn sprite_lights(&self, lightlevel: i32) -> usize {
        let lightnum = (lightlevel >> LIGHTSEGSHIFT) + self.extralight;
        lightnum.clamp(0, LIGHTLEVELS as i32 - 1) as usize
    }

    /// The frame of a sprite, if the WAD has it.
    fn sprite_frame(&self, sprite: usize, frame: i32) -> Option<SpriteFrame> {
        self.sprites
            .get(sprite)?
            .get((frame & FF_FRAMEMASK) as usize)
            .copied()
    }

    /// `R_DrawVisSprite`: mfloorclip and mceilingclip should also be
    /// set.
    fn draw_vis_sprite(&mut self, cx: &mut Cx, vis: &VisSprite) {
        let patch = cx.wad.lump((vis.patch + cx.data.firstspritelump) as usize);
        let width = i16::from_le_bytes([patch[0], patch[1]]) as i32;

        match vis.colormap {
            None => {
                // NULL colormap = shadow draw
                self.colfunc = ColFunc::Fuzz;
            }
            Some(colormap) => {
                self.dc_colormap = colormap;
                if vis.mobjflags & MF_TRANSLATION != 0 {
                    let table = (vis.mobjflags & MF_TRANSLATION) >> (MF_TRANSSHIFT - 8);
                    self.colfunc = ColFunc::Translated(table as usize - 256);
                }
            }
        }

        self.dc_iscale = Fixed(vis.xiscale.0.wrapping_abs() >> self.detailshift);
        self.dc_texturemid = vis.texturemid;
        let mut frac = vis.startfrac;
        self.spryscale = vis.scale;
        self.sprtopscreen = self.centeryfrac - self.dc_texturemid.mul(self.spryscale);

        for x in vis.x1..=vis.x2 {
            self.dc_x = x;
            let texturecolumn = frac.0 >> FRACBITS;

            // The original stops the game on a column outside the
            // patch; here it is left out.
            if (0..width).contains(&texturecolumn) {
                let at = 8 + 4 * texturecolumn as usize;
                let offset = patch
                    .get(at..at + 4)
                    .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
                if let Some(column) = offset.and_then(|offset| patch.get(offset..)) {
                    self.draw_masked_column(cx.screen, column);
                }
            }
            frac += vis.xiscale;
        }

        self.colfunc = ColFunc::Base;
    }

    /// `R_ProjectSprite`: generates a vissprite for a thing if it
    /// might be visible.
    fn project_sprite(&mut self, cx: &Cx, thing: &ThingView, spritelights: usize) {
        // transform the origin point
        let tr_x = thing.x - self.viewx;
        let tr_y = thing.y - self.viewy;

        let gxt = tr_x.mul(self.viewcos);
        let gyt = -tr_y.mul(self.viewsin);

        let tz = gxt - gyt;

        // thing is behind view plane?
        if tz < MINZ {
            return;
        }

        let xscale = self.projection.div(tz);

        let gxt = -tr_x.mul(self.viewsin);
        let gyt = tr_y.mul(self.viewcos);
        let mut tx = -(gyt + gxt);

        // too far off the side?
        if tx.0.wrapping_abs() > tz.0.wrapping_shl(2) {
            return;
        }

        // decide which patch to use for sprite relative to player
        let Some(sprframe) = self.sprite_frame(thing.sprite, thing.frame) else {
            return;
        };

        let rot = if sprframe.rotate == Some(true) {
            // choose a different rotation based on player view
            let ang = self.point_to_angle(thing.x, thing.y);
            ((ang - thing.angle + Angle((ANG45.0 / 2).wrapping_mul(9))).0 >> 29) as usize
        } else {
            // use single rotation for all views
            0
        };
        let lump = sprframe.lump[rot];
        let flip = sprframe.flip[rot];
        let width = cx.data.spritewidth[lump as usize];

        // calculate edges of the shape
        tx -= cx.data.spriteoffset[lump as usize];
        let x1 = (self.centerxfrac + tx.mul(xscale)).0 >> FRACBITS;

        // off the right side?
        if x1 > self.viewwidth {
            return;
        }

        tx += width;
        let x2 = ((self.centerxfrac + tx.mul(xscale)).0 >> FRACBITS) - 1;

        // off the left side
        if x2 < 0 {
            return;
        }

        // store information in a vissprite
        let gzt = thing.z + cx.data.spritetopoffset[lump as usize];
        let iscale = FRACUNIT.div(xscale);

        let mut vis = VisSprite {
            mobjflags: thing.flags,
            scale: Fixed(xscale.0.wrapping_shl(self.detailshift)),
            gx: thing.x,
            gy: thing.y,
            gz: thing.z,
            gzt,
            texturemid: gzt - self.viewz,
            x1: x1.max(0),
            x2: if x2 >= self.viewwidth {
                self.viewwidth - 1
            } else {
                x2
            },
            startfrac: if flip { width - Fixed(1) } else { Fixed::ZERO },
            xiscale: if flip { -iscale } else { iscale },
            patch: lump,
            colormap: None,
        };

        if vis.x1 > x1 {
            vis.startfrac += Fixed(vis.xiscale.0.wrapping_mul(vis.x1 - x1));
        }

        // get light level
        vis.colormap = if thing.flags & MF_SHADOW != 0 {
            // shadow draw
            None
        } else if let Some(fixed) = self.fixedcolormap {
            // fixed map
            Some(fixed)
        } else if thing.frame & FF_FULLBRIGHT != 0 {
            // full bright
            Some(0)
        } else {
            // diminished light
            let index = (xscale.0 >> (LIGHTSCALESHIFT - self.detailshift)) as usize;
            Some(self.scalelight[spritelights][index.min(MAXLIGHTSCALE - 1)])
        };

        self.vissprites.push(vis);
    }

    /// `R_AddSprites`: during BSP traversal, this adds sprites by
    /// sector.
    pub(super) fn add_sprites(&mut self, cx: &Cx, sec: usize) {
        // BSP is traversed by subsector. A sector might have been
        // split into several subsectors during BSP building. Thus we
        // check whether its already added.
        if self.spritesectors.len() <= sec {
            self.spritesectors.resize(sec + 1, 0);
        }
        if self.spritesectors[sec] == self.framecount {
            return;
        }

        // Well, now it will be done.
        self.spritesectors[sec] = self.framecount;

        let spritelights = self.sprite_lights(cx.level.sectors[sec].lightlevel as i32);

        // Handle all things in sector.
        if let Some(things) = cx.scene.things.get(sec) {
            for thing in things {
                self.project_sprite(cx, thing, spritelights);
            }
        }
    }

    /// `R_DrawPSprite`
    fn draw_psprite(&mut self, cx: &mut Cx, psp: &WeaponView, spritelights: usize) {
        // decide which patch to use
        let Some(sprframe) = self.sprite_frame(psp.sprite, psp.frame) else {
            return;
        };

        let lump = sprframe.lump[0];
        let flip = sprframe.flip[0];
        let width = cx.data.spritewidth[lump as usize];

        // calculate edges of the shape
        let mut tx = psp.sx - Fixed::from_int(160);

        tx -= cx.data.spriteoffset[lump as usize];
        let x1 = (self.centerxfrac + tx.mul(self.pspritescale)).0 >> FRACBITS;

        // off the right side
        if x1 > self.viewwidth {
            return;
        }

        tx += width;
        let x2 = ((self.centerxfrac + tx.mul(self.pspritescale)).0 >> FRACBITS) - 1;

        // off the left side
        if x2 < 0 {
            return;
        }

        // store information in a vissprite
        let mut vis = VisSprite {
            mobjflags: 0,
            texturemid: Fixed::from_int(BASEYCENTER) + Fixed(FRACUNIT.0 / 2)
                - (psp.sy - cx.data.spritetopoffset[lump as usize]),
            x1: x1.max(0),
            x2: if x2 >= self.viewwidth {
                self.viewwidth - 1
            } else {
                x2
            },
            scale: Fixed(self.pspritescale.0.wrapping_shl(self.detailshift)),
            xiscale: if flip {
                -self.pspriteiscale
            } else {
                self.pspriteiscale
            },
            startfrac: if flip { width - Fixed(1) } else { Fixed::ZERO },
            patch: lump,
            gx: Fixed::ZERO,
            gy: Fixed::ZERO,
            gz: Fixed::ZERO,
            gzt: Fixed::ZERO,
            colormap: None,
        };

        if vis.x1 > x1 {
            vis.startfrac += Fixed(vis.xiscale.0.wrapping_mul(vis.x1 - x1));
        }

        vis.colormap = if cx.scene.weapon_shadow {
            // shadow draw
            None
        } else if let Some(fixed) = self.fixedcolormap {
            // fixed color
            Some(fixed)
        } else if psp.frame & FF_FULLBRIGHT != 0 {
            // full bright
            Some(0)
        } else {
            // local light
            Some(self.scalelight[spritelights][MAXLIGHTSCALE - 1])
        };

        self.draw_vis_sprite(cx, &vis);
    }

    /// `R_DrawPlayerSprites`
    fn draw_player_sprites(&mut self, cx: &mut Cx) {
        // get light level
        let spritelights = self.sprite_lights(cx.scene.weapon_light);

        // clip to screen bounds
        self.mfloorclip = ClipRef::ScreenHeight;
        self.mceilingclip = ClipRef::NegOne;

        // add all active psprites
        let scene = cx.scene;
        for psp in &scene.weapon {
            self.draw_psprite(cx, psp, spritelights);
        }
    }

    /// The lump of a sprite's frame seen from the front, counted from
    /// the first sprite, and whether it is flipped: what the finale
    /// draws its cast with.
    pub fn sprite_lump(&self, sprite: usize, frame: i32) -> Option<(i32, bool)> {
        let frame = self
            .sprites
            .get(sprite)?
            .get((frame & FF_FRAMEMASK) as usize)?;
        if frame.lump[0] < 0 {
            return None;
        }
        Some((frame.lump[0], frame.flip[0]))
    }

    /// `R_DrawSprite`
    fn draw_sprite(&mut self, cx: &mut Cx, spr: &VisSprite) {
        let columns = spr.x1.max(0) as usize..=(spr.x2.max(-1) as usize).min(SCREENWIDTH - 1);
        for x in columns.clone() {
            self.sprclipbot[x] = -2;
            self.sprcliptop[x] = -2;
        }

        // Scan drawsegs from end to start for obscuring segs. The
        // first drawseg that has a greater scale is the clip seg.
        for i in (0..self.drawsegs.len()).rev() {
            let ds = self.drawsegs[i];

            // determine if the drawseg obscures the sprite
            if ds.x1 > spr.x2
                || ds.x2 < spr.x1
                || (ds.silhouette == 0 && ds.maskedtexturecol.is_none())
            {
                // does not cover sprite
                continue;
            }

            let r1 = ds.x1.max(spr.x1);
            let r2 = ds.x2.min(spr.x2);

            let (lowscale, scale) = if ds.scale1 > ds.scale2 {
                (ds.scale2, ds.scale1)
            } else {
                (ds.scale1, ds.scale2)
            };

            if scale < spr.scale || (lowscale < spr.scale && !self.behind_seg(cx, spr, ds.curline))
            {
                // masked mid texture?
                if ds.maskedtexturecol.is_some() {
                    self.render_masked_seg_range(cx, ds, r1, r2);
                }
                // seg is behind sprite
                continue;
            }

            // clip this piece of the sprite
            let mut silhouette = ds.silhouette;

            if spr.gz >= ds.bsilheight {
                silhouette &= !SIL_BOTTOM;
            }

            if spr.gzt <= ds.tsilheight {
                silhouette &= !SIL_TOP;
            }

            for x in r1..=r2 {
                let at = x as usize;
                if silhouette & SIL_BOTTOM != 0 && self.sprclipbot[at] == -2 {
                    self.sprclipbot[at] = self.clip_at(ds.sprbottomclip, x) as i16;
                }
                if silhouette & SIL_TOP != 0 && self.sprcliptop[at] == -2 {
                    self.sprcliptop[at] = self.clip_at(ds.sprtopclip, x) as i16;
                }
            }
        }

        // all clipping has been performed, so draw the sprite

        // check for unclipped columns
        for x in columns {
            if self.sprclipbot[x] == -2 {
                self.sprclipbot[x] = self.viewheight as i16;
            }

            if self.sprcliptop[x] == -2 {
                self.sprcliptop[x] = -1;
            }
        }

        self.mfloorclip = ClipRef::SpriteBottom;
        self.mceilingclip = ClipRef::SpriteTop;
        self.draw_vis_sprite(cx, spr);
    }

    /// Whether the sprite is on the back side of a wall
    /// (`R_PointOnSegSide`).
    fn behind_seg(&self, cx: &Cx, spr: &VisSprite, line: usize) -> bool {
        let seg = &cx.level.segs[line];
        let v1 = cx.level.vertexes[seg.v1];
        let v2 = cx.level.vertexes[seg.v2];
        point_on_line_side(spr.gx, spr.gy, v1.x, v1.y, v2.x - v1.x, v2.y - v1.y) != 0
    }

    /// `R_DrawMasked`: draws the things back to front, then what is
    /// left of the see-through walls, then the player's weapon.
    pub(super) fn draw_masked(&mut self, cx: &mut Cx) {
        // `R_SortVisSprites`: the original picks the smallest scale
        // again and again, the first of equals first.
        let mut sorted = std::mem::take(&mut self.vissprites);
        sorted.sort_by_key(|spr| spr.scale);

        // draw all vissprites back to front
        for spr in &sorted {
            self.draw_sprite(cx, spr);
        }
        self.vissprites = sorted;

        // render any remaining masked mid textures
        for i in (0..self.drawsegs.len()).rev() {
            let ds = self.drawsegs[i];
            if ds.maskedtexturecol.is_some() {
                self.render_masked_seg_range(cx, ds, ds.x1, ds.x2);
            }
        }

        // draw the psprites on top of everything
        //  but does not draw on side views
        self.draw_player_sprites(cx);
    }
}
