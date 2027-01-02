//! Saved games in which a number stands for something that is not
//! there, or is so big that counting with it would overflow.

mod common;

use common::saved::Saved;
use rustdoom::fixed::Fixed;
use rustdoom::play::ceiling::{Ceiling, CeilingKind};
use rustdoom::play::doors::{Door, DoorKind};
use rustdoom::play::floor::{FloorKind, FloorMove};
use rustdoom::play::lights::{Glow, LightFlash, Strobe};
use rustdoom::play::plats::{Plat, PlatKind, PlatStatus};
use rustdoom::play::thinker::Think;

fn bad(what: &str, value: i32) -> Result<(), String> {
    Err(format!("the saved game has a bad {what}: {value}"))
}

/// A saved game whose last thing is this mover, and where that is.
fn with_mover(mover: Think, size: usize) -> (Saved, usize) {
    let saved = Saved::e1m1(|world| {
        world.thinkers.add(mover);
    });
    // One byte follows, which ends the movers.
    let at = saved.bytes.len() - 1 - size;
    (saved, at)
}

fn floor(kind: FloorKind) -> (Saved, usize) {
    let floor = FloorMove {
        kind,
        crush: false,
        sector: 3,
        direction: -1,
        newspecial: 0,
        texture: 0,
        floordestheight: Fixed::ZERO,
        speed: Fixed::ZERO,
    };
    with_mover(Think::Floor(floor), 64)
}

#[test]
fn the_pictures_of_a_sector_are_flats() {
    let saved = Saved::e1m1(|_| {});
    let sector = saved.sector(7);
    for flat in [-1, 56, i16::MAX] {
        assert_eq!(saved.short(sector + 4, flat), bad("floor", flat as i32));
        assert_eq!(saved.short(sector + 6, flat), bad("ceiling", flat as i32));
    }
    assert_eq!(saved.short(sector + 4, 0), Ok(()));
    assert_eq!(saved.short(sector + 6, 55), Ok(()));
}

#[test]
fn a_sector_is_special_in_a_known_way() {
    let saved = Saved::e1m1(|_| {});
    let special = saved.sector(7) + 10;
    for number in [-1, 1, 8, 18] {
        assert_eq!(
            saved.short(special, number),
            bad("special sector", number as i32)
        );
    }
    for number in [0, 4, 5, 7, 9, 11, 16] {
        assert_eq!(saved.short(special, number), Ok(()));
    }
}

#[test]
fn the_pictures_of_a_wall_are_textures() {
    let saved = Saved::e1m1(|_| {});
    // The three pictures of the first side, after what the line has of
    // its own and the two offsets.
    for picture in [10, 12, 14] {
        let at = saved.line(20) + picture;
        for texture in [-1, 125, i16::MIN] {
            assert_eq!(saved.short(at, texture), bad("wall", texture as i32));
        }
        assert_eq!(saved.short(at, 124), Ok(()));
    }
}

#[test]
fn a_line_with_one_side_does_not_get_another() {
    let saved = Saved::e1m1(|_| {});
    let one_sided = common::spoil::start(&common::shareware_wad())
        .unwrap()
        .level
        .lines
        .iter()
        .position(|line| line.backsector.is_none())
        .unwrap();
    let at = saved.line(one_sided);
    assert_eq!(saved.short(at, 4), bad("line", 4));
    assert_eq!(saved.short(at, 1), Ok(()));
}

#[test]
fn a_floor_that_changes_changes_to_something_known() {
    for kind in [FloorKind::LowerAndChange, FloorKind::DonutRaise] {
        let (saved, at) = floor(kind);
        assert_eq!(saved.long(at + 44, 6), bad("special sector", 6));
        assert_eq!(saved.short(at + 48, 56), bad("floor", 56));
        assert_eq!(saved.short(at + 48, 55), Ok(()));
    }
    // The original leaves these numbers unset for the other kinds, and
    // no one looks at them.
    let (saved, at) = floor(FloorKind::LowerFloor);
    assert_eq!(saved.long(at + 44, 6), Ok(()));
    assert_eq!(saved.short(at + 48, 56), Ok(()));
}

#[test]
fn movers_move_up_or_down() {
    let (saved, at) = floor(FloorKind::LowerFloor);
    assert_eq!(saved.long(at + 40, 2), bad("direction", 2));

    let (saved, at) = with_mover(
        Think::Ceiling(Ceiling {
            kind: CeilingKind::CrushAndRaise,
            sector: 3,
            bottomheight: Fixed::ZERO,
            topheight: Fixed::ZERO,
            speed: Fixed::ZERO,
            crush: true,
            direction: 1,
            tag: 0,
            olddirection: 0,
        }),
        72,
    );
    assert_eq!(saved.long(at + 56, -2), bad("direction", -2));
    assert_eq!(saved.long(at + 64, 2), bad("direction", 2));

    let (saved, at) = with_mover(
        Think::Glow(Glow {
            sector: 3,
            minlight: 0,
            maxlight: 255,
            direction: 1,
        }),
        48,
    );
    assert_eq!(saved.long(at + 40, 2), bad("direction", 2));
    assert_eq!(saved.long(at + 32, 32768), bad("light", 32768));

    let (saved, at) = with_mover(
        Think::Door(Door {
            kind: DoorKind::Normal,
            sector: 3,
            topheight: Fixed::ZERO,
            speed: Fixed::ZERO,
            direction: 2,
            topwait: 150,
            topcountdown: 150,
        }),
        64,
    );
    assert_eq!(saved.long(at + 48, 3), bad("direction", 3));
    assert_eq!(
        saved.long(at + 56, i32::MIN),
        bad("wait of a door", i32::MIN)
    );
}

#[test]
fn nothing_counts_from_the_end_of_the_numbers() {
    let (saved, at) = with_mover(
        Think::Plat(Plat {
            sector: 3,
            speed: Fixed::ZERO,
            low: Fixed::ZERO,
            high: Fixed::ZERO,
            wait: 105,
            count: 0,
            status: PlatStatus::Down,
            oldstatus: PlatStatus::Down,
            crush: false,
            tag: 0,
            kind: PlatKind::DownWaitUpStay,
        }),
        72,
    );
    assert_eq!(
        saved.long(at + 44, i32::MAX),
        bad("wait of a lift", i32::MAX)
    );
    assert_eq!(
        saved.long(at + 48, i32::MIN),
        bad("wait of a lift", i32::MIN)
    );

    let (saved, at) = with_mover(
        Think::LightFlash(LightFlash {
            sector: 3,
            count: 1,
            maxlight: 255,
            minlight: 0,
            maxtime: 64,
            mintime: 7,
        }),
        56,
    );
    for time in [32, 44, 48] {
        assert_eq!(
            saved.long(at + time, i32::MIN),
            bad("time of a light", i32::MIN)
        );
    }

    let (saved, at) = with_mover(
        Think::Strobe(Strobe {
            sector: 3,
            count: 1,
            minlight: 0,
            maxlight: 255,
            darktime: 35,
            brighttime: 5,
        }),
        56,
    );
    for time in [32, 44, 48] {
        assert_eq!(
            saved.long(at + time, i32::MAX),
            bad("time of a light", i32::MAX)
        );
    }
}
