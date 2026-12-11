//! The system's processes: each question handed to the system, as [`super::table`], [`super::own`], [`super::start`]
//! and [`super::whoami`] ask it.

use std::path::Path;
use std::time::Duration;

use atm_common::{CommandLine, Instant, Processes, Result, ServerIdentity};

use super::{own, start, table, whoami};

/// The machine's processes, as the operating system answers.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemProcesses;

impl Processes for SystemProcesses {
    fn started(&self, pid: u32) -> Option<Instant> {
        table::started(pid)
    }

    fn exists(&self, pid: u32) -> bool {
        table::exists(pid)
    }

    fn command_line(&self, pid: u32) -> Option<CommandLine> {
        table::command_line(pid)
    }

    fn signal(&self, pid: u32, kill: bool) -> bool {
        table::signal(pid, kill)
    }

    fn shell(&self) -> u32 {
        own::shell()
    }

    fn user(&self) -> Option<u32> {
        own::user()
    }

    fn start_detached(&self, line: &CommandLine, folder: &Path, log: Option<&Path>) -> Result<u32> {
        start::detached(line, folder, log)
    }

    fn whoami(&self, port: u16, timeout: Duration) -> Option<ServerIdentity> {
        whoami::ask(port, timeout)
    }
}
