//! The drawing of the menu, and of text in its letters.

use super::defs::{DETAIL, LOAD_END, MESSAGES, MOUSESENS, MUSIC_VOL, SCRNSIZE, SFX_VOL};
use super::{Menu, MenuId, HU_FONTSIZE, HU_FONTSTART, LINEHEIGHT};
use crate::play::GameMode;
use crate::render::SCREENWIDTH;
use crate::video::{draw_patch, Patch};
use crate::wad::{Wad, WadError};

const SKULLXOFF: i32 = -32;

static SKULLNAME: [&str; 2] = ["M_SKULL1", "M_SKULL2"];
static DETAILNAMES: [&str; 2] = ["M_GDHIGH", "M_GDLOW"];
static MSGNAMES: [&str; 2] = ["M_MSGOFF", "M_MSGON"];

/// The picture of a letter, or `None` for one that is drawn as a gap.
fn letter<'a>(wad: &'a Wad, c: u8) -> Result<Option<Patch<'a>>, WadError> {
    let c = c.to_ascii_uppercase() as i32 - HU_FONTSTART;
    if !(0..HU_FONTSIZE).contains(&c) {
        return Ok(None);
    }
    let name = format!("STCFN{:03}", c + HU_FONTSTART);
    Ok(Some(Patch(wad.lump_by_name(&name)?)))
}

/// `M_StringWidth`: find string width from hu_font chars
pub fn string_width(wad: &Wad, string: &str) -> Result<i32, WadError> {
    let mut w = 0;
    for &c in string.as_bytes() {
        w += match letter(wad, c)? {
            Some(patch) => patch.width(),
            None => 4,
        };
    }
    Ok(w)
}

/// The height of the font.
fn font_height(wad: &Wad) -> Result<i32, WadError> {
    Ok(Patch(wad.lump_by_name("STCFN033")?).height())
}

/// `M_StringHeight`: find string height from hu_font chars
pub fn string_height(wad: &Wad, string: &str) -> Result<i32, WadError> {
    let height = font_height(wad)?;
    Ok(height + height * string.bytes().filter(|&c| c == b'\n').count() as i32)
}

/// `M_WriteText`: write a string using the hu_font
pub fn write_text(
    wad: &Wad,
    screen: &mut [u8],
    x: i32,
    y: i32,
    string: &str,
) -> Result<(), WadError> {
    let mut cx = x;
    let mut cy = y;

    for &c in string.as_bytes() {
        if c == b'\n' {
            cx = x;
            cy += 12;
            continue;
        }

        let Some(patch) = letter(wad, c)? else {
            cx += 4;
            continue;
        };

        let w = patch.width();
        if cx + w > SCREENWIDTH as i32 {
            break;
        }
        draw_patch(screen, cx, cy, patch);
        cx += w;
    }
    Ok(())
}

fn draw_named(wad: &Wad, screen: &mut [u8], x: i32, y: i32, name: &str) -> Result<(), WadError> {
    draw_patch(screen, x, y, Patch(wad.lump_by_name(name)?));
    Ok(())
}

/// `M_DrawSaveLoadBorder`: draw border for the savegame description
fn draw_save_load_border(wad: &Wad, screen: &mut [u8], mut x: i32, y: i32) -> Result<(), WadError> {
    draw_named(wad, screen, x - 8, y + 7, "M_LSLEFT")?;

    for _ in 0..24 {
        draw_named(wad, screen, x, y + 7, "M_LSCNTR")?;
        x += 8;
    }

    draw_named(wad, screen, x, y + 7, "M_LSRGHT")
}

/// `M_DrawThermo`
fn draw_thermo(
    wad: &Wad,
    screen: &mut [u8],
    x: i32,
    y: i32,
    therm_width: i32,
    therm_dot: i32,
) -> Result<(), WadError> {
    let mut xx = x;
    draw_named(wad, screen, xx, y, "M_THERML")?;
    xx += 8;
    for _ in 0..therm_width {
        draw_named(wad, screen, xx, y, "M_THERMM")?;
        xx += 8;
    }
    draw_named(wad, screen, xx, y, "M_THERMR")?;

    draw_named(wad, screen, (x + 8) + therm_dot * 8, y, "M_THERMO")
}

impl Menu {
    /// `M_DrawLoad`
    fn draw_load(&self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        draw_named(wad, screen, 72, 28, "M_LOADG")?;
        self.draw_slots(wad, screen)
    }

    fn draw_slots(&self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        let load = &self.defs[MenuId::Load as usize];
        for i in 0..LOAD_END {
            let y = load.y + LINEHEIGHT * i as i32;
            draw_save_load_border(wad, screen, load.x, y)?;
            write_text(wad, screen, load.x, y, &self.savegamestrings[i])?;
        }
        Ok(())
    }

    /// `M_DrawSave`
    fn draw_save(&self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        draw_named(wad, screen, 72, 28, "M_SAVEG")?;
        self.draw_slots(wad, screen)?;

        if self.save_string_enter {
            let load = &self.defs[MenuId::Load as usize];
            let i = string_width(wad, &self.savegamestrings[self.save_slot])?;
            let y = load.y + LINEHEIGHT * self.save_slot as i32;
            write_text(wad, screen, load.x + i, y, "_")?;
        }
        Ok(())
    }

    /// `M_DrawReadThis1`: had a "quick hack to fix romero bug"
    fn draw_read_this1(&mut self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        self.inhelpscreens = true;
        let name = match self.mode {
            GameMode::Commercial => "HELP",
            _ => "HELP1",
        };
        draw_named(wad, screen, 0, 0, name)
    }

    /// `M_DrawReadThis2`: read This Menus - optional second page.
    fn draw_read_this2(&mut self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        self.inhelpscreens = true;
        let name = match self.mode {
            // This hack keeps us from having to change menus.
            GameMode::Retail | GameMode::Commercial => "CREDIT",
            GameMode::Shareware | GameMode::Registered => "HELP2",
        };
        draw_named(wad, screen, 0, 0, name)
    }

    /// `M_DrawSound`: change Sfx & Music volumes
    fn draw_sound(&self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        draw_named(wad, screen, 60, 38, "M_SVOL")?;

        let sound = &self.defs[MenuId::Sound as usize];
        let (x, y) = (sound.x, sound.y);
        draw_thermo(
            wad,
            screen,
            x,
            y + LINEHEIGHT * (SFX_VOL + 1),
            16,
            self.sfx_volume,
        )?;

        draw_thermo(
            wad,
            screen,
            x,
            y + LINEHEIGHT * (MUSIC_VOL + 1),
            16,
            self.music_volume,
        )
    }

    /// `M_DrawOptions`
    fn draw_options(&self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        let options = &self.defs[MenuId::Options as usize];
        let (x, y) = (options.x, options.y);
        draw_named(wad, screen, 108, y - 22, "M_OPTTTL")?;

        let detail = DETAILNAMES[self.detail_level as usize];
        draw_named(wad, screen, x + 175, y + LINEHEIGHT * DETAIL, detail)?;

        let messages = MSGNAMES[self.show_messages as usize];
        draw_named(wad, screen, x + 120, y + LINEHEIGHT * MESSAGES, messages)?;

        let sensitivity = self.mouse_sensitivity;
        draw_thermo(
            wad,
            screen,
            x,
            y + LINEHEIGHT * (MOUSESENS + 1),
            10,
            sensitivity,
        )?;

        draw_thermo(
            wad,
            screen,
            x,
            y + LINEHEIGHT * (SCRNSIZE + 1),
            9,
            self.screen_size,
        )?;
        self.draw_smooth_motion(wad, screen)
    }

    /// `M_Drawer`: called after the view has been rendered, but before
    /// it has been blitted.
    pub fn drawer(&mut self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        self.inhelpscreens = false;

        // The widths of the letters are kept for the typing of a
        // description.
        if self.font_widths.is_none() {
            self.font_widths = Some(FontWidths::new(wad)?);
        }

        // Horiz. & Vertically center string and print it.
        if self.message_to_print {
            let mut y = 100 - string_height(wad, &self.message_string)? / 2;
            let height = font_height(wad)?;
            for line in self.message_string.split('\n') {
                // A line is cut to what fits the original's 80 bytes.
                let line = &line[..line.len().min(79)];
                let x = 160 - string_width(wad, line)? / 2;
                write_text(wad, screen, x, y, line)?;
                y += height;
            }
            return Ok(());
        }

        if !self.active {
            return Ok(());
        }

        // call Draw routine
        match self.current {
            MenuId::Main => {
                draw_named(wad, screen, 94, 2, "M_DOOM")?;
                self.draw_multiplayer_item(wad, screen)?;
            }
            MenuId::Episode => draw_named(wad, screen, 54, 38, "M_EPISOD")?,
            MenuId::NewGame => {
                draw_named(wad, screen, 96, 14, "M_NEWG")?;
                draw_named(wad, screen, 54, 38, "M_SKILL")?;
            }
            MenuId::Options => self.draw_options(wad, screen)?,
            MenuId::Read1 => self.draw_read_this1(wad, screen)?,
            MenuId::Read2 => self.draw_read_this2(wad, screen)?,
            MenuId::Sound => self.draw_sound(wad, screen)?,
            MenuId::Load => self.draw_load(wad, screen)?,
            MenuId::Save => self.draw_save(wad, screen)?,
            MenuId::Multiplayer | MenuId::Host | MenuId::Join | MenuId::Waiting => {
                self.draw_multiplayer(wad, screen)?;
            }
        }

        // DRAW MENU
        let def = self.def();
        let x = def.x;
        let mut y = def.y;

        for item in &def.items {
            if !item.name.is_empty() {
                draw_named(wad, screen, x, y, item.name)?;
            }
            y += LINEHEIGHT;
        }

        // DRAW SKULL
        draw_named(
            wad,
            screen,
            x + SKULLXOFF,
            def.y - 5 + self.item_on as i32 * LINEHEIGHT,
            SKULLNAME[self.which_skull],
        )
    }
}

/// The widths of the letters of the font.
#[derive(Clone, Debug)]
pub(super) struct FontWidths([i32; HU_FONTSIZE as usize]);

impl FontWidths {
    pub(super) fn new(wad: &Wad) -> Result<FontWidths, WadError> {
        let mut widths = [0; HU_FONTSIZE as usize];
        for (i, width) in widths.iter_mut().enumerate() {
            let name = format!("STCFN{:03}", i as i32 + HU_FONTSTART);
            *width = Patch(wad.lump_by_name(&name)?).width();
        }
        Ok(FontWidths(widths))
    }

    pub(super) fn width(&self, c: u8) -> i32 {
        let c = c.to_ascii_uppercase() as i32 - HU_FONTSTART;
        if (0..HU_FONTSIZE).contains(&c) {
            self.0[c as usize]
        } else {
            4
        }
    }
}
