//! A fixed-rate simulation clock (slice 02.2, issue #205).
//!
//! Running shards (and, later, contested nodes) step at `TICK_HZ`. The
//! main loop asks how many ticks are due since it last looked, so a slow
//! frame catches up instead of slowing the simulation, and asks how long
//! to wait for the next one, so it can sleep in `event::poll` until then.

use std::time::{Duration, Instant};

/// Simulation ticks per second: inside the 10 to 20 Hz the design asks for.
pub const TICK_HZ: u32 = 10;
/// The most ticks one call will hand out. After a long stall (a
/// suspended terminal, a debugger) the simulation skips ahead rather than
/// grinding through minutes of backlog in one frame.
const MAX_CATCH_UP: u32 = TICK_HZ * 2;

pub struct Ticker {
    period: Duration,
    next: Instant,
}

impl Ticker {
    pub fn new(now: Instant) -> Self {
        let period = Duration::from_secs(1) / TICK_HZ;
        Ticker {
            period,
            next: now + period,
        }
    }

    /// Ticks due at `now`, and advance the clock past them.
    pub fn due(&mut self, now: Instant) -> u32 {
        if now < self.next {
            return 0;
        }
        let behind = ((now - self.next).as_nanos() / self.period.as_nanos()) as u32 + 1;
        self.next += self.period * behind;
        behind.min(MAX_CATCH_UP)
    }

    /// How long until the next tick is due.
    pub fn until_next(&self, now: Instant) -> Duration {
        self.next.saturating_duration_since(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hands_out_one_tick_per_period() {
        let t0 = Instant::now();
        let mut t = Ticker::new(t0);
        let p = Duration::from_secs(1) / TICK_HZ;
        assert_eq!(t.due(t0), 0);
        assert_eq!(t.due(t0 + p), 1);
        assert_eq!(t.due(t0 + p), 0, "the same instant doesn't tick twice");
        assert_eq!(t.due(t0 + p * 4 + p / 2), 3, "a slow frame catches up");
        assert_eq!(t.until_next(t0 + p * 4 + p / 2), p / 2);
    }

    #[test]
    fn a_long_stall_skips_ahead() {
        let t0 = Instant::now();
        let mut t = Ticker::new(t0);
        assert_eq!(t.due(t0 + Duration::from_secs(60)), MAX_CATCH_UP);
        assert_eq!(
            t.due(t0 + Duration::from_secs(60)),
            0,
            "the backlog is dropped"
        );
    }

    #[test]
    fn ten_seconds_is_a_hundred_ticks() {
        let t0 = Instant::now();
        let mut t = Ticker::new(t0);
        let total: u32 = (1..=100)
            .map(|i| t.due(t0 + Duration::from_millis(100 * i)))
            .sum();
        assert_eq!(total, 100);
        assert!((10..=20).contains(&TICK_HZ));
    }
}
