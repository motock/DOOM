//! Heads-up displays, after `hu_stuff.c` and `hu_lib.c`: the line of
//! message at the top of the screen, the name of the level on the
//! map, and the line of chat in a network game.

use crate::game::{Event, Game, KEY_RALT, KEY_RSHIFT};
use crate::info::{SFX_RADIO, SFX_TINK};
use crate::play::player::MAXPLAYERS;
use crate::play::{GameMode, World};
use crate::render::SCREENWIDTH;
use crate::video::{draw_patch, Patch};
use crate::wad::{Wad, WadError};

/// The words, which the build takes from the C game's `d_englsh.h`.
mod text {
    include!(concat!(env!("OUT_DIR"), "/hu_text.rs"));
}
use text::*;

const TICRATE: i32 = 35;

//
// Globally visible constants.
//
/// the first font characters
const HU_FONTSTART: u8 = b'!';
/// the last font characters
const HU_FONTEND: u8 = b'_';

const HU_BROADCAST: u8 = 5;

const KEY_ENTER: usize = 13;
const KEY_ESCAPE: usize = 27;
const KEY_BACKSPACE: usize = 127;
const KEY_LALT: usize = KEY_RALT;

const HU_MSGREFRESH: usize = KEY_ENTER;
const HU_MSGX: i32 = 0;
const HU_MSGY: i32 = 0;
/// in lines
const HU_MSGHEIGHT: i32 = 1;

const HU_MSGTIMEOUT: i32 = 4 * TICRATE;

const HU_MAXLINELENGTH: usize = 80;

const HU_TITLEX: i32 = 0;
const HU_INPUTTOGGLE: usize = b't' as usize;
const HU_INPUTX: i32 = HU_MSGX;

const QUEUESIZE: usize = 128;

/// The keys that start a line of chat to one player: green, indigo,
/// brown, red.
const DESTINATION_KEYS: [usize; MAXPLAYERS] =
    [b'g' as usize, b'i' as usize, b'b' as usize, b'r' as usize];

//
// Builtin map names.
// The actual names can be found in DStrings.h.
//

/// DOOM shareware/registered/retail (Ultimate) names.
const MAPNAMES: [&str; 36] = [
    HUSTR_E1M1, HUSTR_E1M2, HUSTR_E1M3, HUSTR_E1M4, HUSTR_E1M5, HUSTR_E1M6, HUSTR_E1M7, HUSTR_E1M8,
    HUSTR_E1M9, HUSTR_E2M1, HUSTR_E2M2, HUSTR_E2M3, HUSTR_E2M4, HUSTR_E2M5, HUSTR_E2M6, HUSTR_E2M7,
    HUSTR_E2M8, HUSTR_E2M9, HUSTR_E3M1, HUSTR_E3M2, HUSTR_E3M3, HUSTR_E3M4, HUSTR_E3M5, HUSTR_E3M6,
    HUSTR_E3M7, HUSTR_E3M8, HUSTR_E3M9, HUSTR_E4M1, HUSTR_E4M2, HUSTR_E4M3, HUSTR_E4M4, HUSTR_E4M5,
    HUSTR_E4M6, HUSTR_E4M7, HUSTR_E4M8, HUSTR_E4M9,
];

/// DOOM 2 map names.
const MAPNAMES2: [&str; 32] = [
    HUSTR_1, HUSTR_2, HUSTR_3, HUSTR_4, HUSTR_5, HUSTR_6, HUSTR_7, HUSTR_8, HUSTR_9, HUSTR_10,
    HUSTR_11, HUSTR_12, HUSTR_13, HUSTR_14, HUSTR_15, HUSTR_16, HUSTR_17, HUSTR_18, HUSTR_19,
    HUSTR_20, HUSTR_21, HUSTR_22, HUSTR_23, HUSTR_24, HUSTR_25, HUSTR_26, HUSTR_27, HUSTR_28,
    HUSTR_29, HUSTR_30, HUSTR_31, HUSTR_32,
];

pub const CHAT_MACROS: [&str; 10] = [
    HUSTR_CHATMACRO0,
    HUSTR_CHATMACRO1,
    HUSTR_CHATMACRO2,
    HUSTR_CHATMACRO3,
    HUSTR_CHATMACRO4,
    HUSTR_CHATMACRO5,
    HUSTR_CHATMACRO6,
    HUSTR_CHATMACRO7,
    HUSTR_CHATMACRO8,
    HUSTR_CHATMACRO9,
];

const PLAYER_NAMES: [&str; 4] = [
    HUSTR_PLRGREEN,
    HUSTR_PLRINDIGO,
    HUSTR_PLRBROWN,
    HUSTR_PLRRED,
];

/// `french_shiftxform`: what a key gives with shift held. Letters
/// come out as capitals, which is all the font has.
///
/// The original has an English table too and means to choose by the
/// language, but its test (`if (french)`) is of a constant that is
/// never zero, so the French table and `ForeignTranslation` below are
/// what linuxdoom-1.10 always uses. The same is done here.
fn shiftxform(c: u8) -> u8 {
    match c {
        b'\'' => b'"',
        b',' => b'?',
        b'-' => b'_',
        b'.' => b'>',
        b'/' => b'?',
        b':' => b'/',
        b';' => b'.',
        b'=' => b'+',
        b'\\' => b'!',
        b'^' => b'"',
        b'`' => b'\'',
        b'a'..=b'z' => c - 32,
        // (Past the end of the original's table for keys over 127.)
        _ => c,
    }
}

/// `frenchKeyMap`, from the space on: the keys of a French keyboard.
const FRENCH_KEY_MAP: &[u8; 96] = b" !\"#$%&%()*+;-:!\
0123456789:M<=>?\
@QBCDEFGHIJKL,NO\
PARSTUVZXYW^\\$^_\
@QBCDEFGHIJKL,NO\
PARSTUVZXYW^\\$^\x7f";

/// `ForeignTranslation`
fn foreign_translation(ch: u8) -> u8 {
    match ch {
        32..=127 => FRENCH_KEY_MAP[ch as usize - 32],
        _ => ch,
    }
}

/// Text Line widget (`hu_textline_t`): parent of Scrolling Text and
/// Input Text widgets.
#[derive(Clone, Debug, Default)]
struct TextLine {
    // left-justified position of scrolling text window
    x: i32,
    y: i32,

    /// line of text
    l: Vec<u8>,

    /// whether this line needs to be udpated
    needsupdate: i32,
}

impl TextLine {
    /// `HUlib_initTextLine`
    fn new(x: i32, y: i32) -> TextLine {
        TextLine {
            x,
            y,
            l: Vec::new(),
            needsupdate: 1,
        }
    }

    /// `HUlib_clearTextLine`
    fn clear(&mut self) {
        self.l.clear();
        self.needsupdate = 1;
    }

    /// `HUlib_addCharToTextLine`
    fn add_char(&mut self, ch: u8) -> bool {
        if self.l.len() == HU_MAXLINELENGTH {
            false
        } else {
            self.l.push(ch);
            self.needsupdate = 4;
            true
        }
    }

    /// `HUlib_delCharFromTextLine`
    fn del_char(&mut self) -> bool {
        if self.l.pop().is_none() {
            false
        } else {
            self.needsupdate = 4;
            true
        }
    }

    /// `HUlib_drawTextLine`
    fn draw(&self, wad: &Wad, screen: &mut [u8], drawcursor: bool) -> Result<(), WadError> {
        // draw the new stuff
        let mut x = self.x;
        for &c in &self.l {
            let c = c.to_ascii_uppercase();
            if c != b' ' && (HU_FONTSTART..=HU_FONTEND).contains(&c) {
                let patch = font(wad, c)?;
                let w = patch.width();
                if x + w > SCREENWIDTH as i32 {
                    break;
                }
                draw_patch(screen, x, self.y, patch);
                x += w;
            } else {
                x += 4;
                if x >= SCREENWIDTH as i32 {
                    break;
                }
            }
        }

        // draw the cursor if requested
        if drawcursor {
            let cursor = font(wad, b'_')?;
            if x + cursor.width() <= SCREENWIDTH as i32 {
                draw_patch(screen, x, self.y, cursor);
            }
        }
        Ok(())
    }

    /// `HUlib_eraseTextLine`: sorta called by HU_Erase and just better
    /// darn get things straight
    fn erase(&mut self, screen: &mut [u8], background: &[u8], view: &View, automapactive: bool) {
        // Only erases when NOT in automap and the screen is reduced,
        // and the text must either need updating or refreshing
        // (because of a recent change back from the automap)
        if !automapactive && view.x != 0 && self.needsupdate != 0 {
            let lh = view.font_height + 1;
            for y in self.y..self.y + lh {
                let yoffset = y as usize * SCREENWIDTH;
                let mut video_erase = |ofs: usize, count: usize| {
                    screen[ofs..ofs + count].copy_from_slice(&background[ofs..ofs + count]);
                };
                if y < view.y || y >= view.y + view.height {
                    video_erase(yoffset, SCREENWIDTH); // erase entire line
                } else {
                    video_erase(yoffset, view.x as usize); // erase left border
                    video_erase(yoffset + (view.x + view.width) as usize, view.x as usize);
                    // erase right border
                }
            }
        }

        if self.needsupdate != 0 {
            self.needsupdate -= 1;
        }
    }
}

/// Where the view of the level is on the screen, for rubbing text out
/// of the border round it.
#[derive(Copy, Clone, Debug)]
pub struct View {
    /// `viewwindowx`
    pub x: i32,
    /// `viewwindowy`
    pub y: i32,
    /// `viewwidth`
    pub width: i32,
    /// `viewheight`
    pub height: i32,
    font_height: i32,
}

impl View {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> View {
        View {
            x,
            y,
            width,
            height,
            font_height: 0,
        }
    }
}

/// Input Text Line widget (`hu_itext_t`), child of Text Line widget.
#[derive(Clone, Debug, Default)]
struct IText {
    /// text line to input on
    l: TextLine,
    /// left margin past which I am not to delete characters
    lm: usize,
    /// last value of the flag that says whether to update or not
    laston: bool,
}

impl IText {
    /// `HUlib_initIText`
    fn new(x: i32, y: i32) -> IText {
        IText {
            l: TextLine::new(x, y),
            lm: 0, // default left margin is start of text
            laston: true,
        }
    }

    /// `HUlib_resetIText`: resets left margin as well
    fn reset(&mut self) {
        self.lm = 0;
        self.l.clear();
    }

    /// `HUlib_keyInIText`: wrapper function for handling general
    /// keyed input. Returns true if it ate the key.
    fn key_in(&mut self, ch: u8) -> bool {
        if (b' '..=b'_').contains(&ch) {
            self.l.add_char(ch);
        } else if ch as usize == KEY_BACKSPACE {
            // HUlib_delCharFromIText: the following deletion routines
            // adhere to the left margin restriction
            if self.l.l.len() != self.lm {
                self.l.del_char();
            }
        } else if ch as usize != KEY_ENTER {
            return false; // did not eat key
        }

        true // ate the key
    }
}

fn font<'a>(wad: &'a Wad, c: u8) -> Result<Patch<'a>, WadError> {
    Ok(Patch(wad.lump_by_name(&format!("STCFN{c:03}"))?))
}

/// The heads-up display. One is kept for the whole run of the
/// program.
#[derive(Clone, Debug)]
pub struct Hud {
    /// The player it is for (`plr`).
    consoleplayer: usize,
    /// The height of the font's first letter.
    font_height: i32,

    w_title: TextLine,
    /// A line of chat is being typed.
    pub chat_on: bool,
    w_chat: IText,
    chat_dest: [u8; MAXPLAYERS],
    w_inputbuffer: [IText; MAXPLAYERS],

    message_on: bool,
    /// Set by the menu: the next message is shown even with messages
    /// turned off, and nothing takes its place while it shows
    /// (`message_dontfuckwithme`).
    pub message_important: bool,
    message_nottobefuckedwith: bool,

    /// The scrolling text of the original, which has one line.
    w_message: TextLine,
    w_message_laston: bool,
    message_counter: i32,

    /// The menu's switch (`showMessages`).
    pub show_messages: bool,

    // The chat characters waiting to go out with the player's moves.
    chatchars: [u8; QUEUESIZE],
    head: usize,
    tail: usize,

    // What the original keeps in its functions.
    shiftdown: bool,
    altdown: bool,
    num_nobrainers: i32,
    /// What Alt and a digit say in a chat.
    pub chat_macros: [&'static str; 10],

    /// Sounds that were to be started, oldest first.
    pub sounds: Vec<usize>,
}

impl Default for Hud {
    fn default() -> Hud {
        Hud::new()
    }
}

impl Hud {
    /// `HU_Init`
    pub fn new() -> Hud {
        Hud {
            consoleplayer: 0,
            font_height: 0,
            w_title: TextLine::default(),
            chat_on: false,
            w_chat: IText::default(),
            chat_dest: [0; MAXPLAYERS],
            w_inputbuffer: Default::default(),
            message_on: false,
            message_important: false,
            message_nottobefuckedwith: false,
            w_message: TextLine::default(),
            w_message_laston: true,
            message_counter: 0,
            show_messages: true,
            chatchars: [0; QUEUESIZE],
            head: 0,
            tail: 0,
            shiftdown: false,
            altdown: false,
            num_nobrainers: 0,
            chat_macros: CHAT_MACROS,
            sounds: Vec::new(),
        }
    }

    /// `HU_Start`: called when the player at the screen is put in a
    /// level.
    pub fn start(
        &mut self,
        wad: &Wad,
        mode: GameMode,
        episode: i32,
        map: i32,
        consoleplayer: usize,
    ) -> Result<(), WadError> {
        self.consoleplayer = consoleplayer;
        self.message_on = false;
        self.message_important = false;
        self.message_nottobefuckedwith = false;
        self.chat_on = false;

        self.font_height = font(wad, HU_FONTSTART)?.height();

        // create the message widget
        self.w_message = TextLine::new(HU_MSGX, HU_MSGY);
        self.w_message_laston = true;

        // create the map title widget
        self.w_title = TextLine::new(HU_TITLEX, 167 - self.font_height);

        let s = match mode {
            GameMode::Commercial => MAPNAMES2[(map - 1) as usize],
            _ => MAPNAMES[((episode - 1) * 9 + map - 1) as usize],
        };

        for ch in s.bytes() {
            self.w_title.add_char(ch);
        }

        // create the chat widget
        let input_y = HU_MSGY + HU_MSGHEIGHT * (self.font_height + 1);
        self.w_chat = IText::new(HU_INPUTX, input_y);

        // create the inputbuffer widgets
        for buffer in &mut self.w_inputbuffer {
            *buffer = IText::new(0, 0);
        }
        Ok(())
    }

    /// `HU_Drawer`
    pub fn drawer(
        &self,
        wad: &Wad,
        screen: &mut [u8],
        automapactive: bool,
    ) -> Result<(), WadError> {
        // HUlib_drawSText
        if self.message_on {
            self.w_message.draw(wad, screen, false)?; // no cursor, please
        }
        // HUlib_drawIText
        if self.chat_on {
            self.w_chat.l.draw(wad, screen, true)?; // draw the line w/ cursor
        }
        if automapactive {
            self.w_title.draw(wad, screen, false)?;
        }
        Ok(())
    }

    /// `HU_Erase`: rubs the text out of the border round the view,
    /// with the border's picture from `background`.
    pub fn erase(&mut self, screen: &mut [u8], background: &[u8], view: View, automapactive: bool) {
        let view = View {
            font_height: self.font_height,
            ..view
        };

        // HUlib_eraseSText
        if self.w_message_laston && !self.message_on {
            self.w_message.needsupdate = 4;
        }
        self.w_message
            .erase(screen, background, &view, automapactive);
        self.w_message_laston = self.message_on;

        // HUlib_eraseIText
        if self.w_chat.laston && !self.chat_on {
            self.w_chat.l.needsupdate = 4;
        }
        self.w_chat
            .l
            .erase(screen, background, &view, automapactive);
        self.w_chat.laston = self.chat_on;

        self.w_title.erase(screen, background, &view, automapactive);
    }

    /// `HUlib_addMessageToSText`
    fn add_message(&mut self, prefix: &str, msg: &[u8]) {
        // HUlib_addLineToSText: add a clear line, everything needs
        // updating
        self.w_message.clear();
        self.w_message.needsupdate = 4;

        for ch in prefix.bytes() {
            self.w_message.add_char(ch);
        }
        for &ch in msg {
            self.w_message.add_char(ch);
        }
    }

    /// `HU_Ticker`
    pub fn ticker(&mut self, world: &mut World, mode: GameMode) {
        // tick down message counter if message is up
        if self.message_counter != 0 {
            self.message_counter -= 1;
            if self.message_counter == 0 {
                self.message_on = false;
                self.message_nottobefuckedwith = false;
            }
        }

        if self.show_messages || self.message_important {
            // display message if necessary
            let plr = &mut world.players[self.consoleplayer];
            if let Some(message) = plr.message {
                if !self.message_nottobefuckedwith || self.message_important {
                    plr.message = None;
                    self.add_message("", message.as_bytes());
                    self.message_on = true;
                    self.message_counter = HU_MSGTIMEOUT;
                    self.message_nottobefuckedwith = self.message_important;
                    self.message_important = false;
                }
            }
        } // else message_on = false;

        // check for incoming chat characters
        if world.settings.netgame {
            for i in 0..MAXPLAYERS {
                if !world.settings.playeringame[i] {
                    continue;
                }
                let mut c = world.players[i].cmd.chatchar;
                if i != self.consoleplayer && c != 0 {
                    if c <= HU_BROADCAST {
                        self.chat_dest[i] = c;
                    } else {
                        if c.is_ascii_lowercase() {
                            c = shiftxform(c);
                        }
                        let rc = self.w_inputbuffer[i].key_in(c);
                        if rc && c as usize == KEY_ENTER {
                            if !self.w_inputbuffer[i].l.l.is_empty()
                                && (self.chat_dest[i] as usize == self.consoleplayer + 1
                                    || self.chat_dest[i] == HU_BROADCAST)
                            {
                                let line = std::mem::take(&mut self.w_inputbuffer[i].l.l);
                                self.add_message(PLAYER_NAMES[i], &line);

                                self.message_nottobefuckedwith = true;
                                self.message_on = true;
                                self.message_counter = HU_MSGTIMEOUT;
                                if mode == GameMode::Commercial {
                                    self.sounds.push(SFX_RADIO);
                                } else {
                                    self.sounds.push(SFX_TINK);
                                }
                            }
                            self.w_inputbuffer[i].reset();
                        }
                    }
                    world.players[i].cmd.chatchar = 0;
                }
            }
        }
    }

    /// `HU_queueChatChar`
    fn queue_chat_char(&mut self, c: u8) -> bool {
        if ((self.head + 1) & (QUEUESIZE - 1)) == self.tail {
            false
        } else {
            self.chatchars[self.head] = c;
            self.head = (self.head + 1) & (QUEUESIZE - 1);
            true
        }
    }

    /// `HU_dequeueChatChar`: the next chat character to send with the
    /// player's moves, or zero.
    pub fn dequeue_chat_char(&mut self) -> u8 {
        if self.head != self.tail {
            let c = self.chatchars[self.tail];
            self.tail = (self.tail + 1) & (QUEUESIZE - 1);
            c
        } else {
            0
        }
    }

    /// `HU_Responder`: returns whether it kept the event to itself.
    pub fn responder(&mut self, game: &mut Game, ev: Event) -> bool {
        let (key, down) = match ev {
            Event::KeyDown(key) => (key, true),
            Event::KeyUp(key) => (key, false),
            _ => return false,
        };

        if key == KEY_RSHIFT {
            self.shiftdown = down;
            return false;
        } else if key == KEY_RALT || key == KEY_LALT {
            self.altdown = down;
            return false;
        }

        if !down {
            return false;
        }

        let numplayers = game.playeringame.iter().filter(|&&playing| playing).count();
        let mut eatkey = false;
        let mut message: Option<&'static str> = None;
        // The characters for the queue; when the queue is full, the
        // player is told so.
        let mut queue = Vec::new();

        if !self.chat_on {
            if key == HU_MSGREFRESH {
                self.message_on = true;
                self.message_counter = HU_MSGTIMEOUT;
                eatkey = true;
            } else if game.netgame && key == HU_INPUTTOGGLE {
                eatkey = true;
                self.chat_on = true;
                self.w_chat.reset();
                queue.push(HU_BROADCAST);
            } else if game.netgame && numplayers > 2 {
                for i in 0..MAXPLAYERS {
                    if key == DESTINATION_KEYS[i] {
                        if game.playeringame[i] && i != self.consoleplayer {
                            eatkey = true;
                            self.chat_on = true;
                            self.w_chat.reset();
                            queue.push(i as u8 + 1);
                            break;
                        } else if i == self.consoleplayer {
                            self.num_nobrainers += 1;
                            message = Some(match self.num_nobrainers {
                                ..=2 => HUSTR_TALKTOSELF1,
                                3..=5 => HUSTR_TALKTOSELF2,
                                6..=8 => HUSTR_TALKTOSELF3,
                                9..=31 => HUSTR_TALKTOSELF4,
                                _ => HUSTR_TALKTOSELF5,
                            });
                        }
                    }
                }
            }
        } else {
            let mut c = key as u8;
            // send a macro
            if self.altdown {
                c = c.wrapping_sub(b'0');
                if c > 9 {
                    return false;
                }
                let macromessage = self.chat_macros[c as usize];

                // kill last message with a '\n'
                queue.push(KEY_ENTER as u8); // DEBUG!!!

                // send the macro message
                queue.extend(macromessage.bytes());
                queue.push(KEY_ENTER as u8);

                // leave chat mode and notify that it was sent
                self.chat_on = false;
                message = Some(macromessage);
                eatkey = true;
            } else {
                // if (french)
                c = foreign_translation(c);
                if self.shiftdown || c.is_ascii_lowercase() {
                    c = shiftxform(c);
                }
                eatkey = self.w_chat.key_in(c);
                if eatkey {
                    // static unsigned char buf[20]; // DEBUG
                    queue.push(c);

                    // sprintf(buf, "KEY: %d => %d", ev->data1, c);
                    //      plr->message = buf;
                }
                if c as usize == KEY_ENTER {
                    self.chat_on = false;
                    if !self.w_chat.l.l.is_empty() {
                        let line = String::from_utf8_lossy(&self.w_chat.l.l).into_owned();
                        // The message must last as long as the
                        // program: each line of chat keeps its bytes
                        // for good.
                        message = Some(&*Box::leak(line.into_boxed_str()));
                    }
                } else if c as usize == KEY_ESCAPE {
                    self.chat_on = false;
                }
            }
        }

        for c in queue {
            if !self.queue_chat_char(c) {
                message = Some(HUSTR_MSGU);
            }
        }
        if let (Some(message), Some(world)) = (message, game.world.as_mut()) {
            world.players[self.consoleplayer].message = Some(message);
        }

        eatkey
    }

    /// For comparing with the C game: whether a message shows, the
    /// tics it has left, its length, and whether chat is being typed.
    pub fn state(&self) -> String {
        format!(
            "{} {} {} {}",
            self.message_on as i32,
            self.message_counter,
            self.w_message.l.len(),
            self.chat_on as i32
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_read_as_on_a_french_keyboard() {
        assert_eq!(foreign_translation(b'a'), b'Q');
        assert_eq!(foreign_translation(b'q'), b'A');
        assert_eq!(foreign_translation(b'h'), b'H');
        assert_eq!(foreign_translation(b'm'), b',');
        assert_eq!(foreign_translation(b'/'), b'!');
        assert_eq!(foreign_translation(127), 127);
        assert_eq!(foreign_translation(200), 200);

        assert_eq!(shiftxform(b'a'), b'A');
        assert_eq!(shiftxform(b'1'), b'1');
        assert_eq!(shiftxform(b';'), b'.');
        assert_eq!(shiftxform(b'Z'), b'Z');
        assert_eq!(shiftxform(b' '), b' ');
    }

    #[test]
    fn a_line_takes_eighty_letters() {
        let mut line = TextLine::new(0, 0);
        for _ in 0..HU_MAXLINELENGTH {
            assert!(line.add_char(b'x'));
        }
        assert!(!line.add_char(b'x'));
        assert!(line.del_char());
        assert_eq!(line.l.len(), HU_MAXLINELENGTH - 1);
    }

    #[test]
    fn typing_stops_at_the_left_margin() {
        let mut input = IText::new(0, 0);
        assert!(input.key_in(b'H'));
        assert!(input.key_in(b'I'));
        // Small letters are not taken: they are made capitals before.
        assert!(!input.key_in(b'a'));
        assert!(input.key_in(KEY_BACKSPACE as u8));
        assert!(input.key_in(KEY_BACKSPACE as u8));
        assert!(input.key_in(KEY_BACKSPACE as u8));
        assert!(input.l.l.is_empty());
        assert!(input.key_in(KEY_ENTER as u8));
        assert!(!input.key_in(KEY_ESCAPE as u8));
    }

    #[test]
    fn the_chat_queue_holds_127() {
        let mut hud = Hud::new();
        for i in 0..127 {
            assert!(hud.queue_chat_char(i as u8 + 1));
        }
        assert!(!hud.queue_chat_char(200));
        assert_eq!(hud.dequeue_chat_char(), 1);
        assert!(hud.queue_chat_char(200));
        for _ in 0..127 {
            assert_ne!(hud.dequeue_chat_char(), 0);
        }
        assert_eq!(hud.dequeue_chat_char(), 0);
    }

    #[test]
    fn every_level_has_a_name() {
        assert!(MAPNAMES
            .iter()
            .chain(&MAPNAMES2)
            .all(|name| !name.is_empty()));
        assert!(CHAT_MACROS
            .iter()
            .chain(&PLAYER_NAMES)
            .all(|s| !s.is_empty()));
    }
}
