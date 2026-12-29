use std::fs;
use std::path::Path;

use serde_json::json;

use super::super::{
    LOCK_DIR, LOCK_OWNER, LockOwner, LockStep, Queue, break_lock, host_name, lock, next, owner_of,
    take,
};
use atm_common::Instant;
use atm_common::test_dir::TestDir;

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

#[test]
fn each_try_at_the_lock_is_taken_waited_on_or_refused() {
    use std::io::{Error as Io, ErrorKind};
    use std::time::{Duration, Instant as Now};
    let dir = TestDir::new();
    let path = dir.path().join(LOCK_DIR);
    plant(&path, "live");
    let start = Now::now();
    let queue = || Queue::new(Duration::from_secs(1), start);
    let taken = next(Ok(()), &path, &mut queue(), start, false);
    assert_eq!(taken.unwrap(), LockStep::Taken);
    let exists = || Err(Io::from(ErrorKind::AlreadyExists));
    assert_eq!(
        next(exists(), &path, &mut queue(), start, false).unwrap(),
        LockStep::Wait
    );
    let late = start + Duration::from_secs(2);
    let over = next(exists(), &path, &mut queue(), late, false).unwrap_err();
    assert!(
        over.to_string()
            .starts_with("timed out waiting for the lock"),
        "{over}"
    );
    let pending = || Err(Io::from(ErrorKind::PermissionDenied));
    assert_eq!(
        next(pending(), &path, &mut queue(), start, true).unwrap(),
        LockStep::Wait
    );
    assert!(
        next(pending(), &path, &mut queue(), late, true).is_err(),
        "not past the wait"
    );
    assert!(
        next(pending(), &path, &mut queue(), start, false).is_err(),
        "only on Windows"
    );
    let old = json!({"host": "elsewhere", "pid": 1, "acquired_at": "2020-01-01T00:00:00Z", "token": "old"});
    fs::write(path.join(LOCK_OWNER), old.to_string()).unwrap();
    assert_eq!(
        next(exists(), &path, &mut queue(), start, false).unwrap(),
        LockStep::Again
    );
}

#[test]
fn a_waiter_takes_the_lock_its_holder_lets_go() {
    let dir = TestDir::new();
    let path = dir.path().join(LOCK_DIR);
    plant(&path, "live");
    let mut queue = Queue::new(
        std::time::Duration::from_secs(10),
        std::time::Instant::now(),
    );
    let mut pauses = 0;
    let mut let_go = || {
        pauses += 1;
        fs::remove_dir_all(&path).unwrap();
    };
    take(&path, &mut queue, &mut let_go).unwrap();
    assert_eq!(pauses, 1);
    assert!(path.is_dir(), "taken");
}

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
    let owner = owner_of(&path);
    assert!(break_lock(&path, owner.as_ref()));
    assert!(!path.exists());
    let left: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
    assert!(left.is_empty(), "nothing left aside");
    assert!(!break_lock(&path, None));
}

#[test]
fn the_lock_makes_its_folder() {
    let dir = TestDir::new();
    let folder = dir.path().join("a/b");
    drop(lock(&folder, Some(0.0)).unwrap());
    assert!(folder.is_dir());
}
