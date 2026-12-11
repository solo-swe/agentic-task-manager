//! atm's clock, as the code that needs the time is given it (ATM-918): the system's in atm, a fixed one in the unit
//! tests, so a rule that turns on the time (a lease running out, a due date, a stamp) is tested at the times it is about
//! rather than at whatever time the test runs. What waits (a review watch, a wait for a reviewer, the claim watcher)
//! waits on it too (ATM-953), so a unit test of it takes no time.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::Receiver;
use std::time::Duration;

use crate::Instant;

/// Where the time comes from, and what waits for it.
pub trait Clock: Send + Sync {
    /// The current time.
    fn now(&self) -> Instant;

    /// Waits until a change is told on `told` or `at_most` has passed, whichever comes first.
    fn wait(&self, told: &Receiver<()>, at_most: Duration) -> WakeUp;

    /// Waits `span`.
    fn pause(&self, span: Duration);
}

/// How a wait on the clock ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeUp {
    /// A change was told, `after` this long.
    Told { after: Duration },
    /// The time it was given passed with nothing told.
    TimeUp,
}

/// The system's clock; in a debug build `ATM_NOW` replaces it ([`Instant::now`]).
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn wait(&self, told: &Receiver<()>, at_most: Duration) -> WakeUp {
        let start = std::time::Instant::now();
        match told.recv_timeout(at_most) {
            Ok(()) => WakeUp::Told {
                after: start.elapsed(),
            },
            Err(_) => WakeUp::TimeUp,
        }
    }

    fn pause(&self, span: Duration) {
        std::thread::sleep(span);
    }
}

/// What happens while a [`FixedClock`] waits, as a test scripts it.
type Event = Box<dyn FnOnce() + Send>;

/// A clock that says what it was set to, and moves only when told or when it waits: the unit tests' clock. A wait
/// runs the next event the test scripted ([`FixedClock::meanwhile`]), then ends at once: told, when the event (or
/// anything before) told a change; otherwise with its whole time passed, the clock moved on by it.
pub struct FixedClock {
    seconds: AtomicI64,
    events: Mutex<VecDeque<Event>>,
}

impl std::fmt::Debug for FixedClock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FixedClock({})", self.now())
    }
}

impl FixedClock {
    /// A clock at `now`.
    #[must_use]
    pub const fn at(now: Instant) -> Self {
        Self {
            seconds: AtomicI64::new(now.unix_seconds()),
            events: Mutex::new(VecDeque::new()),
        }
    }

    /// `event` happens during the clock's next wait or pause that no earlier event was scripted for.
    pub fn meanwhile(&self, event: impl FnOnce() + Send + 'static) {
        self.events
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push_back(Box::new(event));
    }

    /// Runs the next scripted event, if any.
    fn next_event(&self) {
        let event = self
            .events
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .pop_front();
        if let Some(event) = event {
            event();
        }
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
        self.seconds.store(now.unix_seconds(), Ordering::SeqCst);
    }

    /// Moved on by `by`, in whole seconds as atm's clocks count (a fraction of one is dropped).
    pub fn advance(&self, by: Duration) {
        let seconds = i64::try_from(by.as_secs()).unwrap_or(i64::MAX);
        self.seconds.fetch_add(seconds, Ordering::SeqCst);
    }
}

impl Clock for FixedClock {
    fn now(&self) -> Instant {
        Instant::from_unix_seconds(self.seconds.load(Ordering::SeqCst))
    }

    fn wait(&self, told: &Receiver<()>, at_most: Duration) -> WakeUp {
        self.next_event();
        if told.try_recv().is_ok() {
            return WakeUp::Told {
                after: Duration::ZERO,
            };
        }
        self.advance(at_most);
        WakeUp::TimeUp
    }

    fn pause(&self, span: Duration) {
        self.next_event();
        self.advance(span);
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
    fn a_fixed_clocks_wait_runs_the_next_event_then_ends_told_or_with_its_time_passed() {
        let clock = FixedClock::at_iso("2026-05-01T08:00:00Z");
        let (sent, told) = std::sync::mpsc::channel();
        // Nothing scripted, nothing told: its whole time passes
        assert_eq!(clock.wait(&told, Duration::from_secs(5)), WakeUp::TimeUp);
        assert_eq!(clock.now().to_string(), "2026-05-01T08:00:05Z");
        // A change told during the wait: told at once, the time where it was
        let during = sent.clone();
        clock.meanwhile(move || during.send(()).unwrap());
        clock.meanwhile(|| {});
        assert_eq!(
            clock.wait(&told, Duration::from_secs(5)),
            WakeUp::Told {
                after: Duration::ZERO
            }
        );
        assert_eq!(clock.now().to_string(), "2026-05-01T08:00:05Z");
        // The second event, which tells nothing: the time passes
        assert_eq!(clock.wait(&told, Duration::from_secs(5)), WakeUp::TimeUp);
        // Told before the wait: told at once
        sent.send(()).unwrap();
        assert!(matches!(
            clock.wait(&told, Duration::from_secs(5)),
            WakeUp::Told { .. }
        ));
        // A pause runs the next event and moves the clock on
        let (ran, heard) = std::sync::mpsc::channel();
        clock.meanwhile(move || ran.send(()).unwrap());
        clock.pause(Duration::from_secs(60));
        assert!(heard.try_recv().is_ok());
        assert_eq!(clock.now().to_string(), "2026-05-01T08:01:10Z");
        assert_eq!(format!("{clock:?}"), "FixedClock(2026-05-01T08:01:10Z)");
    }

    #[test]
    fn the_system_clock_is_atms_now() {
        let before = Instant::now();
        let read = SystemClock.now();
        assert!(read >= before && read <= Instant::now());
    }

    /// Without waiting: a change told before the wait, and no time to wait
    #[test]
    fn the_system_clocks_wait_ends_on_a_change_told_or_its_time() {
        let (sent, told) = std::sync::mpsc::channel();
        sent.send(()).unwrap();
        assert!(matches!(
            SystemClock.wait(&told, Duration::from_secs(60)),
            WakeUp::Told { .. }
        ));
        assert_eq!(SystemClock.wait(&told, Duration::ZERO), WakeUp::TimeUp);
        SystemClock.pause(Duration::ZERO);
    }
}
