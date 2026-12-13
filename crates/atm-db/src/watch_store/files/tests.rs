//! The file backend's own cases: its files, named as atm has always named them; an older atm's cursor without its
//! time, and its one shared lease; what can't be read read as none. What every backend promises is
//! `watch_store::tests`.

use std::path::PathBuf;

use atm_common::Actor;
use atm_common::Instant;
use atm_common::home::keyed_file_name;
use atm_common::review_watch::{WatchCursor, WatchReader};
use atm_common::test_dir::TestDir;

use super::{FileWatchStore, WATCHES_FOLDER};
use crate::watch_store::{WatchKey, WatchStore};

fn key() -> WatchKey {
    WatchKey {
        project: Some(PathBuf::from("/a")),
        agent: Actor::from("claude:A"),
    }
}

fn now() -> Instant {
    Instant::from_unix_seconds(1_777_622_400)
}

/// The watch's cursor's file for `key()`, as atm has always named it.
fn cursor_file(dir: &TestDir) -> PathBuf {
    dir.path()
        .join(WATCHES_FOLDER)
        .join(keyed_file_name("/a\u{0}claude:A", ".json"))
}

#[test]
fn its_files_are_named_after_the_key_as_atm_has_always_named_them() {
    let dir = TestDir::new();
    let store = FileWatchStore::at(dir.path());
    store.keep_cursor(&key(), WatchReader::Watch, &mut |_| WatchCursor::default());
    store.keep_cursor(&key(), WatchReader::Inbox, &mut |_| WatchCursor::default());
    store.renew_lease(&key(), 7, now());
    store.keep_reminder(
        &key(),
        &atm_common::review_watch::WatchReminder::new(now(), Vec::new()),
    );
    store.keep_commit_files(
        Some(&PathBuf::from("/a")),
        &std::collections::HashMap::new(),
    );
    let cursor = cursor_file(&dir);
    for file in [
        cursor.clone(),
        cursor.with_extension("inbox"),
        cursor.with_extension("7.live"),
        cursor.with_extension("reminded"),
        dir.path()
            .join(WATCHES_FOLDER)
            .join(keyed_file_name("/a", ".commits.json")),
    ] {
        assert!(file.is_file(), "{}", file.display());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&cursor).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[test]
fn an_older_atms_cursor_was_written_when_its_file_was_and_one_that_cant_be_read_is_none() {
    let dir = TestDir::new();
    let store = FileWatchStore::at(dir.path());
    let file = cursor_file(&dir);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, r#"{"seen":["c1"],"statuses":{}}"#).unwrap();
    let modified = Instant::from(std::fs::metadata(&file).unwrap().modified().unwrap());
    let older = store.cursor(&key(), WatchReader::Watch).unwrap();
    assert_eq!(
        (older.seen, older.written),
        (vec!["c1".to_string()], Some(modified))
    );
    std::fs::write(&file, "not json").unwrap();
    assert_eq!(store.cursor(&key(), WatchReader::Watch), None);
    // Changed from none, then
    store.keep_cursor(&key(), WatchReader::Watch, &mut |kept| {
        assert_eq!(kept, None);
        WatchCursor::default()
    });
    assert!(store.cursor(&key(), WatchReader::Watch).is_some());
}

#[test]
fn an_older_atms_one_shared_lease_holds_too_and_one_run_out_is_removed() {
    let dir = TestDir::new();
    let store = FileWatchStore::at(dir.path());
    let shared = cursor_file(&dir).with_extension("live");
    std::fs::create_dir_all(shared.parent().unwrap()).unwrap();
    std::fs::write(&shared, (now().unix_seconds() + 60).to_string()).unwrap();
    // Beside it, what isn't a lease of this key: another's lease, another file of its own
    let anothers = dir
        .path()
        .join(WATCHES_FOLDER)
        .join(keyed_file_name("/b\u{0}claude:A", ".1.live"));
    std::fs::write(&anothers, "0").unwrap();
    assert!(store.any_lease_holds(&key(), now()));
    std::fs::write(&shared, "0").unwrap();
    assert!(!store.any_lease_holds(&key(), now()));
    assert!(!shared.exists(), "run out: removed");
    assert!(anothers.exists(), "another's: left");
}

#[test]
fn a_reminder_or_commits_that_cant_be_read_are_none_and_nothing_is_kept_where_the_folder_cant_be_made()
 {
    let dir = TestDir::new();
    let store = FileWatchStore::at(dir.path());
    let file = cursor_file(&dir);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file.with_extension("reminded"), "not json").unwrap();
    assert_eq!(store.reminder(&key()), None);
    std::fs::write(
        dir.path()
            .join(WATCHES_FOLDER)
            .join(keyed_file_name("/a", ".commits.json")),
        "[",
    )
    .unwrap();
    assert!(store.commit_files(Some(&PathBuf::from("/a"))).is_empty());
    // A file where the folder would be: nothing kept, nothing refused
    let blocked = TestDir::new();
    std::fs::write(blocked.path().join(WATCHES_FOLDER), "").unwrap();
    let store = FileWatchStore::at(blocked.path());
    store.keep_cursor(&key(), WatchReader::Watch, &mut |_| WatchCursor::default());
    store.renew_lease(&key(), 1, now());
    assert_eq!(store.cursor(&key(), WatchReader::Watch), None);
    assert!(!store.any_lease_holds(&key(), now()));
}
