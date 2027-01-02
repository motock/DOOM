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
//! - [`udp`]: the way the packets go

pub mod game;
pub mod packet;
pub mod play;
pub mod players;
pub mod running;
pub mod setup;
pub mod udp;
