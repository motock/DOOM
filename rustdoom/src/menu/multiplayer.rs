//! The menus for playing with others over a network, which the original
//! does not have. They are there when [`Menu::offer_multiplayer`] says
//! so, and are drawn with the letters of the messages, since the WAD
//! file has no pictures of their words.
//!
//! As the other menus, these only say what is wanted: whoever has the
//! network takes [`Multiplayer::order`] and does it.

use std::net::SocketAddrV4;

use super::defs::{Routine, LISTED, MULTIPLAYER, WAITINGLINES};
use super::draw::{string_width, write_text};
use super::field::{type_key, Typed};
use super::{Answer, Menu, MenuId, LINEHEIGHT};
use crate::misc::net_settings::NetSettings;
use crate::net::lobby::host::HostSetup;
use crate::net::lobby::packet::GameInfo;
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
pub(super) const TEXTDOWN: i32 = 4;
/// The left and the right edge of the black behind the words.
const BOX: (i32, i32) = (16, 304);
/// Where the black has to end. The status bar under it is drawn only
/// where it changes, and would keep what was drawn over it.
const BOXEND: i32 = 168;
/// The most letters in a line of a message, which may all be wide, and
/// in a message.
const LINELETTERS: usize = 34;
const MOSTLETTERS: usize = 300;

static MODES: [&str; 3] = ["CO-OPERATIVE", "DEATHMATCH", "ALTDEATH"];
/// The same, where there is less room.
static SHORTMODES: [&str; 3] = ["CO-OP", "DEATHMATCH", "ALTDEATH"];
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
    /// Join the game at an address, as `name` or `name:port`.
    Join(String),
    /// Stop hosting or joining, before the game has begun.
    Cancel,
    /// Leave the game.
    Leave,
}

/// A game to be joined that was found on the network.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Listed {
    pub address: SocketAddrV4,
    /// What it is, if it is of this version.
    pub game: Option<GameInfo>,
}

/// What is shown while a game does not yet have all its players.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Waiting {
    pub title: String,
    /// Who is there, and then an empty name for each who is not.
    pub names: Vec<String>,
    /// Something to know meanwhile.
    pub note: String,
}

/// A line that can be typed.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub(super) enum Field {
    Name,
    Port,
    Address,
}

impl Field {
    /// The most letters in it, and the most pixels.
    fn room(self) -> (usize, i32) {
        match self {
            Field::Name => (NAMESIZE, 176),
            Field::Port => (5, 176),
            // Only its end is shown when it is long.
            Field::Address => (60, i32::MAX),
        }
    }

    /// Whether a letter can be in it.
    fn takes(self, c: u8) -> bool {
        match self {
            Field::Name => true,
            Field::Port => c.is_ascii_digit(),
            Field::Address => c.is_ascii_alphanumeric() || b".-_:".contains(&c),
        }
    }
}

/// What has been chosen and typed, and what is wanted.
#[derive(Clone, Debug)]
pub struct Multiplayer {
    /// The name the others see.
    pub name: String,
    /// The last address that was typed.
    pub address: String,
    /// Whether the game going on was started here, so that it can be
    /// left without ending the program. Whoever has the network sets
    /// this.
    pub playing: bool,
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

    games: Vec<Listed>,
    waiting: Waiting,

    editing: Option<Field>,
    /// The line before it was edited.
    old: String,
}

impl Multiplayer {
    pub(super) fn new() -> Multiplayer {
        Multiplayer {
            name: "PLAYER".to_string(),
            address: String::new(),
            playing: false,
            order: None,
            deathmatch: 0,
            players: 2,
            skill: Skill::Medium as usize,
            port: DOOMPORT.to_string(),
            maps: vec![(1, 1)],
            map: 0,
            games: Vec::new(),
            waiting: Waiting::default(),
            editing: None,
            old: String::new(),
        }
    }

    fn line(&mut self, field: Field) -> &mut String {
        match field {
            Field::Name => &mut self.name,
            Field::Port => &mut self.port,
            Field::Address => &mut self.address,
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
pub(super) fn blacken(screen: &mut [u8], (left, right): (i32, i32), (top, bottom): (i32, i32)) {
    let rows = &mut screen.as_chunks_mut::<SCREENWIDTH>().0;
    for row in &mut rows[top as usize..bottom as usize] {
        row[left as usize..right as usize].fill(0);
    }
}

/// A text in lines that fit the screen. A word too long for one goes on
/// in the next, and what the font can not have becomes a question mark:
/// some of these texts come from the system.
fn broken(text: &str) -> String {
    let letter = |c: char| {
        if c == '\n' || (' '..='~').contains(&c) {
            c
        } else {
            '?'
        }
    };
    let text: String = text.chars().take(MOSTLETTERS).map(letter).collect();
    let mut lines = Vec::new();
    for line in text.split('\n') {
        let mut rest = line;
        while rest.len() > LINELETTERS {
            let end = rest[..LINELETTERS].rfind(' ').unwrap_or(LINELETTERS);
            lines.push(&rest[..end]);
            rest = rest[end..].trim_start();
        }
        lines.push(rest);
    }
    lines.join("\n")
}

/// As much of a text as there is room for, from its start or its end.
fn cut<'a>(wad: &Wad, text: &'a str, pixels: i32, end: bool) -> Result<&'a str, WadError> {
    let mut text = text;
    while string_width(wad, text)? > pixels {
        text = if end {
            &text[1..]
        } else {
            &text[..text.len() - 1]
        };
    }
    Ok(text)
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

    /// The name and the address, to be kept for the next run.
    pub fn net_settings(&self) -> NetSettings {
        NetSettings {
            name: self.multiplayer.name.clone(),
            address: self.multiplayer.address.clone(),
        }
    }

    /// Takes the name and the address of the last run, as far as they
    /// could have been typed.
    pub fn apply_net_settings(&mut self, settings: &NetSettings) {
        let game = &mut self.multiplayer;
        for (field, kept) in [
            (Field::Name, &settings.name),
            (Field::Address, &settings.address),
        ] {
            let kept = kept.to_ascii_uppercase();
            let typed = |c: char| (' '..='_').contains(&c) && field.takes(c as u8);
            if !kept.is_empty() && kept.len() <= field.room().0 && kept.chars().all(typed) {
                *game.line(field) = kept;
            }
        }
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
        // The keys come without Shift, and a colon needs it on many
        // keyboards. These can not be in an address.
        let colon = field == Field::Address && b" ;/".map(usize::from).contains(&ch);
        let ch = if colon { b':' as usize } else { ch };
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
        if field == Field::Address && typed == Typed::Done && !self.multiplayer.address.is_empty() {
            self.multiplayer.order = Some(Order::Join(self.multiplayer.address.clone()));
        }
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

    /// Whether somebody is looking at the games there are.
    pub fn looks_for_games(&self) -> bool {
        self.active && self.current == MenuId::Join && !self.message_to_print
    }

    /// Sets the games that are listed. The skull stays with the one it
    /// is on.
    pub fn set_games(&mut self, games: Vec<Listed>) {
        let old = std::mem::replace(&mut self.multiplayer.games, games);
        let games = &self.multiplayer.games;
        let items = &mut self.defs[MenuId::Join as usize].items;
        items.truncate(1);
        items.extend(games.iter().map(|_| LISTED));
        if self.current == MenuId::Join && self.item_on > 0 {
            let on = old.get(self.item_on - 1).map(|game| game.address);
            let now = games.iter().position(|game| Some(game.address) == on);
            self.item_on = now.map_or(0, |now| now + 1);
        }
    }

    /// The menu to join with, which starts with no games.
    pub(super) fn join_menu(&mut self) {
        self.set_games(Vec::new());
        self.defs[MenuId::Join as usize].last_on = 0;
        self.setup_next_menu(MenuId::Join);
    }

    /// Joins one of the games that are listed.
    pub(super) fn join(&mut self, line: usize) {
        let game = self.multiplayer.games[line - 1];
        if game.game.is_none() {
            self.notice("the host has another version\nof this game.");
            return;
        }
        self.multiplayer.order = Some(Order::Join(game.address.to_string()));
    }

    /// Shows who is there, in place of the other menus.
    pub fn show_waiting(&mut self, waiting: Waiting) {
        self.multiplayer.waiting = waiting;
        self.active = true;
        if self.current != MenuId::Waiting {
            self.setup_next_menu(MenuId::Waiting);
        }
    }

    pub(super) fn cancel(&mut self) {
        self.multiplayer.order = Some(Order::Cancel);
        self.setup_next_menu(MenuId::Multiplayer);
    }

    /// Says why there is no game, or no longer one. These menus are there
    /// after it.
    pub fn notice(&mut self, text: &str) {
        self.active = true;
        self.setup_next_menu(MenuId::Multiplayer);
        let message = format!("{}\n\npress a key.", broken(text));
        self.start_message(message, Answer::Multiplayer, false);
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
            MenuId::Multiplayer => vec![
                chosen("YOUR NAME", &game.name),
                plain("HOST A GAME"),
                plain("JOIN A GAME"),
            ],
            MenuId::Join => {
                let mut lines = vec![chosen("ADDRESS", &game.address)];
                lines.extend(game.games.iter().map(|game| self.listed(game)));
                if game.games.is_empty() {
                    lines.push(plain("LOOKING FOR GAMES..."));
                }
                lines
            }
            MenuId::Waiting => {
                let names = game.waiting.names.iter().map(|name| match name.as_str() {
                    "" => "...",
                    name => name,
                });
                let mut lines: Vec<_> = names
                    .enumerate()
                    .map(|(i, name)| vec![(0, format!("{}", i + 1)), (16, name.to_string())])
                    .collect();
                lines.resize(WAITINGLINES, Vec::new());
                lines.push(plain(&game.waiting.note));
                lines.push(plain("CANCEL"));
                lines
            }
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

    /// The line of a game that was found.
    fn listed(&self, listed: &Listed) -> Vec<(i32, String)> {
        let Some(game) = &listed.game else {
            let address = listed.address.ip().to_string();
            return vec![(0, address), (120, "ANOTHER VERSION".to_string())];
        };
        let rules = &game.rules;
        let map = map_name((rules.episode, rules.map), self.mode);
        vec![
            (0, game.name.to_string()),
            (98, SHORTMODES[rules.deathmatch as usize].to_string()),
            (184, map),
            (220, format!("{}/{}", game.joined, game.wanted)),
        ]
    }

    pub(super) fn draw_multiplayer(&self, wad: &Wad, screen: &mut [u8]) -> Result<(), WadError> {
        let title = match self.current {
            MenuId::Host => "HOST A GAME",
            MenuId::Join => "JOIN A GAME",
            MenuId::Waiting => &self.multiplayer.waiting.title,
            _ => "MULTIPLAYER",
        };
        let (x, y) = (self.def().x, self.def().y);
        let middle = 160 - string_width(wad, title)? / 2;
        blacken(screen, BOX, (y - 32, BOXEND));
        write_text(wad, screen, middle, y - 24, title)?;

        for (i, line) in self.lines().iter().enumerate() {
            let y = y + i as i32 * LINEHEIGHT + TEXTDOWN;
            let mut end = x;
            for (n, (from, text)) in line.iter().enumerate() {
                let text = match line.get(n + 1) {
                    Some((next, _)) => cut(wad, text, next - from - 2, false)?,
                    // An address is typed at its end.
                    None => cut(wad, text, BOX.1 - 8 - x - from, true)?,
                };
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
