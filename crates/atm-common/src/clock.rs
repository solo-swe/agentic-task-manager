//! atm's clock, as the code that needs the time is given it (ATM-918): the system's in atm, a fixed one in the unit
//! tests, so a rule that turns on the time (a lease running out, a due date, a stamp) is tested at the times it is about
//! rather than at whatever time the test runs.

use std::sync::atomic::{AtomicI64, Ordering};

use crate::time;

/// Where the time comes from: seconds since 1970 (UTC).
pub trait Clock: Send + Sync {
    /// The current time.
    fn now(&self) -> i64;

    /// The current time as atm writes it: `YYYY-MM-DDTHH:MM:SSZ`.
    fn now_iso(&self) -> String {
        time::format_iso(self.now())
    }

    /// The current time in the local time zone (`TZ`, else the system's): [`time::local_of`] of [`Clock::now`].
    fn local_now(&self) -> i64 {
        time::local_of(self.now())
    }
}

/// The system's clock; in a debug build `ATM_NOW` replaces it ([`time::now`]).
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> i64 {
        time::now()
    }
}

/// A clock that says what it was set to, and moves only when told: the unit tests' clock.
#[derive(Debug)]
pub struct FixedClock(AtomicI64);

impl FixedClock {
    /// A clock at `now`.
    #[must_use]
    pub const fn at(now: i64) -> Self {
        Self(AtomicI64::new(now))
    }

    /// A clock at an ISO 8601 time.
    ///
    /// # Panics
    /// When `iso` isn't a time atm reads: a test's mistake.
    #[must_use]
    pub fn at_iso(iso: &str) -> Self {
        Self::at(time::parse_iso(iso).unwrap_or_else(|| panic!("{iso} isn't an ISO 8601 time")))
    }

    /// Set to `now`.
    pub fn set(&self, now: i64) {
        self.0.store(now, Ordering::SeqCst);
    }

    /// Moved on by `by`, in whole seconds as atm's clocks count (a fraction of one is dropped).
    pub fn advance(&self, by: std::time::Duration) {
        let seconds = i64::try_from(by.as_secs()).unwrap_or(i64::MAX);
        self.0.fetch_add(seconds, Ordering::SeqCst);
    }
}

impl Clock for FixedClock {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fixed_clock_says_what_it_was_set_to_and_moves_only_when_told() {
        let clock = FixedClock::at_iso("2026-05-01T08:00:00Z");
        assert_eq!(clock.now_iso(), "2026-05-01T08:00:00Z");
        clock.advance(std::time::Duration::from_secs(90));
        assert_eq!(clock.now_iso(), "2026-05-01T08:01:30Z");
        clock.advance(std::time::Duration::from_millis(999));
        assert_eq!(
            clock.now_iso(),
            "2026-05-01T08:01:30Z",
            "a fraction of a second"
        );
        clock.set(0);
        assert_eq!(clock.now(), 0);
        assert_eq!(clock.local_now(), time::local_of(0));
    }

    #[test]
    #[should_panic(expected = "isn't an ISO 8601 time")]
    fn a_fixed_clock_refuses_a_time_it_cant_read() {
        let _ = FixedClock::at_iso("soon");
    }

    #[test]
    fn the_system_clock_is_atms_now() {
        let before = time::now();
        let read = SystemClock.now();
        assert!(read >= before && read <= time::now());
    }
}
