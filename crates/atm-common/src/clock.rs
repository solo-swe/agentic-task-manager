//! atm's clock, as the code that needs the time is given it (ATM-918): the system's in atm, a fixed one in the unit
//! tests, so a rule that turns on the time (a lease running out, a due date, a stamp) is tested at the times it is about
//! rather than at whatever time the test runs.

use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use crate::Instant;

/// Where the time comes from.
pub trait Clock: Send + Sync {
    /// The current time.
    fn now(&self) -> Instant;
}

/// The system's clock; in a debug build `ATM_NOW` replaces it ([`Instant::now`]).
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// A clock that says what it was set to, and moves only when told: the unit tests' clock.
#[derive(Debug)]
pub struct FixedClock(AtomicI64);

impl FixedClock {
    /// A clock at `now`.
    #[must_use]
    pub const fn at(now: Instant) -> Self {
        Self(AtomicI64::new(now.unix_seconds()))
    }

    /// A clock at a time as atm writes one.
    ///
    /// # Panics
    /// When `iso` isn't one: a test's mistake.
    #[must_use]
    pub fn at_iso(iso: &str) -> Self {
        Self::at(Instant::parse(iso).unwrap_or_else(|| panic!("{iso} isn't an ISO 8601 time")))
    }

    /// Set to `now`.
    pub fn set(&self, now: Instant) {
        self.0.store(now.unix_seconds(), Ordering::SeqCst);
    }

    /// Moved on by `by`, in whole seconds as atm's clocks count (a fraction of one is dropped).
    pub fn advance(&self, by: Duration) {
        let seconds = i64::try_from(by.as_secs()).unwrap_or(i64::MAX);
        self.0.fetch_add(seconds, Ordering::SeqCst);
    }
}

impl Clock for FixedClock {
    fn now(&self) -> Instant {
        Instant::from_unix_seconds(self.0.load(Ordering::SeqCst))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fixed_clock_says_what_it_was_set_to_and_moves_only_when_told() {
        let clock = FixedClock::at_iso("2026-05-01T08:00:00Z");
        assert_eq!(clock.now().to_string(), "2026-05-01T08:00:00Z");
        clock.advance(Duration::from_secs(90));
        assert_eq!(clock.now().to_string(), "2026-05-01T08:01:30Z");
        clock.advance(Duration::from_millis(999));
        assert_eq!(
            clock.now().to_string(),
            "2026-05-01T08:01:30Z",
            "a fraction of a second"
        );
        clock.set(Instant::EPOCH);
        assert_eq!(clock.now(), Instant::EPOCH);
    }

    #[test]
    #[should_panic(expected = "isn't an ISO 8601 time")]
    fn a_fixed_clock_refuses_a_time_it_cant_read() {
        let _ = FixedClock::at_iso("soon");
    }

    #[test]
    fn the_system_clock_is_atms_now() {
        let before = Instant::now();
        let read = SystemClock.now();
        assert!(read >= before && read <= Instant::now());
    }
}
