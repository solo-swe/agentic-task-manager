//! The system's clock: the adapter a real runtime is built on (ATM-987: unit tests run on a [`super::FixedClock`]).
//! Its integration tests are `crates/atm-common/tests/system_parts.rs`.

use std::sync::mpsc::Receiver;
use std::time::Duration;

use super::{Clock, WakeUp};
use crate::Instant;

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
