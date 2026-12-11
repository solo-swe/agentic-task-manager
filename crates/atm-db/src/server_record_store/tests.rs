//! The server's record, on each backend: none at first, kept, forgotten only when it names the server, removed; the
//! file's own cases: written private to the user as one JSON line, one that isn't a record read as none, one that
//! can't be written refused.

use atm_common::dashboard::SERVER_RECORD;
use atm_common::server_record::{ServerIdentity, ServerRecord};
use atm_common::test_dir::TestDir;

use super::{FileServerRecordStore, MemoryServerRecordStore, ServerRecordStore};

fn record(pid: u32) -> ServerRecord {
    ServerRecord {
        server: ServerIdentity {
            pid,
            port: 7777,
            version: Some("0.49.0".into()),
            build: None,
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
    // A state folder that is a file: refused
    let blocked = TestDir::new();
    std::fs::write(blocked.path().join("state"), "").unwrap();
    let refused = FileServerRecordStore::at(&blocked.path().join("state"))
        .keep(&record(42))
        .unwrap_err();
    assert!(refused.to_string().contains(SERVER_RECORD), "{refused}");
}
