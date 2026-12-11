//! atm's own process: the user it runs as, and the shell that ran it (ATM-482: without it, a claim's watcher on
//! Windows followed pid 0, and outlived its shell).

use sysinfo::{ProcessRefreshKind, UpdateKind};

use super::table::with_process;

/// The user atm runs as: its own process's (the user ID is read only when asked for); none without user IDs.
pub fn user() -> Option<u32> {
    let kind = ProcessRefreshKind::nothing().with_user(UpdateKind::Always);
    #[cfg(unix)]
    return with_process(std::process::id(), kind, |p| p.user_id().map(|u| **u));
    #[cfg(not(unix))]
    with_process(std::process::id(), kind, |_| None)
}

/// The shell on Unix: atm's parent, the kernel's answer.
#[cfg(unix)]
pub fn shell() -> u32 {
    std::os::unix::process::parent_id()
}

/// The shell on Windows: from the process list, and one level further up when the parent's parent is the same program: Git Bash
/// (MSYS, as Claude Code's shell there) runs a program that isn't the line's last command from a forked copy of
/// itself, which stays only until the program ends, so the shell that goes on running the line is that copy's parent.
/// 0 when it can't be found.
#[cfg(not(unix))]
pub fn shell() -> u32 {
    use sysinfo::{Pid, ProcessesToUpdate, System};
    let Ok(mut system) = System::new() else {
        return 0;
    };
    system.refresh_processes(ProcessesToUpdate::All, true);
    let parent_of = |pid: u32| {
        let process = system.process(Pid::from_u32(pid));
        process.and_then(sysinfo::Process::parent).map(Pid::as_u32)
    };
    let name_of = |pid: u32| {
        let process = system.process(Pid::from_u32(pid));
        process.map(|p| p.name().to_string_lossy().to_lowercase())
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
