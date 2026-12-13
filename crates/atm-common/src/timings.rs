//! How long each phase of a command took, said on stderr when the `ATM_TIMINGS` environment variable is set (ATM-986):
//! a profile that needs no profiler, so it runs on every platform and in CI, where `perf` and the like often can't.
//! Without the variable a phase costs a clock read and nothing is said.

use std::io::Write;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// One phase of a command, timed from its start until it is dropped, when its time is said (with `ATM_TIMINGS` set).
#[must_use = "a phase is timed until it is dropped"]
pub struct PhaseTimer {
    name: &'static str,
    started: Instant,
}

/// The phase `name`, timed from now.
pub fn phase(name: &'static str) -> PhaseTimer {
    PhaseTimer {
        name,
        started: Instant::now(),
    }
}

impl PhaseTimer {
    /// Its time so far, written to `out` as one line when `on`.
    fn report(&self, on: bool, out: &mut dyn Write) {
        if on {
            let _ = writeln!(out, "{}", timing_line(self.name, self.started.elapsed()));
        }
    }
}

impl Drop for PhaseTimer {
    fn drop(&mut self) {
        self.report(timings_on(), &mut std::io::stderr());
    }
}

/// Whether this process says its timings: `ATM_TIMINGS` set to anything but empty, read once.
fn timings_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("ATM_TIMINGS").is_some_and(|v| !v.is_empty()))
}

/// The line a phase's time is said in: its name and milliseconds, to a tenth.
fn timing_line(name: &str, took: Duration) -> String {
    format!("atm timing: {name} {:.1} ms", took.as_secs_f64() * 1000.0)
}

#[cfg(test)]
mod tests;
