//! The lock's folder in a test's own folder, without waiting or asking after a process: taken and dropped, a fresh
//! lock without an owner or of another machine respected, one broken only as it was judged, and its folder made.

use std::fs;
use std::path::Path;

use serde_json::json;

use super::super::{LOCK_DIR, LOCK_OWNER, LockOwner, break_lock, host_name, lock, owner_of};
use atm_common::Instant;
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
fn the_lock_is_a_folder_with_its_owner_removed_when_dropped() {
    let dir = TestDir::new();
    let held = lock(dir.path(), None).unwrap();
    let owner = owner_of(&dir.path().join(LOCK_DIR)).unwrap();
    assert_eq!(owner.pid, Some(std::process::id()));
    assert_eq!(owner.host, Some(host_name()));
    assert!(owner.acquired_at.is_some() && owner.token.is_some());
    drop(held);
    assert!(!dir.path().join(LOCK_DIR).exists());
}

#[test]
fn a_fresh_lock_without_an_owner_is_respected() {
    let dir = TestDir::new();
    fs::create_dir(dir.path().join(LOCK_DIR)).unwrap();
    assert!(lock(dir.path(), Some(0.0)).is_err());
}

#[test]
fn a_fresh_lock_of_another_machine_is_respected_whatever_its_pid() {
    let dir = TestDir::new();
    let planted = dir.path().join(LOCK_DIR);
    fs::create_dir(&planted).unwrap();
    let owner = json!({"host": "elsewhere", "pid": 999_999, "acquired_at": Instant::now()});
    fs::write(planted.join(LOCK_OWNER), owner.to_string()).unwrap();
    let error = lock(dir.path(), Some(0.0)).unwrap_err().to_string();
    assert!(
        error.contains("(held by pid 999999 on elsewhere since "),
        "{error}"
    );
    assert!(planted.exists(), "left in place");
}

/// An old lock of another machine is broken and taken at once, without waiting
#[test]
fn an_abandoned_lock_is_broken_and_taken() {
    let dir = TestDir::new();
    let planted = dir.path().join(LOCK_DIR);
    fs::create_dir(&planted).unwrap();
    let owner = json!({"host": "elsewhere", "pid": 1, "acquired_at": "2020-01-01T00:00:00Z", "token": "old"});
    fs::write(planted.join(LOCK_OWNER), owner.to_string()).unwrap();
    let held = lock(dir.path(), Some(0.0)).unwrap();
    assert_ne!(owner_of(&planted).unwrap().token.as_deref(), Some("old"));
    drop(held);
    assert!(!planted.exists());
}

#[test]
fn breaking_a_lock_puts_back_one_that_changed_hands_since_it_was_judged() {
    let dir = TestDir::new();
    let path = dir.path().join(LOCK_DIR);
    plant(&path, "new holder");
    let judged = LockOwner {
        token: Some("old holder".into()),
        ..LockOwner::default()
    };
    assert!(!break_lock(&path, Some(&judged)));
    assert_eq!(
        owner_of(&path).unwrap().token.as_deref(),
        Some("new holder")
    );
    // The one judged: moved aside and removed
    let owner = owner_of(&path);
    assert!(break_lock(&path, owner.as_ref()));
    assert!(!path.exists());
    let left: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
    assert!(left.is_empty(), "nothing left aside");
    // Nothing to break
    assert!(!break_lock(&path, None));
}

#[test]
fn the_lock_makes_its_folder() {
    let dir = TestDir::new();
    let folder = dir.path().join("a/b");
    drop(lock(&folder, Some(0.0)).unwrap());
    assert!(folder.is_dir());
}
