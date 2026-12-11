//! What the lock asks of the system: this machine's name, whether a process runs, a pause between tries, and
//! releasing the locks held when the process is stopped. The adapter (on the coverage allowlist), run by the lock's integration tests; when a lock is
//! stale is [`super::lock_is_stale`], unit-tested on the answers given.

use std::fs;

use super::HELD;

/// This machine's name, as `owner.json` records it.
pub(super) fn host_name() -> String {
    sysinfo::System::host_name().unwrap_or_default()
}

/// Whether a process with this ID runs (a zombie, exited but not reaped, doesn't). When the system can't be asked,
/// it counts as running: a lock is broken only on proof that its owner is gone, or by its age.
pub(super) fn pid_alive(pid: u32) -> bool {
    let pid = sysinfo::Pid::from_u32(pid);
    sysinfo::System::new().map_or(true, |mut system| {
        system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
        system
            .process(pid)
            .is_some_and(|p| p.status() != sysinfo::ProcessStatus::Zombie)
    })
}

/// A moment between tries at the lock.
pub(super) fn pause() {
    std::thread::sleep(super::LOCK_POLL);
}

/// Without SIGTERM (Windows) there is nothing to release on.
#[cfg(not(unix))]
pub(super) fn release_on_sigterm() {}

/// Once per process: on SIGTERM, remove the locks this process holds, then exit.
#[cfg(unix)]
pub(super) fn release_on_sigterm() {
    static ON_SIGTERM: std::sync::Once = std::sync::Once::new();
    // A handler that can't be installed leaves the locks to be broken as stale
    ON_SIGTERM.call_once(|| {
        let installed = signal_hook::iterator::Signals::new([signal_hook::consts::SIGTERM]);
        let _ = installed.map(|mut signals| {
            std::thread::spawn(move || {
                if signals.forever().next().is_some() {
                    for lock in HELD.lock().map(|h| h.clone()).unwrap_or_default() {
                        let _ = fs::remove_dir_all(lock);
                    }
                    std::process::exit(128 + signal_hook::consts::SIGTERM);
                }
            })
        });
    });
}
