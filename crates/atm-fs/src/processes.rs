//! The system's processes (ATM-954): atm runtime's [`Processes`](atm_common::Processes), asked of the operating
//! system. Thin adapters, each a file of its own: what atm makes of their answers (which process is the server, when
//! one is gone, what to stop) is the callers', unit-tested on `atm_common::FakeProcesses`.

mod own;
mod start;
mod system;
mod table;
mod whoami;
#[cfg(windows)]
mod windows;

pub use system::SystemProcesses;

/// The machine's processes, asked for real
#[cfg(test)]
mod integration_tests;
