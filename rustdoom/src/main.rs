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
//!     rustdoom timedemo doom1.wad DEMO1 [4]
//!                                      play a demo as fast as it goes,
//!                                      draw a frame for each tic, or
//!                                      so many, and tell how many that
//!                                      were a second
//!     rustdoom compile doom1.wad arena.txt arena.wad
//!                                      make a map out of a text
//!
//! `-file maps.wad...` at the end of `map`, `shot` and `trace` adds the maps of
//! other WAD files, which take the place of the game's.

use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use rustdoom::addons::add_maps;
use rustdoom::doom::Doom;
use rustdoom::fixed::{Fixed, FRACUNIT};
use rustdoom::level::{map_numbers, Level};
use rustdoom::mapmaker;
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
    eprintln!("       rustdoom timedemo <file.wad> <demo lump> [frames for each tic]");
    eprintln!("       rustdoom compile <file.wad> <map.txt> <map.wad>");
    eprintln!("map, shot and trace may end in: -file <maps.wad>...");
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

/// The WAD file of the game with the maps of the others on top.
fn open(path: &str, files: &[&str]) -> Result<Wad, WadError> {
    let mut wad = Wad::new();
    wad.add_file(path)?;
    if !files.is_empty() {
        let pictures = RenderData::new(&wad)?;
        let mode = game_mode(&wad);
        for file in files {
            add_maps(&mut wad, &pictures, mode, Path::new(file))?;
        }
    }
    Ok(wad)
}

fn map(path: &str, name: &str, files: &[&str]) -> Result<(), WadError> {
    let wad = open(path, files)?;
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
fn trace(path: &str, name: &str, files: &[&str]) -> Result<(), WadError> {
    let wad = open(path, files)?;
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

/// Plays a demo as fast as it goes and draws a frame for each tic, as
/// the C game's `-timedemo` does, or `each` frames, which show how
/// things move from tic to tic. Nothing is shown, and the screens do not
/// melt, so that the time is that of the game alone.
fn timedemo(path: &str, name: &str, each: u8) -> Result<(), WadError> {
    let wad = open(path, &[])?;
    let mut doom = Doom::new(&wad, game_mode(&wad))?;
    doom.play_demo(name)?;

    let mut tics = 0;
    let mut frames = 0;
    let began = Instant::now();
    loop {
        doom.tick()?;
        if doom.quit {
            break;
        }
        tics += 1;
        doom.wipegamestate = Some(doom.game.state);
        for frame in 1..=each as i32 {
            doom.display_at(Fixed(frame * FRACUNIT.0 / each as i32))?;
            frames += 1;
        }
    }
    let seconds = began.elapsed().as_secs_f64();
    let rate = frames as f64 / seconds;
    println!("{tics} tics, {frames} frames in {seconds:.3} seconds: {rate:.0} frames a second");
    Ok(())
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
fn shot(path: &str, name: &str, out: &str, files: &[&str]) -> Result<(), WadError> {
    let wad = open(path, files)?;
    let mut data = RenderData::new(&wad)?;

    // A map by its name, or a demo played to its end.
    let mut world = if let Some((episode, map)) = map_numbers(name, false) {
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

/// Makes a file with a map out of a text, with the pictures of a game.
fn compile(path: &str, text: &str, out: &str) -> Result<(), WadError> {
    let wad = open(path, &[])?;
    let source = std::fs::read_to_string(text).map_err(|err| WadError::Io(text.into(), err))?;
    let map = mapmaker::compile(&source, &wad, &RenderData::new(&wad)?, game_mode(&wad))
        .map_err(|err| WadError::BadLump(format!("{text}: {err}")))?;
    std::fs::write(out, map)
        .map_err(|err| WadError::BadLump(format!("could not write {out}: {err}")))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();

    // What follows -file are files, to the end.
    let (args, files) = match args.iter().position(|&arg| arg == "-file") {
        Some(at) if at + 1 == args.len() => return usage(),
        Some(at) => (&args[..at], &args[at + 1..]),
        None => (&args[..], &[][..]),
    };

    let result = match *args {
        ["lumps", path] if files.is_empty() => lumps(path),
        ["compile", path, text, out] if files.is_empty() => compile(path, text, out),
        ["map", path, name] => map(path, name, files),
        ["shot", path, name, out] => shot(path, name, out, files),
        ["trace", path, name] => trace(path, name, files),
        ["timedemo", path, name] if files.is_empty() => timedemo(path, name, 1),
        ["timedemo", path, name, each] if files.is_empty() => match each.parse() {
            Ok(each) if each > 0 => timedemo(path, name, each),
            _ => return usage(),
        },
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
