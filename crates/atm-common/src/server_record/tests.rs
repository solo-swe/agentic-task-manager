//! The server's record and its whoami answer: read leniently (a field of the wrong type absent, only the process and
//! the port required), written back as the server writes them.

use serde_json::json;

use super::{ServerIdentity, ServerRecord};
use crate::Instant;

fn at(text: &str) -> Instant {
    Instant::parse(text).unwrap()
}

/// A record the server wrote is read whole and written back the same
#[test]
fn a_record_is_read_and_written_as_the_server_writes_it() {
    let text = r#"{"pid":42,"port":8765,"version":"0.60.0","build":"b1","plugin_root":"/opt/atm/bin/atm","home":"abcd","started_at":"2026-05-01T08:00:00Z"}"#;
    let record = ServerRecord::parse(text).expect("a record");
    assert_eq!(
        record,
        ServerRecord {
            pid: 42,
            port: 8765,
            version: Some("0.60.0".into()),
            build: Some("b1".into()),
            plugin_root: Some("/opt/atm/bin/atm".into()),
            home: Some("abcd".into()),
            started_at: Some(at("2026-05-01T08:00:00Z")),
        }
    );
    assert_eq!(serde_json::to_string(&record).unwrap(), text);
}

/// Not JSON, not an object, or without a pid or port that is one: no record
#[test]
fn a_text_without_a_process_and_a_port_is_no_record() {
    for unreadable in [
        "not json",
        "[1, 2]",
        "7",
        r#"{"port": 7777}"#,
        r#"{"pid": 42}"#,
        r#"{"pid": "42", "port": 7777}"#,
        r#"{"pid": 42, "port": -1}"#,
        r#"{"pid": 42, "port": 70000}"#,
        r#"{"pid": 18446744073709551615, "port": 7777}"#,
    ] {
        assert_eq!(ServerRecord::parse(unreadable), None, "{unreadable}");
    }
}

/// The other fields are what they say, or absent when they aren't what they should be; a start time written with a
/// fraction of a second is read to the second, and one that isn't a time is absent
#[test]
fn a_records_other_fields_are_read_leniently() {
    let bare = ServerRecord::parse(r#"{"pid": 42, "port": 7777}"#).expect("a record");
    assert_eq!(
        (
            bare.version,
            bare.build,
            bare.plugin_root,
            bare.home,
            bare.started_at
        ),
        (None, None, None, None, None)
    );
    assert_eq!(
        serde_json::to_value(ServerRecord::parse(r#"{"pid": 42, "port": 7777}"#).unwrap()).unwrap(),
        json!({"pid": 42, "port": 7777}),
        "nothing absent written"
    );
    let odd = ServerRecord::parse(
        r#"{"pid": 42, "port": 7777, "version": 7, "build": null, "home": [], "started_at": "soon"}"#,
    )
    .expect("a record");
    assert_eq!(
        (odd.version, odd.build, odd.home, odd.started_at),
        (None, None, None, None)
    );
    for (written, read) in [
        ("2026-05-01T08:00:00.123Z", "2026-05-01T08:00:00Z"),
        ("2026-05-01T10:00:00+02:00", "2026-05-01T08:00:00Z"),
    ] {
        let record =
            ServerRecord::parse(&json!({"pid": 1, "port": 1, "started_at": written}).to_string())
                .unwrap();
        assert_eq!(record.started_at, Some(at(read)), "{written}");
    }
    let numbered = ServerRecord::parse(r#"{"pid": 1, "port": 1, "started_at": 7}"#).unwrap();
    assert_eq!(numbered.started_at, None);
}

/// whoami's answer is an atm server's only with `atm` true and a pid; the rest is read leniently, a per-project
/// server's task folder too
#[test]
fn a_whoami_answer_is_an_atm_servers_identity() {
    let identity =
        ServerIdentity::parse(r#"{"atm": true, "pid": 42, "port": 8765, "version": "0.60.0", "build": "b1", "home": "abcd"}"#)
            .expect("an identity");
    assert_eq!(
        identity,
        ServerIdentity {
            pid: 42,
            port: Some(8765),
            version: Some("0.60.0".into()),
            build: Some("b1".into()),
            home: Some("abcd".into()),
            folder: None,
        }
    );
    let old =
        ServerIdentity::parse(r#"{"atm": 1, "pid": 7, "folder": "/work/a/.agentic-task-manager"}"#)
            .expect("an old server's");
    assert_eq!(
        (old.folder.as_deref(), old.home, old.port),
        (Some("/work/a/.agentic-task-manager"), None, None)
    );
    for not_atm in [
        r#"{"pid": 42}"#,
        r#"{"atm": false, "pid": 42}"#,
        r#"{"atm": true}"#,
        r#"{"atm": true, "pid": "42"}"#,
        "[]",
        "nothing",
    ] {
        assert_eq!(ServerIdentity::parse(not_atm), None, "{not_atm}");
    }
    let odd = ServerIdentity::parse(r#"{"atm": true, "pid": 1, "port": "x", "home": 3}"#).unwrap();
    assert_eq!((odd.port, odd.home), (None, None));
}
