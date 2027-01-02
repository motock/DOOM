//! When tics are run and frames are drawn. The tics come 35 times a
//! second (`I_GetTime` and `TryRunTics`), the frames as often as the
//! display shows one, so a frame is drawn for a moment between two
//! tics.
//!
//! All times are in microseconds, of a clock that only goes forward and
//! that whoever calls reads: nothing here waits.

use crate::fixed::{Fixed, FRACUNIT};

/// `TICRATE`
const TICRATE: u64 = 35;
const SECOND: u64 = 1_000_000;

/// The most tics that are run in one go. After a longer halt the game
/// does not catch up.
pub const MOSTTICS: i32 = 35;

/// Where the clock is between the tics.
///
/// The times in here are counted 35 times as fast, so that a tic is a
/// whole number of them, a million, and nothing is lost by rounding.
#[derive(Clone, Debug)]
pub struct Pace {
    /// When the last tic that was run was due.
    last: u64,
    /// Whether the last frame was at the end of its way, and the next
    /// tic was not there yet.
    held: bool,
}

impl Pace {
    pub fn new(now: u64) -> Pace {
        Pace {
            last: now * TICRATE,
            held: false,
        }
    }

    /// Goes on from now, as if a tic had just been due: after a halt.
    pub fn restart(&mut self, now: u64) {
        *self = Pace::new(now);
    }

    /// How many tics are to be run now, in a game that waits for nobody.
    /// They count as run.
    pub fn due(&mut self, now: u64) -> i32 {
        let tics = (now * TICRATE).saturating_sub(self.last) / SECOND;
        if tics > MOSTTICS as u64 {
            self.restart(now);
            return MOSTTICS;
        }
        self.last += tics * SECOND;
        tics as i32
    }

    /// Says that so many tics were run now, in a game where the others
    /// have a say in that.
    ///
    /// If they came when they were due, it goes on from there. If they
    /// were late, a frame has stood still already, and the way to the
    /// next begins now: to begin it earlier would skip a part. If they
    /// were early it begins now too, for a tic is not shown before it
    /// is there.
    pub fn ran(&mut self, now: u64, tics: i32) {
        if tics <= 0 {
            return;
        }
        let due = self.last + tics as u64 * SECOND;
        if self.held || !(due..due + SECOND).contains(&(now * TICRATE)) {
            self.restart(now);
        } else {
            self.last = due;
        }
    }

    /// How much of the way from the tic before the last one to the last
    /// is done now. It stays at 1 when the next tic does not come: where
    /// things would go then is not known.
    pub fn fraction(&mut self, now: u64) -> Fixed {
        let since = (now * TICRATE).saturating_sub(self.last).min(SECOND);
        self.held = since == SECOND;
        Fixed((since * FRACUNIT.0 as u64 / SECOND) as i32)
    }
}

/// Keeps the frames from coming faster than the display can show them,
/// where drawing one does not wait for it.
#[derive(Clone, Debug)]
pub struct Limit {
    /// The time for a frame.
    period: u64,
    next: u64,
}

impl Limit {
    /// For a display that shows `rate` frames a second. One that does
    /// not say, with 0 or less, is taken to show 60. With `waits`, each
    /// frame waits for the display already, and this is only for when
    /// it does not do so after all, as behind another window.
    pub fn new(rate: i32, waits: bool) -> Limit {
        let rate = if rate > 0 { rate as u64 } else { 60 };
        let rate = if waits { rate * 2 } else { rate };
        Limit {
            period: SECOND / rate,
            next: 0,
        }
    }

    /// Says that a frame was drawn, and how long to wait for the next.
    pub fn drawn(&mut self, now: u64) -> u64 {
        // It is counted from when the last one was due, so that one that
        // was a little late is not missed in the end, but no more than
        // one is made up for.
        let earliest = now.saturating_sub(self.period);
        self.next = (self.next + self.period).clamp(earliest, now + self.period);
        self.next.saturating_sub(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Frames at a rate for some seconds: how many tics came with each,
    /// and how far the game was shown to be, in tics.
    fn show(rate: u64, seconds: u64) -> Vec<(i32, f64)> {
        let mut pace = Pace::new(12_345);
        let mut tics = 0;
        (1..=rate * seconds)
            .map(|frame| {
                let now = 12_345 + frame * SECOND / rate;
                let due = pace.due(now);
                tics += due;
                let fraction = pace.fraction(now).0 as f64 / FRACUNIT.0 as f64;
                (due, tics as f64 + fraction)
            })
            .collect()
    }

    /// Checks that the game goes on by the same amount in each frame.
    fn is_even(rate: u64) {
        let frames = show(rate, 10);
        let step = 35.0 / rate as f64;
        for pair in frames.windows(2) {
            let moved = pair[1].1 - pair[0].1;
            assert!((moved - step).abs() < 0.001, "{moved} at {rate}");
        }
        let tics: i32 = frames.iter().map(|frame| frame.0).sum();
        assert_eq!(tics, 350, "at {rate}");
    }

    #[test]
    fn the_game_goes_on_evenly_at_60_frames() {
        is_even(60);
    }

    #[test]
    fn the_game_goes_on_evenly_at_240_frames() {
        is_even(240);
        assert!(show(240, 10).iter().all(|frame| frame.0 <= 1));
    }

    #[test]
    fn the_game_is_not_slower_at_30_frames() {
        is_even(30);
        assert!(show(30, 10).iter().all(|frame| (1..=2).contains(&frame.0)));
    }

    #[test]
    fn a_long_halt_is_not_caught_up_with() {
        let mut pace = Pace::new(0);
        assert_eq!(pace.due(SECOND), 35);
        assert_eq!(pace.due(10 * SECOND), MOSTTICS);
        assert_eq!(pace.fraction(10 * SECOND), Fixed::ZERO);
        assert_eq!(pace.due(10 * SECOND + 28_571), 0);
        assert_eq!(pace.due(10 * SECOND + 28_572), 1);
    }

    #[test]
    fn a_clock_that_stands_still_runs_nothing() {
        let mut pace = Pace::new(5000);
        assert_eq!(pace.due(5000), 0);
        assert_eq!(pace.due(4000), 0);
        assert_eq!(pace.fraction(4000), Fixed::ZERO);
    }

    #[test]
    fn a_game_that_waits_is_held_at_its_last_tic() {
        let mut pace = Pace::new(0);
        assert!(pace.fraction(28_571) < FRACUNIT);
        assert_eq!(pace.fraction(28_572), FRACUNIT);
        assert_eq!(pace.fraction(5 * SECOND), FRACUNIT);
    }

    #[test]
    fn tics_of_others_in_time_go_on_evenly() {
        let mut pace = Pace::new(0);
        // Seen by the frame after they came.
        pace.ran(30_000, 1);
        let wanted = (30_000 * TICRATE - SECOND) * 65536 / SECOND;
        assert_eq!(pace.fraction(30_000), Fixed(wanted as i32));
        pace.ran(60_000, 1);
        let wanted = (60_000 * TICRATE - 2 * SECOND) * 65536 / SECOND;
        assert_eq!(pace.fraction(60_000), Fixed(wanted as i32));
    }

    #[test]
    fn two_tics_of_others_in_time_go_on_evenly() {
        let mut pace = Pace::new(0);
        pace.ran(60_000, 2);
        let wanted = (60_000 * TICRATE - 2 * SECOND) * 65536 / SECOND;
        assert_eq!(pace.fraction(60_000), Fixed(wanted as i32));
    }

    #[test]
    fn a_tic_of_others_after_a_frame_that_stood_still_begins_its_way() {
        let mut pace = Pace::new(0);
        assert_eq!(pace.fraction(29_000), FRACUNIT);
        pace.ran(30_000, 1);
        assert_eq!(pace.fraction(30_000), Fixed::ZERO);
        // The next is due a whole tic after that.
        assert!(pace.fraction(58_571) < FRACUNIT);
        assert_eq!(pace.fraction(58_572), FRACUNIT);
    }

    #[test]
    fn tics_of_others_much_too_late_or_early_begin_their_way() {
        for (now, tics) in [(200_000, 1), (10_000, 1), (30_000, 2)] {
            let mut pace = Pace::new(0);
            pace.ran(now, tics);
            assert_eq!(pace.fraction(now), Fixed::ZERO, "{tics} at {now}");
        }
    }

    #[test]
    fn no_tics_of_others_change_nothing() {
        let mut pace = Pace::new(0);
        pace.ran(14_286, 0);
        assert_eq!(pace.fraction(14_286).0 / 100, 327);
    }

    #[test]
    fn frames_are_drawn_at_the_rate_of_the_display() {
        let mut limit = Limit::new(60, false);
        let mut now = 1000;
        for _ in 0..600 {
            // What drawing takes, and a wait that is a bit too long.
            now += 700;
            now += limit.drawn(now) + 300;
        }
        assert!((9_990_000..10_030_000).contains(&now), "{now}");
    }

    #[test]
    fn a_frame_that_takes_too_long_is_not_waited_for() {
        let mut limit = Limit::new(60, false);
        limit.drawn(0);
        assert_eq!(limit.drawn(25_000), 8332);
        assert_eq!(limit.drawn(50_000), 0);
        // After a halt, no more than one is made up for.
        assert_eq!(limit.drawn(SECOND), 0);
        assert_eq!(limit.drawn(SECOND), 0);
        assert_eq!(limit.drawn(SECOND), 16_666);
    }

    #[test]
    fn a_display_that_says_no_rate_shows_60() {
        for rate in [0, -1] {
            assert_eq!(Limit::new(rate, false).drawn(0), 16_666);
        }
    }

    #[test]
    fn frames_that_wait_for_the_display_are_not_held_up() {
        let mut limit = Limit::new(60, true);
        limit.drawn(0);
        for frame in 1..100 {
            assert_eq!(limit.drawn(frame * 16_666), 0);
        }
        let mut now = 2 * SECOND;
        for _ in 0..120 {
            now += limit.drawn(now);
        }
        assert!((2_980_000..3_020_000).contains(&now), "{now}");
    }
}
