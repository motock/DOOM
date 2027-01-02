//! The command line of the program. It needs nothing of SDL, so that it
//! is tested without (`tests/sdl_options.rs`).

use std::ffi::{c_int, OsString};
use std::path::{Path, PathBuf};

use rustdoom::net::udp::DOOMPORT;

/// What only a network game can be started with.
pub const NET_OPTIONS: [&str; 7] = [
    "-port",
    "-dup",
    "-extratic",
    "-deathmatch",
    "-altdeath",
    "-nomonsters",
    "-respawn",
];

/// The variable that names the home directory. Programs on Windows may
/// be given a `HOME` too, by some shells and not by others, and the
/// settings should not depend on how the game is started.
const HOME: &str = if cfg!(windows) { "USERPROFILE" } else { "HOME" };

/// What the command line asked for.
#[derive(Default)]
pub struct Options {
    pub iwad: Option<PathBuf>,
    /// The files of maps to add, in this order.
    pub files: Vec<PathBuf>,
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
    pub net: Option<NetOptions>,
}

/// What `-net` and the options that go with it asked for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NetOptions {
    /// The number of this player, from 1.
    pub player: i32,
    /// The names of the other computers.
    pub others: Vec<String>,
    pub port: u16,
    pub dup: i32,
    pub extratic: bool,
    /// 0 for none, 1 for deathmatch, 2 for the later rules.
    pub deathmatch: i32,
    pub nomonsters: bool,
    pub respawn: bool,
}

impl Default for NetOptions {
    fn default() -> NetOptions {
        NetOptions {
            player: 1,
            others: Vec::new(),
            port: DOOMPORT,
            dup: 1,
            extratic: false,
            deathmatch: 0,
            nomonsters: false,
            respawn: false,
        }
    }
}

impl Options {
    /// Reads the words that follow the name of the program.
    pub fn parse(args: impl Iterator<Item = String>) -> Result<Options, String> {
        let mut args = args.peekable();
        let mut options = Options::default();
        let mut net = NetOptions::default();
        // The last option that means nothing without -net.
        let mut needs_net = None;
        let number = |args: &mut dyn Iterator<Item = String>, option: &str| {
            args.next()
                .and_then(|value| value.parse::<i32>().ok())
                .ok_or(format!("{option} needs a number"))
        };
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "-net" => {
                    net.player = number(&mut args, "-net")?;
                    // parse player number and host list
                    while let Some(other) = args.next_if(|arg| !arg.starts_with('-')) {
                        net.others.push(other);
                    }
                    options.net = Some(NetOptions::default());
                }
                "-port" => {
                    let port = number(&mut args, "-port")?;
                    net.port = u16::try_from(port).map_err(|_| "-port takes 0 to 65535")?;
                }
                "-dup" => net.dup = number(&mut args, "-dup")?,
                "-extratic" => net.extratic = true,
                "-deathmatch" => net.deathmatch = 1,
                "-altdeath" => net.deathmatch = 2,
                "-nomonsters" => net.nomonsters = true,
                "-respawn" => net.respawn = true,
                "-iwad" => {
                    let file = args.next().ok_or("-iwad needs a file")?;
                    options.iwad = Some(PathBuf::from(file));
                }
                "-file" => {
                    // the parms after p are wadfile names, until end of
                    // parms or another - preceded parm
                    let before = options.files.len();
                    while let Some(file) = args.next_if(|arg| !arg.starts_with('-')) {
                        options.files.push(PathBuf::from(file));
                    }
                    if options.files.len() == before {
                        return Err("-file needs a file".to_string());
                    }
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
            if NET_OPTIONS.contains(&arg.as_str()) {
                needs_net = Some(arg);
            }
        }
        if options.net.is_some() {
            if options.playdemo.is_some() {
                return Err("-playdemo and -net do not go together".to_string());
            }
            options.net = Some(net);
        } else if let Some(option) = needs_net {
            return Err(format!("{option} needs -net"));
        }
        Ok(options)
    }

    /// The file of the settings (`basedefault`). `variable` looks up a
    /// variable of the environment. Without a home directory the
    /// settings are not kept.
    pub fn settings_file(&self, variable: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
        self.config.clone().or_else(|| {
            variable(HOME)
                .filter(|home| !home.is_empty())
                .map(|home| Path::new(&home).join(".doomrc"))
        })
    }
}
