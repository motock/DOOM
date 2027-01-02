//! The menus for playing with others over a network, which the original
//! does not have. They are there when [`Menu::offer_multiplayer`] says
//! so, and are drawn with the letters of the messages, since the WAD
//! file has no pictures of their words.
//!
//! As the other menus, these only say what is wanted: whoever has the
//! network takes [`Multiplayer::order`] and does it.

use super::defs::{Routine, MULTIPLAYER};
use super::draw::{string_width, write_text};
use super::field::{type_key, Typed};
use super::{Answer, Menu, MenuId, LINEHEIGHT};
use crate::net::lobby::host::HostSetup;
use crate::net::lobby::who::{Name, NAMESIZE};
use crate::net::setup::NetStart;
use crate::net::udp::DOOMPORT;
use crate::play::player::MAXPLAYERS;
use crate::play::{GameMode, Skill};
use crate::render::SCREENWIDTH;
use crate::wad::{Wad, WadError};

/// Where the values stand, from the left of the menu.
const VALUES: i32 = 88;
/// From the top of a line to the letters in it, which are less high.
const TEXTDOWN: i32 = 4;
/// The left and the right edge of the black behind the words.
const BOX: (i32, i32) = (16, 304);
/// Where the black has to end. The status bar under it is drawn only
/// where it changes, and would keep what was drawn over it.
const BOXEND: i32 = 168;

static MODES: [&str; 3] = ["CO-OPERATIVE", "DEATHMATCH", "ALTDEATH"];
static SKILLS: [&str; 5] = [
    "I'M TOO YOUNG TO DIE.",
    "HEY, NOT TOO ROUGH.",
    "HURT ME PLENTY.",
    "ULTRA-VIOLENCE.",
    "NIGHTMARE!",
];

/// What the network is to do.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Order {
    /// Host a game at a port.
    Host { setup: HostSetup, port: u16 },
}

/// A line that can be typed.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub(super) enum Field {
    Name,
    Port,
}

impl Field {
    /// The most letters in it, and the most pixels.
    fn room(self) -> (usize, i32) {
        match self {
            Field::Name => (NAMESIZE, 176),
            Field::Port => (5, 176),
        }
    }

    /// Whether a letter can be in it.
    fn takes(self, c: u8) -> bool {
        match self {
            Field::Name => true,
            Field::Port => c.is_ascii_digit(),
        }
    }
}

/// What has been chosen and typed, and what is wanted.
#[derive(Clone, Debug)]
pub struct Multiplayer {
    /// The name the others see.
    pub name: String,
    /// What the network is to do next. Whoever has it takes this.
    pub order: Option<Order>,

    /// 0 as a team, 1 for deathmatch, 2 for the later rules.
    deathmatch: usize,
    players: usize,
    skill: usize,
    port: String,
    /// The maps there are, as episode and map, and the one chosen.
    maps: Vec<(i32, i32)>,
    map: usize,

    editing: Option<Field>,
    /// The line before it was edited.
    old: String,
}

impl Multiplayer {
    pub(super) fn new() -> Multiplayer {
        Multiplayer {
            name: "PLAYER".to_string(),
            order: None,
            deathmatch: 0,
            players: 2,
            skill: Skill::Medium as usize,
            port: DOOMPORT.to_string(),
            maps: vec![(1, 1)],
            map: 0,
            editing: None,
            old: String::new(),
        }
    }

    fn line(&mut self, field: Field) -> &mut String {
        match field {
            Field::Name => &mut self.name,
            Field::Port => &mut self.port,
        }
    }
}

/// The maps of a WAD file that a network game can be told to play: of
/// the fourth episode none, for which a packet has no room.
fn maps(wad: &Wad, mode: GameMode) -> Vec<(i32, i32)> {
    let (episodes, last) = match mode {
        GameMode::Commercial => (1, 32),
        GameMode::Shareware => (1, 9),
        GameMode::Registered | GameMode::Retail => (3, 9),
    };
    (1..=episodes)
        .flat_map(|episode| (1..=last).map(move |map| (episode, map)))
        .filter(|&map| wad.check_num_for_name(&map_name(map, mode)).is_some())
        .collect()
}

/// The name of a map, as its lump has it.
pub(super) fn map_name((episode, map): (i32, i32), mode: GameMode) -> String {
    if mode == GameMode::Commercial {
        format!("MAP{map:02}")
    } else {
        format!("E{episode}M{map}")
    }
}

/// Makes a part of the screen black. The letters are dark, and are hard
/// to read on most pictures.
fn blacken(screen: &mut [u8], (left, right): (i32, i32), (top, bottom): (i32, i32)) {
    let rows = &mut screen.as_chunks_mut::<SCREENWIDTH>().0;
    for row in &mut rows[top as usize..bottom as usize] {
        row[left as usize..right as usize].fill(0);
    }
}

/// The next of so many choices, or the one before.
fn step(value: &mut usize, first: usize, last: usize, up: bool) {
    *value = match up {
        true if *value == last => first,
        true => *value + 1,
        false if *value == first => last,
        false => *value - 1,
    };
}

impl Menu {
    /// Has the main menu lead to these, which the original's does not.
    pub fn offer_multiplayer(&mut self, wad: &Wad) {
        let maps = maps(wad, self.mode);
        if maps.is_empty() {
            return;
        }
        self.multiplayer.maps = maps;
        let main = &mut self.defs[MenuId::Main as usize];
        main.items.insert(1, MULTIPLAYER);
    }

    /// Has a line typed, as the description of a saved game is.
    pub(super) fn edit(&mut self, field: Field) {
        self.multiplayer.old = self.multiplayer.line(field).clone();
        self.multiplayer.editing = Some(field);
    }

    /// Gives a key to the line that is being typed, if there is one.
    pub(super) fn type_field(&mut self, ch: usize) -> bool {
        let Some(field) = self.multiplayer.editing else {
            return false;
        };
        let (letters, pixels) = field.room();
        let line = self.multiplayer.line(field);
        let typed = type_key(line, ch, letters, pixels, self.font_widths.as_ref());
        line.retain(|c| field.takes(c as u8));
        match typed {
            Typed::On => return true,
            Typed::Done if !line.is_empty() => {}
            Typed::Done | Typed::Dropped => {
                let old = std::mem::take(&mut self.multiplayer.old);
                *self.multiplayer.line(field) = old;
            }
        }
        self.multiplayer.editing = None;
        true
    }

    /// An arrow on one of the lines of the host's menu.
    pub(super) fn change(&mut self, line: usize, up: bool) {
        let game = &mut self.multiplayer;
        match line {
            0 => step(&mut game.deathmatch, 0, MODES.len() - 1, up),
            1 => step(&mut game.players, 2, MAXPLAYERS, up),
            2 => step(&mut game.skill, 0, SKILLS.len() - 1, up),
            _ => step(&mut game.map, 0, game.maps.len() - 1, up),
        }
    }

    pub(super) fn host(&mut self) {
        let game = &mut self.multiplayer;
        let Some(port) = game.port.parse().ok().filter(|&port| port != 0) else {
            let message = "there is no such port.\n\npress a key.";
            self.start_message(message.to_string(), Answer::Multiplayer, false);
            return;
        };
        let (episode, map) = game.maps[game.map];
        let rules = NetStart {
            skill: Skill::from_number(game.skill as i32).expect("there are five skills"),
            episode,
            map,
            deathmatch: game.deathmatch as i32,
            nomonsters: false,
            respawn: false,
        };
        let setup = HostSetup {
            name: Name::new(&game.name),
            rules,
            players: game.players,
        };
        game.order = Some(Order::Host { setup, port });
    }

    /// The words of these menus: for each line what stands in it, and
    /// how far from the left.
    fn lines(&self) -> Vec<Vec<(i32, String)>> {
        let game = &self.multiplayer;
        let plain = |label: &str| vec![(0, label.to_string())];
        let chosen = |label: &str, value: &str| {
            let label = (0, label.to_string());
            vec![label, (VALUES, value.to_string())]
        };
        match self.current {
            MenuId::Multiplayer => vec![chosen("YOUR NAME", &game.name), plain("HOST A GAME")],
            MenuId::Host => vec![
                chosen("GAME", MODES[game.deathmatch]),
                chosen("PLAYERS", &game.players.to_string()),
                chosen("SKILL", SKILLS[game.skill]),
                chosen("LEVEL", &map_name(game.maps[game.map], self.mode)),
                chosen("PORT", &game.port),
                plain("START"),
            ],
            _ => Vec::new(),
        }
    }

    pub(super) fn draw_multiplayer(
        &self,
        wad: &Wad,
        screen: &mut [u8],
        title: &str,
    ) -> Result<(), WadError> {
        let (x, y) = (self.def().x, self.def().y);
        let middle = 160 - string_width(wad, title)? / 2;
        blacken(screen, BOX, (y - 32, BOXEND));
        write_text(wad, screen, middle, y - 24, title)?;

        for (i, line) in self.lines().iter().enumerate() {
            let y = y + i as i32 * LINEHEIGHT + TEXTDOWN;
            let mut end = x;
            for (from, text) in line {
                write_text(wad, screen, x + from, y, text)?;
                end = x + from + string_width(wad, text)?;
            }
            if self.multiplayer.editing.is_some() && i == self.item_on {
                write_text(wad, screen, end, y, "_")?;
            }
        }
        Ok(())
    }

    /// The line in the main menu, between the pictures of the others.
    pub(super) fn draw_multiplayer_item(
        &self,
        wad: &Wad,
        screen: &mut [u8],
    ) -> Result<(), WadError> {
        let main = self.def();
        if main.items[1].routine == Routine::Multiplayer {
            let (x, y) = (main.x, main.y + LINEHEIGHT + TEXTDOWN);
            let end = x + string_width(wad, "MULTIPLAYER")?;
            blacken(screen, (x - 2, end + 2), (y - 2, y + 9));
            write_text(wad, screen, x, y, "MULTIPLAYER")?;
        }
        Ok(())
    }
}
