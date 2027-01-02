//! The network game, after `d_net.c` and `i_net.c`: two to four
//! computers that send each other what their players do and all work out
//! the same game from it. It speaks to the C game in
//! `../linuxdoom-1.10` as well as to itself.
//!
//! - [`packet`]: the bytes of a packet

pub mod packet;
