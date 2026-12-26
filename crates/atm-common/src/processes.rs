use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use crate::{Error, Instant, Result, ServerIdentity};

/// The machine's processes, and the local servers they run.
pub trait Processes: Send + Sync {
    /// When process `pid` started, to the second; none when there is no such process, or it has ended (one not
    /// reaped yet included). With its pid, it tells a process from a later one given the same pid.
    fn started(&self, pid: u32) -> Option<Instant>;

    /// Whether there is a process `pid` at all, one that ended but isn't reaped yet included.
    fn exists(&self, pid: u32) -> bool;

    /// What process `pid` runs; none when there is no such process, or its program can't be read.
    fn command_line(&self, pid: u32) -> Option<CommandLine>;

    /// Asks process `pid` to stop (SIGTERM), or with `kill` ends it (SIGKILL; on Windows, terminates it). Whether the
    /// signal was sent: a request to stop never is on Windows, which has no SIGTERM.
    fn signal(&self, pid: u32, kill: bool) -> bool;

    /// The shell that ran atm, 0 when it can't be found.
    fn shell(&self) -> u32;

    /// The user atm runs as (its user ID); none where there are none (Windows).
    fn user(&self) -> Option<u32>;

    /// Starts `line` in `folder`, detached from whatever ran atm (its output ends when atm's does), its output and
    /// errors appended to `log` (none: dropped): its pid.
    ///
    /// # Errors
    /// The process can't be started (no such program, the log can't be opened).
    fn start_detached(&self, line: &CommandLine, folder: &Path, log: Option<&Path>) -> Result<u32>;

    /// Asks the atm server on local `port` who it is: none if nothing answers, or not as an atm server, in `timeout`.
    fn whoami(&self, port: u16, timeout: Duration) -> Option<ServerIdentity>;
}

/// A variable set in a started process's environment, on top of what it inherits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentVariable {
    pub name: OsString,
    pub value: OsString,
}

/// A program and its arguments: one atm starts, or one a process runs. One atm starts may set variables in its
/// environment; one read from a running process has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandLine {
    pub program: PathBuf,
    pub arguments: Vec<OsString>,
    pub environment: Vec<EnvironmentVariable>,
}

impl CommandLine {
    /// `program` with `arguments`.
    #[must_use]
    pub fn of<A: Into<OsString>>(program: &Path, arguments: impl IntoIterator<Item = A>) -> Self {
        Self {
            program: program.to_path_buf(),
            arguments: arguments.into_iter().map(Into::into).collect(),
            environment: Vec::new(),
        }
    }

    /// The same, started with `name` set to `value` in its environment.
    #[must_use]
    pub fn with_variable(mut self, name: &str, value: &str) -> Self {
        self.environment.push(EnvironmentVariable {
            name: name.into(),
            value: value.into(),
        });
        self
    }

    /// Whether it is an atm dashboard server, `atm _serve …` (ATM-673, audit C6): what `atm service stop` may stop. A
    /// whoami answer names a pid, but anyone on the machine can answer on a local port, so the pid is never taken on
    /// its word.
    #[must_use]
    pub fn is_atm_server(&self) -> bool {
        self.program.file_stem().is_some_and(|name| name == "atm")
            && self.arguments.first().is_some_and(|arg| arg == "_serve")
    }
}

/// A process as it was found: its pid and when it started (ATM-673, audit C14). Only that process is ever signaled:
/// once it ended, a later one given the same pid has another start time, and is left alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessIdentity {
    pub pid: u32,
    pub started: Instant,
}

impl ProcessIdentity {
    /// Process `pid` as it runs now among `processes`, or none.
    #[must_use]
    pub fn find(processes: &dyn Processes, pid: u32) -> Option<Self> {
        processes.started(pid).map(|started| Self { pid, started })
    }

    /// Whether it still runs: its pid, with its start time.
    #[must_use]
    pub fn alive(&self, processes: &dyn Processes) -> bool {
        processes.started(self.pid) == Some(self.started)
    }

    /// [`Processes::signal`], only while it is still this process. Whether the signal was sent.
    #[must_use]
    pub fn signal(&self, processes: &dyn Processes, kill: bool) -> bool {
        self.alive(processes) && processes.signal(self.pid, kill)
    }
}

/// A process as a test gives it to [`FakeProcesses`].
#[derive(Debug, Clone)]
pub struct FakeProcess {
    pub started: Instant,
    pub line: Option<CommandLine>,
    /// What ends it: a SIGTERM (the default), only a SIGKILL, or nothing (it outlives both).
    pub ends_on: Ending,
    /// Ended, not reaped yet: it exists, but has no start time any more.
    pub ended: bool,
}

/// Which signal ends a [`FakeProcess`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Term,
    Kill,
    Never,
}

/// What [`FakeProcesses`] was asked to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartedProcess {
    pub pid: u32,
    pub line: CommandLine,
    pub folder: PathBuf,
    pub log: Option<PathBuf>,
}

/// The processes a test gives, and what atm did to them: the unit tests' [`Processes`]. A signal that ends a process
/// takes it out, and its server stops answering; a start adds one, at the time it is told
/// ([`FakeProcesses::starting_at`]), running what it was started with. What a started process does (a server writing
/// its record) a test scripts on its clock (`FixedClock::meanwhile`).
#[derive(Debug)]
pub struct FakeProcesses {
    state: Mutex<FakeState>,
}

#[derive(Debug, Default)]
struct FakeState {
    running: BTreeMap<u32, FakeProcess>,
    servers: BTreeMap<u16, ServerIdentity>,
    shell: u32,
    user: Option<u32>,
    now: Option<Instant>,
    starts_fail: bool,
    next_pid: u32,
    started: Vec<StartedProcess>,
    signals: Vec<(u32, bool)>,
}

impl Default for FakeProcesses {
    fn default() -> Self {
        Self {
            state: Mutex::new(FakeState {
                next_pid: 1000,
                ..FakeState::default()
            }),
        }
    }
}

impl FakeProcesses {
    fn state(&self) -> std::sync::MutexGuard<'_, FakeState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The same, with process `pid` running `line` (none: one whose program can't be read) since `started`, ended by
    /// a SIGTERM.
    #[must_use]
    pub fn with_process(self, pid: u32, started: Instant, line: Option<CommandLine>) -> Self {
        self.state().running.insert(
            pid,
            FakeProcess {
                started,
                line,
                ends_on: Ending::Term,
                ended: false,
            },
        );
        self
    }

    /// The same, process `pid` ended only by `ending`.
    #[must_use]
    pub fn ending_on(self, pid: u32, ending: Ending) -> Self {
        if let Some(process) = self.state().running.get_mut(&pid) {
            process.ends_on = ending;
        }
        self
    }

    /// The same, process `pid` ended but not reaped yet.
    #[must_use]
    pub fn ended(self, pid: u32) -> Self {
        if let Some(process) = self.state().running.get_mut(&pid) {
            process.ended = true;
        }
        self
    }

    /// The same, an atm server answering whoami on `port` as `identity`.
    #[must_use]
    pub fn with_server(self, port: u16, identity: ServerIdentity) -> Self {
        self.state().servers.insert(port, identity);
        self
    }

    /// The same, atm run from the shell `shell`.
    #[must_use]
    pub fn run_from(self, shell: u32) -> Self {
        self.state().shell = shell;
        self
    }

    /// The same, atm run as user `user`.
    #[must_use]
    pub fn as_user(self, user: u32) -> Self {
        self.state().user = Some(user);
        self
    }

    /// The same, a process it starts started at `now`.
    #[must_use]
    pub fn starting_at(self, now: Instant) -> Self {
        self.state().now = Some(now);
        self
    }

    /// The same, refusing to start any process.
    #[must_use]
    pub fn failing_to_start(self) -> Self {
        self.state().starts_fail = true;
        self
    }

    /// A server now answering whoami on `port` as `identity` (a process started by a test's script, say).
    pub fn serve(&self, port: u16, identity: ServerIdentity) {
        self.state().servers.insert(port, identity);
    }

    /// No server answering on `port` any more.
    pub fn stop_serving(&self, port: u16) {
        self.state().servers.remove(&port);
    }

    /// Process `pid` ended and reaped.
    pub fn end(&self, pid: u32) {
        self.state().running.remove(&pid);
    }

    /// The shell that ran atm gone: atm's parent is `shell` now (the system's, as an orphan's is).
    pub fn orphaned_to(&self, shell: u32) {
        self.state().shell = shell;
    }

    /// What it was asked to start, in order.
    #[must_use]
    pub fn started_processes(&self) -> Vec<StartedProcess> {
        self.state().started.clone()
    }

    /// The signals it was asked to send, in order: (pid, whether a SIGKILL).
    #[must_use]
    pub fn signals(&self) -> Vec<(u32, bool)> {
        self.state().signals.clone()
    }

    /// Whether process `pid` still runs.
    #[must_use]
    pub fn runs(&self, pid: u32) -> bool {
        self.started(pid).is_some()
    }
}

impl Processes for FakeProcesses {
    fn started(&self, pid: u32) -> Option<Instant> {
        self.state()
            .running
            .get(&pid)
            .filter(|p| !p.ended)
            .map(|p| p.started)
    }

    fn exists(&self, pid: u32) -> bool {
        self.state().running.contains_key(&pid)
    }

    fn command_line(&self, pid: u32) -> Option<CommandLine> {
        self.state().running.get(&pid)?.line.clone()
    }

    fn signal(&self, pid: u32, kill: bool) -> bool {
        let mut state = self.state();
        let Some(process) = state.running.get(&pid) else {
            return false;
        };
        let ends = match process.ends_on {
            Ending::Term => true,
            Ending::Kill => kill,
            Ending::Never => false,
        };
        state.signals.push((pid, kill));
        if ends {
            state.running.remove(&pid);
            state.servers.retain(|_, server| server.pid != pid);
        }
        true
    }

    fn shell(&self) -> u32 {
        self.state().shell
    }

    fn user(&self) -> Option<u32> {
        self.state().user
    }

    fn start_detached(&self, line: &CommandLine, folder: &Path, log: Option<&Path>) -> Result<u32> {
        let mut state = self.state();
        if state.starts_fail {
            return Err(Error::failed(format!(
                "can't start {}: no such program",
                crate::PathText::shown(line.program.as_path())
            )));
        }
        let pid = state.next_pid;
        state.next_pid += 1;
        let started = state.now.unwrap_or(Instant::EPOCH);
        state.running.insert(
            pid,
            FakeProcess {
                started,
                line: Some(line.clone()),
                ends_on: Ending::Term,
                ended: false,
            },
        );
        state.started.push(StartedProcess {
            pid,
            line: line.clone(),
            folder: folder.to_path_buf(),
            log: log.map(Path::to_path_buf),
        });
        Ok(pid)
    }

    fn whoami(&self, port: u16, _timeout: Duration) -> Option<ServerIdentity> {
        self.state().servers.get(&port).cloned()
    }
}

#[cfg(test)]
mod tests;
