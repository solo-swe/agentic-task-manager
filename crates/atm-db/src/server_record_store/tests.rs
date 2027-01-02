use atm_common::dashboard::SERVER_RECORD;
use atm_common::server_record::{ServerIdentity, ServerRecord};
use atm_common::test_dir::TestDir;

use super::{
    FileServerRecordStore, MemoryServerRecordStore, SERVER_LOCK, ServerRecordStore, lock_taken,
};

fn record(pid: u32) -> ServerRecord {
    ServerRecord {
        server: ServerIdentity {
            pid,
            port: 7777,
            version: Some("0.49.0".into()),
            build: None,
            checkout: None,
            home: None,
            folder: None,
        },
        plugin_root: Some("/opt/atm/bin/atm".into()),
        started_at: None,
    }
}

#[test]
fn a_record_is_kept_forgotten_only_when_it_names_the_server_and_removed() {
    let dir = TestDir::new();
    let file = FileServerRecordStore::at(dir.path());
    let memory = MemoryServerRecordStore::default();
    for store in [&file as &dyn ServerRecordStore, &memory] {
        assert_eq!(store.record(), None);
        store.keep(&record(42)).unwrap();
        assert_eq!(store.record(), Some(record(42)));
        store.forget(7);
        assert_eq!(store.record(), Some(record(42)), "a newer server's is left");
        store.forget(42);
        assert_eq!(store.record(), None);
        store.keep(&record(43)).unwrap();
        store.remove();
        assert_eq!(store.record(), None);
    }
}

#[test]
fn the_file_is_the_users_alone_and_one_that_isnt_a_record_is_none() {
    let dir = TestDir::new();
    let store = FileServerRecordStore::at(dir.path());
    store.keep(&record(42)).unwrap();
    let text = std::fs::read_to_string(dir.path().join(SERVER_RECORD)).unwrap();
    assert!(
        text.ends_with("}\n") && text.contains("\"pid\": 42"),
        "{text}"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.path().join(SERVER_RECORD))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    std::fs::write(dir.path().join(SERVER_RECORD), r#"{"port": 1}"#).unwrap();
    assert_eq!(store.record(), None);
    let blocked = TestDir::new();
    std::fs::write(blocked.path().join("state"), "").unwrap();
    let refused = FileServerRecordStore::at(&blocked.path().join("state"))
        .keep(&record(42))
        .unwrap_err();
    assert!(refused.to_string().contains(SERVER_RECORD), "{refused}");
}

#[test]
fn the_memory_lock_is_taken_by_one_at_a_time() {
    let store = MemoryServerRecordStore::default();
    let held = store.try_start_lock().unwrap().expect("taken");
    assert!(store.try_start_lock().unwrap().is_none(), "held");
    drop(held);
    assert!(store.try_start_lock().unwrap().is_some(), "let go");
}

#[test]
fn the_files_lock_is_the_os_lock_on_its_file() {
    let dir = TestDir::new();
    let home = dir.path().join("state");
    let store = FileServerRecordStore::at(&home);
    let _held = store.try_start_lock().unwrap().expect("taken");
    assert!(home.join(SERVER_LOCK).is_file());
    assert!(store.try_start_lock().unwrap().is_none(), "held");

    let old = TestDir::new();
    std::fs::create_dir_all(old.path().join(SERVER_LOCK).join("owner")).unwrap();
    let store = FileServerRecordStore::at(old.path());
    assert!(
        store.try_start_lock().unwrap().is_some(),
        "an old lock folder is no lock"
    );
    assert!(old.path().join(SERVER_LOCK).is_file());

    let blocked = TestDir::new();
    std::fs::write(blocked.path().join("state"), "").unwrap();
    let refused = FileServerRecordStore::at(&blocked.path().join("state"))
        .try_start_lock()
        .unwrap_err();
    assert!(refused.to_string().contains("state"), "{refused}");
}

#[test]
fn a_try_at_an_os_lock_is_taken_held_or_refused() {
    use std::fs::TryLockError;
    assert!(lock_taken(Ok(())).unwrap());
    assert!(!lock_taken(Err(TryLockError::WouldBlock)).unwrap());
    let refused = lock_taken(Err(TryLockError::Error(std::io::Error::other(
        "no locks here",
    ))));
    assert_eq!(refused.unwrap_err().to_string(), "no locks here");
}
