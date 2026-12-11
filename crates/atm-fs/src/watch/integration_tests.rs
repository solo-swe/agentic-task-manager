//! Folders watched for real: told of a change once it settles, a folder not there skipped, a filtered tree watch, and
//! a read that is no change.

use super::*;
use atm_common::subscription::OnChange;
use std::sync::{Arc, mpsc};

fn told() -> (OnChange, mpsc::Receiver<()>) {
    let (send, receive) = mpsc::channel();
    let send = std::sync::Mutex::new(send);
    let on_change: OnChange = Arc::new(move || {
        if let Ok(send) = send.lock() {
            let _ = send.send(());
        }
    });
    (on_change, receive)
}

/// Once the watch is quiet: what was written just before it began may still come in late (`FSEvents` on macOS,
/// inotify's first events on Linux), a few bursts at most; one that never goes quiet (a watch waking itself) fails
fn quiet_after(received: &mpsc::Receiver<()>, what: &str) {
    for _ in 0..10 {
        if received.recv_timeout(SETTLE * 2).is_err() {
            return;
        }
    }
    panic!("{what}: never quiet");
}

#[test]
fn a_folder_that_isnt_there_is_skipped_and_nothing_is_told() {
    let dir = atm_common::test_dir::TestDir::new();
    let (on_change, received) = told();
    let subscription = watch(&[dir.path().join("missing")], on_change).unwrap();
    std::fs::write(dir.path().join("a.txt"), "a").unwrap();
    assert!(
        received.recv_timeout(SETTLE * 3).is_err(),
        "no folder watched"
    );
    drop(subscription);
}

#[test]
fn a_change_in_a_watched_folder_is_told_once_it_settles_until_dropped() {
    let dir = atm_common::test_dir::TestDir::new();
    let (on_change, received) = told();
    let subscription = watch(&[dir.path().to_path_buf()], on_change).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    std::fs::write(dir.path().join("a.txt"), "a").unwrap();
    received
        .recv_timeout(Duration::from_secs(10))
        .expect("told of the change");
    drop(subscription);
    while received.recv_timeout(SETTLE * 2).is_ok() {}
    std::fs::write(dir.path().join("b.txt"), "b").unwrap();
    assert!(
        received.recv_timeout(SETTLE * 3).is_err(),
        "nothing once dropped"
    );
}

#[test]
fn a_filtered_tree_watch_tells_only_the_changes_it_keeps() {
    let dir = atm_common::test_dir::TestDir::new();
    std::fs::create_dir_all(dir.path().join(".git")).unwrap();
    let (on_change, received) = told();
    let keep: PathFilter = Arc::new(|paths: &[PathBuf]| {
        paths
            .iter()
            .any(|p| !p.components().any(|c| c.as_os_str() == ".git"))
    });
    let subscription = watch_tree_where(&[dir.path().to_path_buf()], keep, on_change).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    quiet_after(&received, "the start");
    std::fs::write(dir.path().join(".git/index"), "i").unwrap();
    assert!(
        received.recv_timeout(SETTLE * 4).is_err(),
        "a change in .git/ only is left out"
    );
    std::fs::write(dir.path().join("a.txt"), "a").unwrap();
    received
        .recv_timeout(Duration::from_secs(10))
        .expect("told of a change it keeps");
    drop(subscription);
}

/// Linux reports a read as an event (access): a watch tells changes only, so reading a watched file tells nothing,
/// and a `keep` that reads files (git checking its ignore rules) doesn't wake its own watch again and again
#[test]
fn reading_a_watched_file_tells_nothing_and_a_keep_that_reads_never_wakes_itself() {
    let dir = atm_common::test_dir::TestDir::new();
    let file = dir.path().join("a.txt");
    std::fs::write(&file, "a").unwrap();
    let read = file.clone();
    let (on_change, received) = told();
    let keep: PathFilter = Arc::new(move |_: &[PathBuf]| {
        let _ = std::fs::read_to_string(&read);
        true
    });
    let tree = watch_tree_where(&[dir.path().to_path_buf()], keep, on_change.clone()).unwrap();
    let flat = watch(&[dir.path().to_path_buf()], on_change).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    quiet_after(&received, "the start");
    for _ in 0..3 {
        let _ = std::fs::read_to_string(&file).unwrap();
    }
    assert!(
        received.recv_timeout(SETTLE * 4).is_err(),
        "a read is no change"
    );
    std::fs::write(&file, "b").unwrap();
    received
        .recv_timeout(Duration::from_secs(10))
        .expect("a write is told");
    // Told for the write by each watch, then quiet: the keep's own read doesn't start another round
    quiet_after(&received, "after the write");
    drop((tree, flat));
}

#[test]
fn a_tree_watch_tells_a_change_deep_in_a_subfolder() {
    let dir = atm_common::test_dir::TestDir::new();
    let deep = dir.path().join("a/b");
    std::fs::create_dir_all(&deep).unwrap();
    let (on_change, received) = told();
    let subscription = watch_tree(&[dir.path().to_path_buf()], on_change).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    std::fs::write(deep.join("c.txt"), "c").unwrap();
    received
        .recv_timeout(Duration::from_secs(10))
        .expect("told of the change below");
    drop(subscription);
}
