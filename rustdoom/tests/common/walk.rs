//! Where a player can walk in a map.
//!
//! The map is looked at in places 8 units apart. At each the game itself
//! (`P_CheckPosition`) says whether a player fits there between walls and
//! solid things, how high he stands and how high the ceiling is. From one
//! place to the next he gets by the rules of `P_TryMove`: up by 24 at
//! most, down as far as it goes, and with room for his 56. Lifts are
//! taken to be wherever one needs them, since any player can call them,
//! and a teleporter takes those who come over its line to its other end.
//!
//! What this does not know: doors, crushers, floors that change for good,
//! running so fast that one gets over a gap, other players in the way,
//! and how much a way through slime hurts.

use std::collections::BTreeSet;

use rustdoom::fixed::Fixed;
use rustdoom::info::{MF_PICKUP, MT_TELEPORTMAN};
use rustdoom::play::{GameMode, GameSettings, Skill, World};
use rustdoom::rdata::{Pictures, RenderData};
use rustdoom::wad::Wad;

/// From one place to the next.
pub const STEP: i32 = 8;
const CLIMB: i32 = 24;
const HEIGHT: i32 = 56;

/// The specials of lifts that come down, wait and go up again, and that
/// of a teleporter.
const LIFTS: [i16; 2] = [62, 88];
const TELEPORTER: i16 = 97;

pub type Place = (i32, i32);

pub struct Walk {
    /// The place at the bottom left, and how many there are in each
    /// direction.
    first: Place,
    size: Place,
    /// Floor and ceiling at each place where a player fits, with the lifts
    /// up and with the lifts down.
    fits: [Vec<Option<(i32, i32)>>; 2],
    /// From where to where each line of a teleporter goes, and its end.
    teleporters: Vec<(Place, Place, Place)>,
}

/// The map with the player on it who tries the places.
pub fn world(wad: &Wad, map: i32) -> World {
    let data = RenderData::new(wad).unwrap();
    let pictures = Pictures { wad, data: &data };
    let settings = GameSettings::single_player(GameMode::Shareware, Skill::Medium, 1, map);
    World::new(wad, &pictures, settings).unwrap()
}

/// Lets all lifts down to the lowest floor beside them.
pub fn lower_lifts(level: &mut rustdoom::level::Level) {
    let tags: BTreeSet<i16> = level
        .lines
        .iter()
        .filter(|line| LIFTS.contains(&line.special))
        .map(|line| line.tag)
        .collect();
    for i in 0..level.sectors.len() {
        if tags.contains(&level.sectors[i].tag) {
            let beside = level.sectors[i].lines.iter().flat_map(|&line| {
                let line = &level.lines[line];
                [line.frontsector, line.backsector]
            });
            let floors = beside.flatten().map(|s| level.sectors[s].floorheight);
            level.sectors[i].floorheight = floors.min().unwrap();
        }
    }
}

impl Walk {
    pub fn new(wad: &Wad, map: i32) -> Walk {
        let mut world = world(wad, map);
        let body = world.players[0].mo.unwrap();
        world.thinkers.mobj_mut(body).flags &= !MF_PICKUP;

        let corners = world.level.vertexes.iter();
        let (xs, ys): (Vec<_>, Vec<_>) = corners.map(|v| (v.x.to_int(), v.y.to_int())).unzip();
        let least = |all: &[i32]| all.iter().min().unwrap().div_euclid(STEP) * STEP;
        let count = |all: &[i32]| (all.iter().max().unwrap() - least(all)) / STEP + 1;
        let (first, size) = ((least(&xs), least(&ys)), (count(&xs), count(&ys)));

        let look = |world: &mut World| {
            let places = (0..size.0 * size.1).map(|i| {
                let (x, y) = (first.0 + i % size.0 * STEP, first.1 + i / size.0 * STEP);
                let free = world.check_position(body, Fixed::from_int(x), Fixed::from_int(y));
                let (floor, ceiling) = (world.mv.tmfloorz.to_int(), world.mv.tmceilingz.to_int());
                (free && ceiling - floor >= HEIGHT).then_some((floor, ceiling))
            });
            places.collect::<Vec<_>>()
        };
        let up = look(&mut world);
        lower_lifts(&mut world.level);
        let down = look(&mut world);

        let level = &world.level;
        let place = |v: usize| {
            let v = level.vertexes[v];
            (v.x.to_int(), v.y.to_int())
        };
        let end = |tag: i16| {
            let marks = world.thinkers.mobjs().map(|(_, mark)| mark);
            let mut marks = marks.filter(|mark| mark.kind == MT_TELEPORTMAN);
            let mark = marks
                .find(|mark| level.sectors[level.subsectors[mark.subsector].sector].tag == tag);
            let mark = mark.expect("a teleporter has another end");
            (mark.x.to_int(), mark.y.to_int())
        };
        let lines = level.lines.iter().filter(|l| l.special == TELEPORTER);
        Walk {
            first,
            size,
            fits: [up, down],
            teleporters: lines
                .map(|l| (place(l.v1), place(l.v2), end(l.tag)))
                .collect(),
        }
    }

    fn index(&self, (x, y): Place) -> Option<usize> {
        assert!(
            x % STEP == 0 && y % STEP == 0,
            "{x},{y} is beside the places"
        );
        let (x, y) = ((x - self.first.0) / STEP, (y - self.first.1) / STEP);
        let inside = (0..self.size.0).contains(&x) && (0..self.size.1).contains(&y);
        inside.then_some((y * self.size.0 + x) as usize)
    }

    /// Whether one can step from one place to the next.
    fn step(&self, from: usize, to: usize) -> bool {
        self.fits.iter().any(|fits| match (fits[from], fits[to]) {
            (Some((z, _)), Some((floor, ceiling))) => floor - z <= CLIMB && ceiling - z >= HEIGHT,
            _ => false,
        })
    }

    /// The other end, if this step goes over the line of a teleporter from
    /// its front.
    fn teleported(&self, from: Place, to: Place) -> Option<Place> {
        // More than 0 on the left, which is the back.
        let side =
            |p: Place, a: Place, b: Place| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
        let over = self.teleporters.iter().find(|&&(a, b, _)| {
            side(from, a, b) <= 0
                && side(to, a, b) > 0
                && side(a, from, to).signum() * side(b, from, to).signum() <= 0
        });
        over.map(|&(_, _, end)| end)
    }

    /// All places one can get to from here.
    pub fn reach(&self, from: Place) -> BTreeSet<Place> {
        let mut reached = BTreeSet::from([from]);
        let mut waiting = vec![from];
        while let Some(place) = waiting.pop() {
            for (dx, dy) in [(STEP, 0), (-STEP, 0), (0, STEP), (0, -STEP)] {
                let mut next = (place.0 + dx, place.1 + dy);
                let (Some(a), Some(b)) = (self.index(place), self.index(next)) else {
                    continue;
                };
                if !self.step(a, b) {
                    continue;
                }
                if let Some(end) = self.teleported(place, next) {
                    next = end;
                }
                if reached.insert(next) {
                    waiting.push(next);
                }
            }
        }
        reached
    }
}
