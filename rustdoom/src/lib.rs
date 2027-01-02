//! A Rust rewrite of DOOM, following the linuxdoom-1.10 source in
//! `../linuxdoom-1.10`.
//!
//! The game is deterministic: its demos are recordings of the player's
//! input only, and play back correctly only when every calculation
//! comes out exactly as in the original. So the code here keeps the
//! original's arithmetic, including 32-bit wraparound, and its tables
//! and quirks, while replacing its global variables and pointers with
//! owned data and indices.
//!
//! What is here so far:
//!
//! - [`fixed`]: 16.16 fixed-point numbers (`m_fixed.c`)
//! - [`angle`] and [`tables`]: binary angles and the trigonometry
//!   tables (`tables.c`)
//! - [`random`]: the random number table (`m_random.c`)
//! - [`bbox`]: bounding boxes (`m_bbox.c`)
//! - [`info`]: the tables of states and kinds of things (`info.c`)
//! - [`wad`]: reading WAD files (`w_wad.c`)
//! - [`addons`]: maps from other WAD files (`-file` in `d_main.c`)
//! - [`rdata`]: wall textures, flats and light tables (`r_data.c`)
//! - [`level`]: loading a map (`p_setup.c`)
//! - [`play`]: the play simulation, everything that happens in a
//!   level (`p_*.c`)
//! - [`render`]: drawing the view (`r_main.c`, `r_bsp.c`, `r_segs.c`,
//!   `r_plane.c`, `r_things.c`, `r_draw.c`)
//! - [`game`]: the game around the levels (`g_game.c`)
//! - [`intermission`] and [`finale`]: the screens between and after
//!   the levels (`wi_stuff.c`, `f_finale.c`)
//! - [`menu`]: the menus (`m_menu.c`)
//! - [`status_bar`], [`hud`] and [`automap`]: what is drawn over and
//!   below the view (`st_stuff.c`, `hu_stuff.c`, `am_map.c`)
//! - [`sounds`]: the tables of sounds and music (`sounds.c`), the sound
//!   channels and the mixer (`s_sound.c`, `i_sound.c`)
//! - [`music`]: which song plays, and what can play it (`s_sound.c`,
//!   `i_music.c`)
//! - [`net`]: the network game (`d_net.c`, `i_net.c`)
//! - [`misc`]: the settings file (`m_misc.c`)
//! - [`video`] and [`wipe`]: drawing pictures and the melt between
//!   screens (`v_video.c`, `f_wipe.c`)
//! - [`doom`]: a tic and a frame of everything (`d_main.c`)
//! - [`pace`]: when tics are run and frames are drawn
//! - [`mapmaker`]: makes maps out of a text that describes them. The
//!   game does not need it

pub mod addons;
pub mod angle;
pub mod automap;
pub mod bbox;
pub mod doom;
pub mod finale;
pub mod fixed;
pub mod game;
pub mod hud;
pub mod info;
pub mod intermission;
pub mod level;
pub mod mapmaker;
pub mod menu;
pub mod misc;
pub mod music;
pub mod net;
pub mod pace;
pub mod play;
pub mod random;
pub mod rdata;
pub mod render;
pub mod status_bar;
pub mod tables;
pub mod wad;
pub mod wipe;

mod random_data;
pub mod sounds;
mod tables_data;
pub mod video;
