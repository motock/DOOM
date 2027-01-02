//! The tables of the menus: their items, and what each does.

use super::MenuId;

/// What choosing a menu item does (`menuitem_t.routine`).
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub(super) enum Routine {
    None,
    NewGame,
    Episode,
    ChooseSkill,
    LoadGame,
    SaveGame,
    Options,
    EndGame,
    ReadThis,
    ReadThis2,
    QuitDoom,
    ChangeMessages,
    ChangeSensitivity,
    SfxVol,
    MusicVol,
    ChangeDetail,
    SmoothMotion,
    SizeDisplay,
    Sound,
    FinishReadThis,
    LoadSelect,
    SaveSelect,
    Multiplayer,
    EditName,
    HostMenu,
    ChangeLine,
    EditPort,
    Host,
    JoinMenu,
    EditAddress,
    Join,
    Cancel,
}

/// `menuitem_t`
#[derive(Copy, Clone, Debug)]
pub(super) struct MenuItem {
    /// 0 = no cursor here, 1 = ok, 2 = arrows ok
    pub(super) status: i16,
    pub(super) name: &'static str,
    /// choice = menu item #. if status = 2, choice=0:leftarrow,
    /// 1:rightarrow
    pub(super) routine: Routine,
    /// hotkey in menu
    pub(super) alpha_key: u8,
}

const fn item(status: i16, name: &'static str, routine: Routine, alpha_key: u8) -> MenuItem {
    MenuItem {
        status,
        name,
        routine,
        alpha_key,
    }
}

/// The way to the menus of `multiplayer`, which the main menu has only
/// when it is asked for.
pub(super) const MULTIPLAYER: MenuItem = item(1, "", Routine::Multiplayer, b'm');

/// The last of the options, which is there only when it is asked for.
pub(super) const SMOOTHMOTION: MenuItem = item(1, "", Routine::SmoothMotion, b's');

/// A line of the menu to join with, for a game that was found.
pub(super) const LISTED: MenuItem = item(1, "", Routine::Join, 0);

/// The lines for names while a game waits for its players.
pub(super) const WAITINGLINES: usize = 4;

const GAP: MenuItem = item(-1, "", Routine::None, 0);

/// `menu_t`
#[derive(Clone, Debug)]
pub(super) struct MenuDef {
    /// previous menu
    pub(super) prev: Option<MenuId>,
    /// menu items
    pub(super) items: Vec<MenuItem>,
    /// x,y of menu
    pub(super) x: i32,
    pub(super) y: i32,
    /// last item user was on in menu
    pub(super) last_on: usize,
}

// main_e
pub(super) const READTHIS: usize = 4;
pub(super) const QUITDOOM: usize = 5;
// newgame_e
pub(super) const HURTME: usize = 2;
pub(super) const NIGHTMARE_ITEM: usize = 4;
// options_e
pub(super) const MESSAGES: i32 = 1;
pub(super) const DETAIL: i32 = 2;
pub(super) const SCRNSIZE: i32 = 3;
pub(super) const MOUSESENS: i32 = 5;
// sound_e
pub(super) const SFX_VOL: i32 = 0;
pub(super) const MUSIC_VOL: i32 = 2;
// load_e
pub(super) const LOAD_END: usize = 6;

pub(super) fn defs() -> [MenuDef; 13] {
    use Routine as R;
    let load = |routine| {
        (b'1'..=b'6')
            .map(|key| item(1, "", routine, key))
            .collect::<Vec<_>>()
    };
    [
        // DOOM MENU
        MenuDef {
            prev: None,
            items: vec![
                item(1, "M_NGAME", R::NewGame, b'n'),
                item(1, "M_OPTION", R::Options, b'o'),
                item(1, "M_LOADG", R::LoadGame, b'l'),
                item(1, "M_SAVEG", R::SaveGame, b's'),
                // Another hickup with Special edition.
                item(1, "M_RDTHIS", R::ReadThis, b'r'),
                item(1, "M_QUITG", R::QuitDoom, b'q'),
            ],
            x: 97,
            y: 64,
            last_on: 0,
        },
        // EPISODE SELECT
        MenuDef {
            prev: Some(MenuId::Main),
            items: vec![
                item(1, "M_EPI1", R::Episode, b'k'),
                item(1, "M_EPI2", R::Episode, b't'),
                item(1, "M_EPI3", R::Episode, b'i'),
                item(1, "M_EPI4", R::Episode, b't'),
            ],
            x: 48,
            y: 63,
            last_on: 0,
        },
        // NEW GAME
        MenuDef {
            prev: Some(MenuId::Episode),
            items: vec![
                item(1, "M_JKILL", R::ChooseSkill, b'i'),
                item(1, "M_ROUGH", R::ChooseSkill, b'h'),
                item(1, "M_HURT", R::ChooseSkill, b'h'),
                item(1, "M_ULTRA", R::ChooseSkill, b'u'),
                item(1, "M_NMARE", R::ChooseSkill, b'n'),
            ],
            x: 48,
            y: 63,
            last_on: HURTME,
        },
        // OPTIONS MENU
        MenuDef {
            prev: Some(MenuId::Main),
            items: vec![
                item(1, "M_ENDGAM", R::EndGame, b'e'),
                item(1, "M_MESSG", R::ChangeMessages, b'm'),
                item(1, "M_DETAIL", R::ChangeDetail, b'g'),
                item(2, "M_SCRNSZ", R::SizeDisplay, b's'),
                GAP,
                item(2, "M_MSENS", R::ChangeSensitivity, b'm'),
                GAP,
                item(1, "M_SVOL", R::Sound, b's'),
            ],
            x: 60,
            y: 37,
            last_on: 0,
        },
        // Read This! MENU 1 & 2
        MenuDef {
            prev: Some(MenuId::Main),
            items: vec![item(1, "", R::ReadThis2, 0)],
            x: 280,
            y: 185,
            last_on: 0,
        },
        MenuDef {
            prev: Some(MenuId::Read1),
            items: vec![item(1, "", R::FinishReadThis, 0)],
            x: 330,
            y: 175,
            last_on: 0,
        },
        // SOUND VOLUME MENU
        MenuDef {
            prev: Some(MenuId::Options),
            items: vec![
                item(2, "M_SFXVOL", R::SfxVol, b's'),
                GAP,
                item(2, "M_MUSVOL", R::MusicVol, b'm'),
                GAP,
            ],
            x: 80,
            y: 64,
            last_on: 0,
        },
        // LOAD GAME MENU
        MenuDef {
            prev: Some(MenuId::Main),
            items: load(R::LoadSelect),
            x: 80,
            y: 54,
            last_on: 0,
        },
        // SAVE GAME MENU
        MenuDef {
            prev: Some(MenuId::Main),
            items: load(R::SaveSelect),
            x: 80,
            y: 54,
            last_on: 0,
        },
        // MULTIPLAYER
        MenuDef {
            prev: Some(MenuId::Main),
            items: vec![
                item(1, "", R::EditName, b'n'),
                item(1, "", R::HostMenu, b'h'),
                item(1, "", R::JoinMenu, b'j'),
            ],
            x: 56,
            y: 64,
            last_on: 1,
        },
        // HOST A GAME
        MenuDef {
            prev: Some(MenuId::Multiplayer),
            items: vec![
                item(2, "", R::ChangeLine, b'g'),
                item(2, "", R::ChangeLine, b'p'),
                item(2, "", R::ChangeLine, b's'),
                item(2, "", R::ChangeLine, b'l'),
                item(1, "", R::EditPort, b'p'),
                item(1, "", R::Host, b's'),
            ],
            x: 56,
            y: 64,
            last_on: 0,
        },
        // JOIN A GAME, with a line for each that is found
        MenuDef {
            prev: Some(MenuId::Multiplayer),
            items: vec![item(1, "", R::EditAddress, b'a')],
            x: 48,
            y: 54,
            last_on: 0,
        },
        // WAITING: the names, a note, and the way out
        MenuDef {
            prev: None,
            items: vec![GAP, GAP, GAP, GAP, GAP, item(1, "", R::Cancel, b'c')],
            x: 56,
            y: 64,
            last_on: WAITINGLINES + 1,
        },
    ]
}
