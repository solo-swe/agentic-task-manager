//! The server's start lock in a state folder, for real (ATM-987): the OS's lock, let go when its holder drops it, so
//! the next `atm service` takes it. A binary of its own, which starts no process: an OS lock is held by every process
//! that holds its open file, and a process another test thread starts holds it until it runs its program, so beside
//! tests that start processes, taking it again at once would fail now and then.

use atm_common::test_dir::TestDir;
use atm_db::{FileServerRecordStore, ServerRecordStore};

#[test]
fn the_lock_is_one_holders_at_a_time_and_let_go_when_dropped() {
    let dir = TestDir::new();
    let one = FileServerRecordStore::at(dir.path());
    let other = FileServerRecordStore::at(dir.path());
    let held = one.try_start_lock().unwrap().expect("taken");
    assert!(other.try_start_lock().unwrap().is_none(), "another's, held");
    drop(held);
    let again = other
        .try_start_lock()
        .unwrap()
        .expect("let go: taken again");
    assert!(one.try_start_lock().unwrap().is_none(), "held again");
    drop(again);
    assert!(one.try_start_lock().unwrap().is_some());
}
