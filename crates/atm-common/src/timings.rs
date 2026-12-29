use std::io::Write;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// One phase of a command, timed from its start until it is dropped, when its time is said (with `ATM_TIMINGS` set).
#[must_use = "a phase is timed until it is dropped"]
pub struct PhaseTimer {
    name: &'static str,
    started: Instant,
}

/// The phase every store times a read of all its items under, whatever its own phases: a command that asks for one
/// task never says it (the CLI suite's guard).
pub const EVERY_ITEM_READ: &str = "store: every item read";

/// `took`, the time a phase spent in pieces (summed by the caller), said as the phase `name`'s.
pub fn summed(name: &'static str, took: Duration) {
    if timings_on() {
        let _ = writeln!(std::io::stderr(), "{}", timing_line(name, took));
    }
}

/// The phase `name`, timed from now.
pub fn phase(name: &'static str) -> PhaseTimer {
    PhaseTimer {
        name,
        started: Instant::now(),
    }
}

impl PhaseTimer {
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

fn timings_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("ATM_TIMINGS").is_some_and(|v| !v.is_empty()))
}

fn timing_line(name: &str, took: Duration) -> String {
    format!("atm timing: {name} {:.1} ms", took.as_secs_f64() * 1000.0)
}

#[cfg(test)]
mod tests;
