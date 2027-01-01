//! Checks against the C game, using the shareware data file.
//!
//! The expected numbers were taken from linuxdoom-1.10 itself, by
//! stopping it in a debugger once it had loaded each map and folding
//! every field of its map structures into one hash.
//!
//! The data file is not part of this source. These tests look for
//! `doom1.wad` (version 1.9, 4196020 bytes) in the directory named by
//! `DOOMWADDIR`, then in this directory and the one above, and pass
//! with a note when it is not there.

use std::path::PathBuf;

use rustdoom::level::{Level, SlopeType};
use rustdoom::rdata::{Pictures, RenderData};
use rustdoom::wad::Wad;

fn shareware_wad() -> Option<Wad> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(dir) = std::env::var("DOOMWADDIR") {
        dirs.push(dir.into());
    }
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    dirs.push(here.clone());
    dirs.push(here.join(".."));
    dirs.push(here.join("../linuxdoom-1.10"));

    for dir in dirs {
        let path = dir.join("doom1.wad");
        match std::fs::metadata(&path) {
            Ok(meta) if meta.len() == 4196020 => {
                let mut wad = Wad::new();
                wad.add_file(&path).expect("doom1.wad should load");
                return Some(wad);
            }
            _ => continue,
        }
    }

    eprintln!("doom1.wad v1.9 not found: set DOOMWADDIR to run this test");
    None
}

/// 32 bit FNV-1a over 32 bit values, low byte first.
struct Hash(u32);

impl Hash {
    fn add(&mut self, value: i64) {
        let mut value = value as u32;
        for _ in 0..4 {
            self.0 = (self.0 ^ (value & 0xff)).wrapping_mul(16777619);
            value >>= 8;
        }
    }

    fn index(&mut self, value: Option<usize>) {
        self.add(value.map_or(-1, |v| v as i64));
    }
}

fn level_hash(level: &Level) -> u32 {
    let mut h = Hash(2166136261);

    for v in &level.vertexes {
        h.add(v.x.0 as i64);
        h.add(v.y.0 as i64);
    }
    for s in &level.sectors {
        h.add(s.floorheight.0 as i64);
        h.add(s.ceilingheight.0 as i64);
        h.add(s.lightlevel as i64);
        h.add(s.special as i64);
        h.add(s.tag as i64);
        h.add(s.floorpic as i64);
        h.add(s.ceilingpic as i64);
        h.add(s.lines.len() as i64);
        h.add(s.soundorg.x.0 as i64);
        h.add(s.soundorg.y.0 as i64);
        for side in s.blockbox {
            h.add(side as i64);
        }
        for &line in &s.lines {
            h.add(line as i64);
        }
    }
    for s in &level.sides {
        h.add(s.textureoffset.0 as i64);
        h.add(s.rowoffset.0 as i64);
        h.add(s.toptexture as i64);
        h.add(s.bottomtexture as i64);
        h.add(s.midtexture as i64);
        h.add(s.sector as i64);
    }
    for l in &level.lines {
        h.add(l.v1 as i64);
        h.add(l.v2 as i64);
        h.add(l.dx.0 as i64);
        h.add(l.dy.0 as i64);
        h.add(l.flags as i64);
        h.add(l.special as i64);
        h.add(l.tag as i64);
        h.add(match l.slopetype {
            SlopeType::Horizontal => 0,
            SlopeType::Vertical => 1,
            SlopeType::Positive => 2,
            SlopeType::Negative => 3,
        });
        h.add(l.sidenum[0] as i64);
        h.add(l.sidenum[1] as i64);
        for side in l.bbox {
            h.add(side.0 as i64);
        }
        h.index(l.frontsector);
        h.index(l.backsector);
    }
    for s in &level.subsectors {
        h.add(s.sector as i64);
        h.add(s.numlines as i64);
        h.add(s.firstline as i64);
    }
    for n in &level.nodes {
        h.add(n.x.0 as i64);
        h.add(n.y.0 as i64);
        h.add(n.dx.0 as i64);
        h.add(n.dy.0 as i64);
        for child in n.bbox {
            for side in child {
                h.add(side.0 as i64);
            }
        }
        h.add(n.children[0] as i64);
        h.add(n.children[1] as i64);
    }
    for s in &level.segs {
        h.add(s.v1 as i64);
        h.add(s.v2 as i64);
        h.add(s.offset.0 as i64);
        h.add(s.angle.0 as i64);
        h.add(s.sidedef as i64);
        h.add(s.linedef as i64);
        h.add(s.frontsector as i64);
        h.index(s.backsector);
    }

    h.0
}

/// What the C game holds after loading a map.
struct Expected {
    name: &'static str,
    vertexes: usize,
    sectors: usize,
    sides: usize,
    lines: usize,
    subsectors: usize,
    nodes: usize,
    segs: usize,
    bmapwidth: i32,
    bmapheight: i32,
    bmaporgx: i32,
    bmaporgy: i32,
    hash: u32,
}

const EXPECTED: [Expected; 3] = [
    Expected {
        name: "E1M1",
        vertexes: 467,
        sectors: 85,
        sides: 648,
        lines: 475,
        subsectors: 237,
        nodes: 236,
        segs: 732,
        bmapwidth: 36,
        bmapheight: 23,
        bmaporgx: -50855936,
        bmaporgy: -319291392,
        hash: 0xb1c5da95,
    },
    Expected {
        name: "E1M5",
        vertexes: 746,
        sectors: 143,
        sides: 1053,
        lines: 825,
        subsectors: 384,
        nodes: 383,
        segs: 1141,
        bmapwidth: 32,
        bmapheight: 26,
        bmaporgx: -147324928,
        bmaporgy: -48758784,
        hash: 0xc5d05243,
    },
    Expected {
        name: "E1M8",
        vertexes: 328,
        sectors: 74,
        sides: 511,
        lines: 333,
        subsectors: 177,
        nodes: 176,
        segs: 586,
        bmapwidth: 52,
        bmapheight: 56,
        bmaporgx: -190316544,
        bmaporgy: -31981568,
        hash: 0x8c3e0ed1,
    },
];

#[test]
fn the_wad_directory_reads() {
    let Some(wad) = shareware_wad() else { return };

    assert_eq!(wad.num_lumps(), 1264);
    assert_eq!(
        wad.lump_length(wad.get_num_for_name("PLAYPAL").unwrap()),
        14 * 768
    );
    assert_eq!(
        wad.lump_length(wad.get_num_for_name("colormap").unwrap()),
        34 * 256
    );
    assert!(
        wad.check_num_for_name("E2M1").is_none(),
        "shareware has one episode"
    );
    assert_eq!(
        &wad.lump_by_name("DEMO1").unwrap()[..1],
        &[109],
        "a version 1.9 demo"
    );
}

#[test]
fn maps_load_as_in_the_c_game() {
    let Some(wad) = shareware_wad() else { return };

    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };

    for want in &EXPECTED {
        let level = Level::load(&wad, want.name, &pictures).unwrap();
        let name = want.name;

        assert_eq!(level.vertexes.len(), want.vertexes, "{name} vertexes");
        assert_eq!(level.sectors.len(), want.sectors, "{name} sectors");
        assert_eq!(level.sides.len(), want.sides, "{name} sides");
        assert_eq!(level.lines.len(), want.lines, "{name} lines");
        assert_eq!(level.subsectors.len(), want.subsectors, "{name} subsectors");
        assert_eq!(level.nodes.len(), want.nodes, "{name} nodes");
        assert_eq!(level.segs.len(), want.segs, "{name} segs");
        assert_eq!(
            level.blockmap.width, want.bmapwidth,
            "{name} blockmap width"
        );
        assert_eq!(
            level.blockmap.height, want.bmapheight,
            "{name} blockmap height"
        );
        assert_eq!(level.blockmap.orgx.0, want.bmaporgx, "{name} blockmap x");
        assert_eq!(level.blockmap.orgy.0, want.bmaporgy, "{name} blockmap y");
        assert_eq!(level_hash(&level), want.hash, "{name} structures");
    }
}

#[test]
fn every_map_loads() {
    let Some(wad) = shareware_wad() else { return };

    let data = RenderData::new(&wad).unwrap();
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };

    for map in 1..=9 {
        let name = rustdoom::level::map_lump_name(1, map, false);
        let level = Level::load(&wad, &name, &pictures).unwrap();
        assert!(!level.things.is_empty(), "{name} has things");
        assert_eq!(
            level.reject.len(),
            (level.sectors.len() * level.sectors.len() + 7) / 8,
            "{name} reject table"
        );
    }
}

/// Folds the texture tables into one number, as was done in the C game.
fn render_data_hash(data: &RenderData) -> u32 {
    let mut h = Hash(2166136261);

    for t in &data.textures {
        h.add(t.width as i64);
        h.add(t.height as i64);
        h.add(t.patches.len() as i64);
        for p in &t.patches {
            h.add(p.originx as i64);
            h.add(p.originy as i64);
            h.add(p.patch as i64);
        }
        h.add(t.widthmask as i64);
        h.add(t.heightfixed.0 as i64);
        h.add(t.compositesize as i64);
        for x in 0..t.width as usize {
            h.add(t.columnlump[x] as i64);
            h.add(t.columnofs[x] as i64);
        }
    }
    for value in [
        data.firstflat,
        data.lastflat,
        data.numflats,
        data.firstspritelump,
        data.lastspritelump,
        data.numspritelumps,
    ] {
        h.add(value as i64);
    }
    for list in [&data.spritewidth, &data.spriteoffset, &data.spritetopoffset] {
        for value in list {
            h.add(value.0 as i64);
        }
    }

    h.0
}

#[test]
fn render_data_loads_as_in_the_c_game() {
    let Some(wad) = shareware_wad() else { return };
    let data = RenderData::new(&wad).unwrap();

    assert_eq!(data.textures.len(), 125);
    assert_eq!(data.numflats, 56);
    assert_eq!(data.numspritelumps, 483);
    assert_eq!(data.colormaps.len(), 34 * 256);
    assert_eq!(render_data_hash(&data), 0xfd32f6d8);
}

/// Where patches overlap in a texture its columns are built from them.
/// The pixels of all 79 such textures match the ones the C game builds.
#[test]
fn composites_build_as_in_the_c_game() {
    let Some(wad) = shareware_wad() else { return };
    let mut data = RenderData::new(&wad).unwrap();

    let mut h = Hash(2166136261);
    let mut count = 0;
    for tex in 0..data.textures.len() {
        let size = data.textures[tex].compositesize as usize;
        if size == 0 {
            continue;
        }
        let pixels = data.composite(&wad, tex as i32);
        let one = pixels[..size]
            .iter()
            .fold(2166136261u32, |h, &b| (h ^ b as u32).wrapping_mul(16777619));
        h.add(tex as i64);
        h.add(size as i64);
        h.add(one as i64);
        count += 1;
    }

    assert_eq!(count, 79);
    assert_eq!(h.0, 0xf44806e7);
}
