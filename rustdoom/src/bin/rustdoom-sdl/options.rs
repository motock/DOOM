//! The command line of the program. It needs nothing of SDL, so that it
//! is tested without (`tests/sdl_options.rs`).

use std::ffi::c_int;
use std::path::PathBuf;

/// What the command line asked for.
#[derive(Default)]
pub struct Options {
    pub iwad: Option<PathBuf>,
    pub multiply: Option<c_int>,
    pub fullscreen: bool,
    pub skill: Option<i32>,
    pub warp: Option<(i32, i32)>,
    pub playdemo: Option<String>,
    pub frames: Option<u32>,
    pub nosound: bool,
    pub nomusic: bool,
    pub config: Option<PathBuf>,
    pub nomouse: bool,
    pub devparm: bool,
}

impl Options {
    /// Reads the words that follow the name of the program.
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Options, String> {
        let mut options = Options::default();
        let number = |args: &mut dyn Iterator<Item = String>, option: &str| {
            args.next()
                .and_then(|value| value.parse::<i32>().ok())
                .ok_or(format!("{option} needs a number"))
        };
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "-iwad" => {
                    let file = args.next().ok_or("-iwad needs a file")?;
                    options.iwad = Some(PathBuf::from(file));
                }
                "-1" => options.multiply = Some(1),
                "-2" => options.multiply = Some(2),
                "-3" => options.multiply = Some(3),
                "-4" => options.multiply = Some(4),
                "-fullscreen" => options.fullscreen = true,
                "-skill" => options.skill = Some(number(&mut args, "-skill")?),
                "-warp" => {
                    let episode = number(&mut args, "-warp")?;
                    let map = number(&mut args, "-warp")?;
                    options.warp = Some((episode, map));
                }
                "-playdemo" => {
                    options.playdemo = Some(args.next().ok_or("-playdemo needs a lump")?);
                }
                "-frames" => {
                    let frames = number(&mut args, "-frames")?;
                    let frames = u32::try_from(frames).map_err(|_| "-frames takes 0 or more")?;
                    options.frames = Some(frames);
                }
                "-nosound" => options.nosound = true,
                "-nomusic" => options.nomusic = true,
                "-config" => {
                    let file = args.next().ok_or("-config needs a file")?;
                    options.config = Some(PathBuf::from(file));
                }
                "-nomouse" => options.nomouse = true,
                "-devparm" => options.devparm = true,
                other => return Err(format!("unknown option {other}")),
            }
        }
        Ok(options)
    }
}
