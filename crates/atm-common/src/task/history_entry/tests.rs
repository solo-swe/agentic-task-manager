//! A history entry's fields, typed: as written when they are what they should be, absent when missing or of another
//! type, and the entry written back as stored.

use serde_json::{Value, json};

use super::HistoryEntry;
use crate::{Actor, BlockedOn, Instant, Outcome};

fn entry(value: &Value) -> HistoryEntry {
    serde_json::from_value(value.clone()).unwrap()
}

fn at(text: &str) -> Instant {
    Instant::parse(text).unwrap()
}

#[test]
fn each_field_reads_as_written() {
    let e = entry(&json!({
        "from": "2026-01-01T00:00:00Z", "to": "2026-01-02T00:00:00Z", "by": "claude:1", "on": "user",
        "outcome": "lapsed", "sprint": "S1", "at": "2026-01-03T00:00:00Z", "reason": "tests failed"
    }));
    assert_eq!(
        (e.by(), e.on(), e.outcome(), e.reason()),
        (
            Some(&Actor::named("claude:1")),
            Some(BlockedOn::User),
            Some(Outcome::Lapsed),
            Some("tests failed")
        )
    );
    assert_eq!(e.sprint().map(crate::SprintId::as_str), Some("S1"));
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
    let e = entry(&json!({"from": "t1", "to": "2026-01-02", "at": ""}));
    assert_eq!([e.from(), e.to(), e.at()], [None; 3]);
    assert!(!e.is_open(), "an end that isn't a time is an end still");
}

#[test]
fn a_missing_field_or_one_of_another_type_reads_as_absent_and_is_written_back() {
    for stored in [
        json!({}),
        json!({"from": 1, "to": null, "by": ["x"], "on": {}, "outcome": 3, "sprint": true, "at": 2.5, "reason": false}),
        json!({"sprint": "not $ a sprint"}),
        // A text that isn't one of the field's words reads as absent too
        json!({"on": "nobody", "outcome": "later"}),
    ] {
        let e = entry(&stored);
        assert_eq!(
            (e.by(), e.on(), e.outcome(), e.reason()),
            (None, None, None, None),
            "{stored}"
        );
        assert_eq!(e.sprint(), None, "{stored}");
        assert_eq!([e.from(), e.to(), e.at()], [None; 3], "{stored}");
        assert_eq!(serde_json::to_value(&e).unwrap(), stored);
    }
}

#[test]
fn an_empty_text_is_kept_for_the_reader_to_judge() {
    assert_eq!(entry(&json!({"by": ""})).by(), Some(&Actor::named("")));
}

#[test]
fn only_an_entry_with_nothing_at_all_is_empty() {
    assert!(entry(&json!({})).is_empty());
    assert!(!entry(&json!({"x": 1})).is_empty());
    assert!(!entry(&json!({"reason": "r"})).is_empty());
}

/// A new entry's fields are written in the order the task file has always had them, whatever the history
#[test]
fn new_entries_are_written_in_the_task_files_order() {
    let (from, to) = (at("2026-01-01T00:00:00Z"), at("2026-01-02T00:00:00Z"));
    let mut attempt = HistoryEntry::interval(from, to, None, Some(Outcome::Lapsed));
    attempt.worked_by("claude:1".into());
    assert_eq!(
        serde_json::to_string(&attempt).unwrap(),
        r#"{"from":"2026-01-01T00:00:00Z","to":"2026-01-02T00:00:00Z","outcome":"lapsed","by":"claude:1"}"#
    );
    let block = HistoryEntry::interval(from, to, Some(BlockedOn::User), None);
    assert_eq!(
        serde_json::to_string(&block).unwrap(),
        r#"{"from":"2026-01-01T00:00:00Z","to":"2026-01-02T00:00:00Z","on":"user"}"#
    );
    let mut stay = HistoryEntry::stay(crate::SprintId::parse("S1").unwrap(), from);
    assert!(stay.is_open());
    stay.end(to);
    assert!(!stay.is_open());
    assert_eq!(
        serde_json::to_string(&stay).unwrap(),
        r#"{"sprint":"S1","from":"2026-01-01T00:00:00Z","to":"2026-01-02T00:00:00Z"}"#
    );
}

#[test]
fn an_end_goes_after_what_the_entry_had() {
    let mut stay = entry(&json!({"from": "2026-01-01T00:00:00Z", "sprint": "S1", "note": "x"}));
    stay.end(at("2026-01-02T00:00:00Z"));
    assert_eq!(
        serde_json::to_string(&stay).unwrap(),
        r#"{"from":"2026-01-01T00:00:00Z","sprint":"S1","note":"x","to":"2026-01-02T00:00:00Z"}"#
    );
}
