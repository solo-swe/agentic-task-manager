pub(super) fn host_name() -> String {
    sysinfo::System::host_name().unwrap_or_default()
}

pub(super) fn pid_alive(pid: u32) -> bool {
    let pid = sysinfo::Pid::from_u32(pid);
    sysinfo::System::new().map_or(true, |mut system| {
        system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
        system
            .process(pid)
            .is_some_and(|p| p.status() != sysinfo::ProcessStatus::Zombie)
    })
}

pub(super) fn pause() {
    std::thread::sleep(super::LOCK_POLL);
}

#[cfg(not(unix))]
pub(super) fn release_on_sigterm() {}

#[cfg(unix)]
pub(super) fn release_on_sigterm() {
    static ON_SIGTERM: std::sync::Once = std::sync::Once::new();
    ON_SIGTERM.call_once(|| {
        let installed = signal_hook::iterator::Signals::new([signal_hook::consts::SIGTERM]);
        let _ = installed.map(|mut signals| {
            std::thread::spawn(move || {
                if signals.forever().next().is_some() {
                    for lock in super::HELD.lock().map(|h| h.clone()).unwrap_or_default() {
                        let _ = std::fs::remove_dir_all(lock);
                    }
                    std::process::exit(128 + signal_hook::consts::SIGTERM);
                }
            })
        });
    });
}
