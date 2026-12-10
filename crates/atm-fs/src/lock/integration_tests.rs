//! The lock against the system's processes and time, for real: a live holder timed out, a dead one broken, a waiter
//! taking it when its holder leaves, and whether a process is alive.

use std::fs;
use std::path::Path;
use std::time::Duration;

use atm_common::Instant;
use serde_json::json;

use super::{LOCK_DIR, LOCK_OWNER, host_name, lock, owner_of, pid_alive};
use atm_common::test_dir::TestDir;

/// Plant a live holding of the lock (this process, now) with this token.
fn plant(lock: &Path, token: &str) {
    let _ = fs::create_dir(lock);
    fs::write(
        lock.join(LOCK_OWNER),
        json!({"host": host_name(), "pid": std::process::id(), "acquired_at": Instant::now(), "token": token}).to_string(),
    )
    .unwrap();
}

#[test]
fn a_live_lock_times_out_naming_its_holder() {
    let dir = TestDir::new();
    let _held = lock(dir.path(), None).unwrap();
    let error = lock(dir.path(), Some(0.1)).unwrap_err().to_string();
    assert!(
        error.starts_with("timed out waiting for the lock "),
        "{error}"
    );
    assert!(
        error.contains(&format!("held by pid {} on ", std::process::id())),
        "{error}"
    );
}

#[test]
fn a_lock_whose_owner_is_gone_or_old_is_broken() {
    let dir = TestDir::new();
    let planted = dir.path().join(LOCK_DIR);
    fs::create_dir(&planted).unwrap();
    fs::write(
        planted.join(LOCK_OWNER),
        json!({"host": host_name(), "pid": 999_999, "acquired_at": Instant::now()}).to_string(),
    )
    .unwrap();
    drop(lock(dir.path(), Some(0.0)).unwrap());
    fs::create_dir(&planted).unwrap();
    fs::write(
        planted.join(LOCK_OWNER),
        json!({"host": "elsewhere", "pid": 1, "acquired_at": "2020-01-01T00:00:00Z"}).to_string(),
    )
    .unwrap();
    drop(lock(dir.path(), Some(0.0)).unwrap());
}

#[test]
fn a_waiter_takes_the_lock_when_its_holder_leaves_and_writes_its_own_token() {
    let dir = TestDir::new();
    let path = dir.path().join(LOCK_DIR);
    plant(&path, "holder");
    let leaving = path.clone();
    // Gone after 0.1 s, the wait 10 s: time for any runner
    let leaves = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        fs::remove_dir_all(leaving).unwrap();
    });
    let held = lock(dir.path(), Some(10.0));
    leaves.join().unwrap();
    assert!(held.is_ok(), "{held:?}");
    let owner = owner_of(&path).unwrap();
    assert!(owner["token"].as_str().is_some_and(|t| t != "holder"));
}

#[test]
fn this_process_is_alive_and_a_made_up_one_isnt() {
    assert!(pid_alive(std::process::id()));
    assert!(!pid_alive(999_999));
}
