//! The network game, after `d_net.c` and `i_net.c`: two to four
//! computers that send each other what their players do and all work out
//! the same game from it. It speaks to the C game in
//! `../linuxdoom-1.10` as well as to itself.
//!
//! - [`game`]: who sends which commands when, and when a tic is run
//! - [`setup`]: what is played, as the first player says
//! - [`play`]: the whole game as one of several
//! - [`players`]: what a tic of the game does for a network game
//! - [`packet`]: the bytes of a packet
//! - [`running`]: a game under way, and its end
//! - [`session`]: the network as the menus use it
//! - [`udp`]: the way the packets go
//! - [`lobby`]: how players find each other, which the C game does not do

pub mod game;
pub mod lobby;
pub mod packet;
pub mod play;
pub mod players;
pub mod running;
pub mod session;
pub mod setup;
pub mod udp;
