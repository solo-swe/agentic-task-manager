//! Stopping a process: this test binary, started and stopped for real.

use super::*;

/// Not a test: what [`stubborn`] runs, this test binary sleeping. Run only by it (`--ignored`, by name)
#[test]
#[ignore = "run by `stubborn`, as its process"]
fn sleeper() {
    std::thread::sleep(Duration::from_secs(60));
}

/// A process to stop: this test binary, sleeping. No shell (I5): atm starts only git and itself (I24). (A server
/// that ignores SIGTERM, ended with SIGKILL, is `serve.test.mjs`'s, T-390: no signal can be ignored from here
/// without a library for it.)
fn sleeping() -> std::process::Child {
    let own_binary = std::env::current_exe().expect("the test binary");
    std::process::Command::new(own_binary)
        .args([
            "--ignored",
            "--exact",
            "commands::maintenance::integration_tests::sleeper",
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("the test binary")
}

/// The process found is ended by its SIGTERM, and counts as gone once it is
#[test]
fn a_process_asked_to_stop_is_gone() {
    let mut child = sleeping();
    let found = ProcessIdentity::find(child.id()).expect("it runs");
    assert!(found.signal(false));
    assert!(wait_gone(found, STOP_WAIT, false));
    let _ = child.wait();
    assert!(!found.alive());
}

/// A process found earlier and gone since: a later process given its pid isn't it, so it counts as gone and gets no
/// signal
#[test]
fn a_process_gone_counts_as_gone_without_any_signal() {
    let mut child = sleeping();
    let found = ProcessIdentity::find(child.id()).expect("it runs");
    child.kill().unwrap();
    let _ = child.wait();
    assert!(wait_gone(found, Duration::from_millis(500), true));
    assert!(!found.signal(true));
}
