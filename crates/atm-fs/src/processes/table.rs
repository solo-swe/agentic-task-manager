//! The system's process table, as sysinfo reads it: one process at a time, only what is asked of it refreshed.

use atm_common::{CommandLine, Instant};
use sysinfo::{
    Pid, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, Signal, System, UpdateKind,
};

/// What `read` makes of process `pid`, with `kind` refreshed; none when there is no such process.
pub fn with_process<T>(
    pid: u32,
    kind: ProcessRefreshKind,
    read: impl FnOnce(&sysinfo::Process) -> Option<T>,
) -> Option<T> {
    let pid = Pid::from_u32(pid);
    let mut system = System::new().ok()?;
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, kind);
    read(system.process(pid)?)
}

pub fn started(pid: u32) -> Option<Instant> {
    with_process(pid, ProcessRefreshKind::nothing(), |p| {
        (p.status() != ProcessStatus::Zombie)
            .then(|| Instant::from_unix_seconds(i64::try_from(p.start_time()).unwrap_or(i64::MAX)))
    })
}

pub fn exists(pid: u32) -> bool {
    with_process(pid, ProcessRefreshKind::nothing(), |_| Some(())).is_some()
}

pub fn command_line(pid: u32) -> Option<CommandLine> {
    let kind = ProcessRefreshKind::nothing()
        .with_exe(UpdateKind::Always)
        .with_cmd(UpdateKind::Always);
    with_process(pid, kind, |p| {
        Some(CommandLine {
            program: p.exe()?.to_path_buf(),
            arguments: p.cmd().iter().skip(1).cloned().collect(),
        })
    })
}

pub fn signal(pid: u32, kill: bool) -> bool {
    let signal = if kill { Signal::Kill } else { Signal::Term };
    with_process(pid, ProcessRefreshKind::nothing(), |p| p.kill_with(signal)).unwrap_or(false)
}
