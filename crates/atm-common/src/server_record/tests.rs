use serde_json::json;

use super::{ServerIdentity, ServerRecord};
use crate::Instant;

fn at(text: &str) -> Instant {
    Instant::parse(text).unwrap()
}

fn server(pid: u32, port: u16) -> ServerIdentity {
    ServerIdentity {
        pid,
        port,
        version: None,
        build: None,
        checkout: None,
        home: None,
        folder: None,
    }
}

#[test]
fn a_record_is_read_and_written_as_the_server_writes_it() {
    let text = r#"{"pid":42,"port":8765,"version":"0.60.0","build":"b1","home":"abcd","plugin_root":"/opt/atm/bin/atm","started_at":"2026-05-01T08:00:00Z"}"#;
    let record = ServerRecord::parse(text).expect("a record");
    assert_eq!(
        record,
        ServerRecord {
            server: ServerIdentity {
                version: Some("0.60.0".into()),
                build: Some("b1".into()),
                home: Some("abcd".into()),
                ..server(42, 8765)
            },
            plugin_root: Some("/opt/atm/bin/atm".into()),
            started_at: Some(at("2026-05-01T08:00:00Z")),
        }
    );
    assert_eq!(serde_json::to_string(&record).unwrap(), text);
}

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

#[test]
fn a_records_other_fields_are_read_leniently() {
    let bare = ServerRecord::parse(r#"{"pid": 42, "port": 7777}"#).expect("a record");
    assert_eq!(
        bare,
        ServerRecord {
            server: server(42, 7777),
            plugin_root: None,
            started_at: None
        }
    );
    assert_eq!(
        serde_json::to_value(&bare).unwrap(),
        json!({"pid": 42, "port": 7777}),
        "nothing absent written"
    );
    let odd = ServerRecord::parse(
        r#"{"pid": 42, "port": 7777, "version": 7, "build": null, "home": [], "plugin_root": 1, "started_at": "soon"}"#,
    )
    .expect("a record");
    assert_eq!(
        odd,
        ServerRecord {
            server: server(42, 7777),
            plugin_root: None,
            started_at: None
        }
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

#[test]
fn a_whoami_answer_is_an_atm_servers_identity() {
    let identity =
        ServerIdentity::parse(r#"{"atm": true, "pid": 42, "port": 8765, "version": "0.60.0", "build": "b1", "checkout": "main.4499dac", "home": "abcd"}"#, 1)
            .expect("an identity");
    assert_eq!(
        identity,
        ServerIdentity {
            version: Some("0.60.0".into()),
            build: Some("b1".into()),
            checkout: Some("main.4499dac".into()),
            home: Some("abcd".into()),
            ..server(42, 8765)
        }
    );
    let old = ServerIdentity::parse(
        r#"{"atm": true, "pid": 7, "folder": "/work/a/.agentic-task-manager"}"#,
        8800,
    )
    .expect("an old server's");
    assert_eq!(
        (old.folder.as_deref(), old.home, old.port),
        (Some("/work/a/.agentic-task-manager"), None, 8800)
    );
    for not_atm in [
        r#"{"pid": 42, "port": 1}"#,
        r#"{"atm": false, "pid": 42, "port": 1}"#,
        r#"{"atm": 1, "pid": 42, "port": 1}"#,
        r#"{"atm": true}"#,
        r#"{"atm": true, "pid": "42", "port": 1}"#,
        "[]",
        "nothing",
    ] {
        assert_eq!(ServerIdentity::parse(not_atm, 1), None, "{not_atm}");
    }
    let odd = ServerIdentity::parse(
        r#"{"atm": true, "pid": 1, "port": "x", "version": [], "home": 3}"#,
        2,
    )
    .unwrap();
    assert_eq!(odd, server(1, 2), "a port that isn't one is the one asked");
}
