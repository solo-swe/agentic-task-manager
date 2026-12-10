//! The machine's processes, asked for real: this module is atm's way to them.

use super::*;

#[test]
fn this_process_runs_and_started_before_now() {
    let me = std::process::id();
    assert!(ProcessIdentity::find(me).is_some_and(|r| r.alive()) && pid_exists(me));
    assert!(process_started(me).is_some_and(|t| t > Instant::EPOCH && t <= Instant::real_now()));
}

#[test]
fn the_shell_is_a_running_process() {
    let parent = shell_pid();
    assert_ne!(parent, 0);
    assert!(ProcessIdentity::find(parent).is_some());
}

/// ATM-673, audit C14: a process is known by its start time too; another start time is another process, never
/// signaled
#[test]
fn a_process_is_its_pid_and_its_start_time() {
    let me = ProcessIdentity::find(std::process::id()).unwrap();
    assert!(me.alive());
    let later = ProcessIdentity {
        started: me.started + std::time::Duration::from_secs(1),
        ..me
    };
    assert!(!later.alive());
    assert!(
        !later.signal(false),
        "a process with another start time is never signaled"
    );
}

/// ATM-673, audit C6: only `atm _serve` is a dashboard server; this test binary isn't one
#[test]
fn only_atm_serve_is_a_dashboard_server() {
    assert!(!is_atm_server(std::process::id()));
    assert!(!is_atm_server(u32::MAX));
}
