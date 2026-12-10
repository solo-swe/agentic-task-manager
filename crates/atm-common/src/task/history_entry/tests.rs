//! A history entry's fields, read by name: as written when texts, absent when missing or of another type.

use serde_json::{Map, Value, json};

use super::HistoryEntry;
use crate::Instant;

fn stored(value: &Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap()
}

#[test]
fn each_field_reads_as_written() {
    let entry = stored(&json!({
        "from": "2026-01-01T00:00:00Z", "to": "2026-01-02T00:00:00Z", "by": "claude:1", "on": "user",
        "sprint": "S1", "at": "2026-01-03T00:00:00Z", "reason": "tests failed"
    }));
    let e = HistoryEntry::new(&entry);
    assert_eq!(
        [e.by(), e.on(), e.sprint(), e.reason()],
        [
            Some("claude:1"),
            Some("user"),
            Some("S1"),
            Some("tests failed")
        ]
    );
    assert_eq!(
        [e.from(), e.to(), e.at()],
        [
            "2026-01-01T00:00:00Z",
            "2026-01-02T00:00:00Z",
            "2026-01-03T00:00:00Z"
        ]
        .map(Instant::parse)
    );
}

#[test]
fn a_time_that_isnt_one_reads_as_absent() {
    let entry = stored(&json!({"from": "t1", "to": "2026-01-02", "at": ""}));
    let e = HistoryEntry::new(&entry);
    assert_eq!([e.from(), e.to(), e.at()], [None; 3]);
}

#[test]
fn a_missing_field_or_one_of_another_type_reads_as_absent() {
    for entry in [
        json!({}),
        json!({"from": 1, "to": null, "by": ["x"], "on": {}, "sprint": true, "at": 2.5, "reason": false}),
    ] {
        let entry = stored(&entry);
        let e = HistoryEntry::new(&entry);
        assert_eq!(
            [e.by(), e.on(), e.sprint(), e.reason()],
            [None; 4],
            "{entry:?}"
        );
        assert_eq!([e.from(), e.to(), e.at()], [None; 3], "{entry:?}");
    }
}

#[test]
fn an_empty_text_is_kept_for_the_reader_to_judge() {
    let entry = stored(&json!({"by": ""}));
    assert_eq!(HistoryEntry::new(&entry).by(), Some(""));
}
