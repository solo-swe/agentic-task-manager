//! Other processes: whether one runs, when it started, and stopping it (the dashboard server's, a claim's watcher's
//! shell).

use atm_common::Instant;

/// When process `pid` started, to the second, or none when there is no such process (or it has ended): with its pid,
/// it tells a process from a later one that got the same pid.
#[must_use]
pub fn process_started(pid: u32) -> Option<Instant> {
    let pid = sysinfo::Pid::from_u32(pid);
    let mut system = sysinfo::System::new().ok()?;
    system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
    system
        .process(pid)
        .filter(|p| p.status() != sysinfo::ProcessStatus::Zombie)
        .map(|p| Instant::from_unix_seconds(i64::try_from(p.start_time()).unwrap_or(i64::MAX)))
}

/// Whether there is a process `pid` at all, one that ended but isn't reaped yet included.
#[must_use]
pub fn pid_exists(pid: u32) -> bool {
    let pid = sysinfo::Pid::from_u32(pid);
    let Ok(mut system) = sysinfo::System::new() else {
        return false;
    };
    system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
    system.process(pid).is_some()
}

/// The shell that ran atm, 0 when it can't be found (ATM-482: without it, a claim's watcher on Windows followed pid 0,
/// and outlived its shell). On Unix atm's parent, the kernel's answer. On Windows from sysinfo's process list, and one
/// level further up when the parent's parent is the same program: Git Bash (MSYS, as Claude Code's shell there) runs a
/// program that isn't the line's last command from a forked copy of itself, which stays only until the program ends,
/// so the shell that goes on running the line is that copy's parent.
#[must_use]
pub fn shell_pid() -> u32 {
    #[cfg(unix)]
    {
        std::os::unix::process::parent_id()
    }
    #[cfg(not(unix))]
    {
        let Ok(mut system) = sysinfo::System::new() else {
            return 0;
        };
        system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        let parent_of = |pid: u32| {
            system
                .process(sysinfo::Pid::from_u32(pid))
                .and_then(sysinfo::Process::parent)
                .map(sysinfo::Pid::as_u32)
        };
        let name_of = |pid: u32| {
            system
                .process(sysinfo::Pid::from_u32(pid))
                .map(|p| p.name().to_string_lossy().to_lowercase())
        };
        let Some(parent) = parent_of(std::process::id()) else {
            return 0;
        };
        match parent_of(parent) {
            Some(grandparent)
                if name_of(parent).is_some() && name_of(parent) == name_of(grandparent) =>
            {
                grandparent
            }
            _ => parent,
        }
    }
}

/// A process as it was found: its pid and when it started (ATM-673, audit C14). Only that process is ever signaled:
/// once it ended, a later one given the same pid has another start time, and is left alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessIdentity {
    pub pid: u32,
    started: Instant,
}

impl ProcessIdentity {
    /// Process `pid` as it runs now, or none
    #[must_use]
    pub fn find(pid: u32) -> Option<Self> {
        process_started(pid).map(|started| Self { pid, started })
    }

    /// When it started, to the second
    #[must_use]
    pub fn started(&self) -> Instant {
        self.started
    }

    /// Whether it still runs: its pid, with its start time
    #[must_use]
    pub fn alive(&self) -> bool {
        process_started(self.pid) == Some(self.started)
    }

    /// [`signal_process`], only while it is still this process. Whether the signal was sent
    #[must_use]
    pub fn signal(&self, kill: bool) -> bool {
        self.alive() && signal_process(self.pid, kill)
    }
}

/// Whether process `pid` is an atm dashboard server, `atm _serve …` (ATM-673, audit C6): what `atm service stop`
/// may stop. A whoami answer names a pid, but anyone on the machine can answer on a local port, so the pid is never
/// taken on its word.
#[must_use]
pub fn is_atm_server(pid: u32) -> bool {
    let pid = sysinfo::Pid::from_u32(pid);
    let Ok(mut system) = sysinfo::System::new() else {
        return false;
    };
    system.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::Some(&[pid]),
        true,
        sysinfo::ProcessRefreshKind::nothing()
            .with_exe(sysinfo::UpdateKind::Always)
            .with_cmd(sysinfo::UpdateKind::Always),
    );
    system.process(pid).is_some_and(|process| {
        let program = process
            .exe()
            .and_then(std::path::Path::file_stem)
            .is_some_and(|name| name == "atm");
        let serving = process.cmd().get(1).is_some_and(|arg| arg == "_serve");
        program && serving
    })
}

/// Ask process `pid` to stop (SIGTERM), or with `kill`, end it (SIGKILL). Whether the signal was sent.
#[must_use]
pub fn signal_process(pid: u32, kill: bool) -> bool {
    let pid = sysinfo::Pid::from_u32(pid);
    let Ok(mut system) = sysinfo::System::new() else {
        return false;
    };
    system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
    let signal = if kill {
        sysinfo::Signal::Kill
    } else {
        sysinfo::Signal::Term
    };
    system
        .process(pid)
        .and_then(|p| p.kill_with(signal))
        .unwrap_or(false)
}

/// The machine's processes, asked for real
#[cfg(test)]
mod integration_tests;
