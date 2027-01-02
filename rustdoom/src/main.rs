//! A small tool for looking into WAD files with the code so far.
//!
//!     rustdoom lumps doom1.wad         list the lumps
//!     rustdoom map doom1.wad E1M1      summarize a map
//!     rustdoom shot doom1.wad E1M1 out.ppm
//!                                      draw the player's view at the
//!                                      start of a map, or at the end
//!                                      of a demo (DEMO1), into a
//!                                      picture file
//!     rustdoom trace doom1.wad DEMO1   play a demo and write the state
//!                                      after each tic

use std::process::ExitCode;

use rustdoom::level::Level;
use rustdoom::play::demo::Demo;
use rustdoom::play::{GameMode, GameSettings, Skill, World};
use rustdoom::rdata::{Pictures, RenderData};
use rustdoom::render::{Renderer, SCREENHEIGHT, SCREENWIDTH};
use rustdoom::wad::{lump_name_str, Wad, WadError};

fn usage() -> ExitCode {
    eprintln!("usage: rustdoom lumps <file.wad>");
    eprintln!("       rustdoom map <file.wad> <map name, such as E1M1>");
    eprintln!("       rustdoom shot <file.wad> <map name or demo lump> <picture.ppm>");
    eprintln!("       rustdoom trace <file.wad> <demo lump, such as DEMO1>");
    ExitCode::from(2)
}

fn lumps(path: &str) -> Result<(), WadError> {
    let mut wad = Wad::new();
    wad.add_file(path)?;

    for lump in 0..wad.num_lumps() {
        println!(
            "{:5}  {:<8}  {:8}",
            lump,
            lump_name_str(wad.lump_name(lump)),
            wad.lump_length(lump)
        );
    }
    Ok(())
}

fn map(path: &str, name: &str) -> Result<(), WadError> {
    let mut wad = Wad::new();
    wad.add_file(path)?;
    let data = RenderData::new(&wad)?;
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };
    let level = Level::load(&wad, name, &pictures)?;

    println!("{}", name.to_ascii_uppercase());
    println!("  vertexes    {}", level.vertexes.len());
    println!("  lines       {}", level.lines.len());
    println!("  sides       {}", level.sides.len());
    println!("  sectors     {}", level.sectors.len());
    println!("  segs        {}", level.segs.len());
    println!("  subsectors  {}", level.subsectors.len());
    println!("  nodes       {}", level.nodes.len());
    println!("  things      {}", level.things.len());
    println!("  textures    {} in the WAD", data.textures.len());
    println!(
        "  blockmap    {} x {} squares from ({}, {})",
        level.blockmap.width,
        level.blockmap.height,
        level.blockmap.orgx.to_int(),
        level.blockmap.orgy.to_int()
    );
    Ok(())
}

/// Plays a demo and writes the state after each tic, in the format of
/// the C game's `-trace`.
fn trace(path: &str, name: &str) -> Result<(), WadError> {
    let mut wad = Wad::new();
    wad.add_file(path)?;
    let data = RenderData::new(&wad)?;
    let pictures = Pictures {
        wad: &wad,
        data: &data,
    };

    let demo = Demo::parse(wad.lump_by_name(name)?, game_mode(&wad)).map_err(WadError::BadLump)?;
    let mut world = World::new(&wad, &pictures, demo.settings)?;

    for (gametic, cmds) in demo.tics.iter().enumerate() {
        world.run_demo_tic(cmds);
        println!("{}", world.trace_line(gametic as i32));
    }

    for (what, leveltime) in &world.unported {
        eprintln!("not written yet: {what}, first wanted at tic {leveltime}");
    }
    Ok(())
}

/// The episode and map of a name such as E1M1.
fn map_numbers(name: &str) -> Option<(i32, i32)> {
    match name.to_ascii_uppercase().as_bytes() {
        [b'E', e @ b'1'..=b'9', b'M', m @ b'1'..=b'9'] => {
            Some(((e - b'0') as i32, (m - b'0') as i32))
        }
        _ => None,
    }
}

/// The registered and the retail game have a map the shareware game
/// lacks.
fn game_mode(wad: &Wad) -> GameMode {
    if wad.check_num_for_name("E2M1").is_some() {
        GameMode::Registered
    } else {
        GameMode::Shareware
    }
}

/// Draws the view of the player with things and weapon, at the start
/// of a map or at the end of a demo, and writes it as a PPM picture in
/// the game's colors.
fn shot(path: &str, name: &str, out: &str) -> Result<(), WadError> {
    let mut wad = Wad::new();
    wad.add_file(path)?;
    let mut data = RenderData::new(&wad)?;

    // A map by its name, or a demo played to its end.
    let mut world = if let Some((episode, map)) = map_numbers(name) {
        let settings = GameSettings::single_player(game_mode(&wad), Skill::Medium, episode, map);
        World::new(
            &wad,
            &Pictures {
                wad: &wad,
                data: &data,
            },
            settings,
        )?
    } else {
        let demo =
            Demo::parse(wad.lump_by_name(name)?, game_mode(&wad)).map_err(WadError::BadLump)?;
        let pictures = Pictures {
            wad: &wad,
            data: &data,
        };
        let mut world = World::new(&wad, &pictures, demo.settings)?;
        for cmds in &demo.tics {
            world.run_demo_tic(cmds);
        }
        world
    };

    let player = world.settings.consoleplayer;
    let view = world.view(player);
    let scene = world.scene(player);

    let mut renderer = Renderer::new(&wad, &data)?;
    renderer.set_view_size(11, 0);
    let mut screen = vec![0u8; SCREENWIDTH * SCREENHEIGHT];
    renderer.render_player_view(
        &mut world.level,
        &wad,
        &mut data,
        &view,
        &scene,
        &mut screen,
    );

    let palette = wad
        .lump_by_name("PLAYPAL")?
        .first_chunk::<768>()
        .ok_or_else(|| WadError::BadLump("PLAYPAL is too short".to_string()))?;
    let mut picture = format!("P6\n{SCREENWIDTH} {SCREENHEIGHT}\n255\n").into_bytes();
    for &pixel in &screen {
        picture.extend_from_slice(&palette[pixel as usize * 3..pixel as usize * 3 + 3]);
    }
    std::fs::write(out, picture)
        .map_err(|err| WadError::BadLump(format!("could not write {out}: {err}")))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();

    let result = match args[..] {
        ["lumps", path] => lumps(path),
        ["map", path, name] => map(path, name),
        ["shot", path, name, out] => shot(path, name, out),
        ["trace", path, name] => trace(path, name),
        _ => return usage(),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Error: {err}");
            ExitCode::FAILURE
        }
    }
}
