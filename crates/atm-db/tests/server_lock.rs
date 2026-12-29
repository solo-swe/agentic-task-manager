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
