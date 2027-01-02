//! Finding each other before a network game: one player hosts, and the
//! others join him and know nothing but his address. When all are
//! there, each of them has what `-net` would have told it, and the
//! packets of the game itself take over. The C game knows nothing of
//! this, so such a game is for this one only.
//!
//! - [`packet`]: the bytes of the packets
//! - [`who`]: names of players and WAD files

pub mod packet;
pub mod who;
