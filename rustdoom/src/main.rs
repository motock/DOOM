//! A small tool for looking into WAD files with the code so far.
//!
//!     rustdoom lumps doom1.wad         list the lumps
//!     rustdoom map doom1.wad E1M1      summarize a map

use std::process::ExitCode;

use rustdoom::level::Level;
use rustdoom::rdata::{Pictures, RenderData};
use rustdoom::wad::{lump_name_str, Wad, WadError};

fn usage() -> ExitCode {
    eprintln!("usage: rustdoom lumps <file.wad>");
    eprintln!("       rustdoom map <file.wad> <map name, such as E1M1>");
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

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();

    let result = match args[..] {
        ["lumps", path] => lumps(path),
        ["map", path, name] => map(path, name),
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
