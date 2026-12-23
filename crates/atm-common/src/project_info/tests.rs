//! The project's settings read as their types, written back as the file had them, and changed by name.

use serde_json::{Value, json};

use super::{Creation, LabelEntry, LeaseMinutes, ProjectInfo, put};
use crate::{Date, Instant, ProjectKey, ProjectUid};

fn info(value: Value) -> ProjectInfo {
    serde_json::from_value(value).unwrap()
}

fn text(info: &ProjectInfo) -> String {
    serde_json::to_string(info).unwrap()
}

/// A collection without settings of its own takes the format and key as these have them, and nothing else; with
/// neither, only its collection
#[test]
fn a_collections_settings_are_its_collection_with_their_format_and_key() {
    let tasks = info(json!({"project": "p", "format": 2, "key": "ATM", "review": "none"}));
    assert_eq!(
        text(&tasks.for_collection(crate::Collection::Inbox)),
        r#"{"format":2,"key":"ATM","collection":"inbox"}"#
    );
    assert_eq!(
        text(&info(json!({"project": "p"})).for_collection(crate::Collection::Inbox)),
        r#"{"collection":"inbox"}"#
    );
    assert_eq!(
        text(&tasks.for_collection(crate::Collection::Tasks)),
        r#"{"format":2,"key":"ATM"}"#
    );
}

/// What a store keeping its lists apart reads: each entry it can read, in order, and the rest
#[test]
fn the_listed_entries_read_in_their_order_and_the_rest_without_them() {
    let settings = info(json!({
        "key": "ATM",
        "statuses": [{"id": "todo", "kind": "todo"}, 3],
        "sprints": [{"id": "S1"}, {"goal": "no id"}],
        "releases": [{"id": "v1"}],
        "review": "async"
    }));
    let statuses: Vec<Option<&str>> = settings.status_entries().map(|e| e.id()).collect();
    assert_eq!(statuses, [Some("todo")]);
    let sprints: Vec<&str> = settings.sprint_entries().map(|s| s.id().as_str()).collect();
    assert_eq!(sprints, ["S1"]);
    let releases: Vec<&str> = settings
        .release_entries()
        .map(|r| r.id().as_str())
        .collect();
    assert_eq!(releases, ["v1"]);
    assert_eq!(
        text(&settings.without_listed()),
        r#"{"key":"ATM","review":"async"}"#
    );
    assert_eq!(info(json!({})).sprint_entries().count(), 0);
}

/// What atm wrote of any settings, read again, is written byte for byte
#[test]
fn settings_atm_wrote_are_written_back_byte_for_byte() {
    for stored in [
        "{}",
        r#"{"project":"Atlas","key":"ATM","format":2,"id":"ab12","created":"2026-01-02","next_number":7}"#,
        r#"{"z":1,"key_history":["T","OLD"],"labels":["ux",{"id":"api","label":"API","x":1},4],"deleted":[{"id":null,"key":"T-1","at":"2026-01-01T00:00:00Z","by":"a"}]}"#,
        r#"{"statuses":[{"id":"a","kind":"todo","color":"red"},"b",{"kind":"x"}],"default_priority":"P1"}"#,
        r#"{"sprints":[{"id":"A","x":1},{"goal":"G","id":"B","state":"active"},"junk"],"releases":[{"id":"1.0"}],"components":[{"id":"cli"}]}"#,
        r#"{"workflow":{"type":"direct","own":1},"archive":{"keep_days":7.0,"auto":true,"more":[]},"dashboard":{"listed":false}}"#,
        r#"{"lease_minutes":" 45 ","archived":3,"archived_at":"2026-12-09T10:00:00Z","logo":"art/x.svg","phases":[{"id":1,"name":"P"},2]}"#,
        r#"{"created":"2026-01-02T03:04:05Z","review":"async","sprint_names":"time","repository":"https://x/y"}"#,
    ] {
        let written = text(&serde_json::from_str::<ProjectInfo>(stored).unwrap());
        let again: ProjectInfo = serde_json::from_str(&written).unwrap();
        assert_eq!(text(&again), written, "{stored}");
    }
    assert_eq!(
        text(&info(
            json!({"project": "Atlas", "key": "ATM", "format": 2, "id": "ab12"})
        )),
        r#"{"id":"ab12","project":"Atlas","format":2,"key":"ATM"}"#,
        "in the order its type declares the settings"
    );
}

#[test]
fn a_setting_of_the_wrong_type_reads_as_absent_and_is_kept_as_the_file_has_it() {
    let stored = r#"{"id":"","project":3,"key":"x y","format":"2","next_number":-1,"next_id":1.5,"logo":{},"created":"soon","archived_at":"today","workflow":"direct","statuses":"x","sprints":{},"labels":"ux","dashboard":false,"archive":7,"lease_minutes":[1],"review":null}"#;
    let read: ProjectInfo = serde_json::from_str(stored).unwrap();
    assert_eq!(read.id, None);
    assert_eq!(read.project, None);
    assert_eq!(read.key, None);
    assert_eq!(read.format, None);
    assert_eq!(read.next_number, None);
    assert_eq!(read.next_id, None);
    assert_eq!(read.logo, None);
    assert_eq!(read.created, None);
    assert_eq!(read.archived_at, None);
    assert_eq!(read.workflow, None);
    assert_eq!(read.statuses, None);
    assert_eq!(read.sprints, None);
    assert_eq!(read.labels, None);
    assert_eq!(read.dashboard, None);
    assert_eq!(read.archive, None);
    assert_eq!(read.lease_minutes, None);
    assert_eq!(read.review, None);
    assert!(read.is_empty(), "nothing it reads");
}

#[test]
fn each_setting_reads_as_its_type() {
    let read = info(json!({
        "id": "ab12", "key": "ATM", "created": "2026-01-02", "lease_minutes": 30, "format": 2,
        "labels": ["ux", {"id": "api", "label": "API"}], "phases": [{"id": 1, "name": "One"}, "two"]
    }));
    assert_eq!(read.id, Some(ProjectUid::parse("ab12").unwrap()));
    assert_eq!(read.key, Some(ProjectKey::parse("ATM").unwrap()));
    assert_eq!(
        read.created,
        Some(Creation::Day(Date::parse("2026-01-02").unwrap()))
    );
    assert_eq!(
        info(json!({"created": "2026-01-02T03:04:05Z"})).created,
        Some(Creation::Time(
            Instant::parse("2026-01-02T03:04:05Z").unwrap()
        ))
    );
    assert_eq!(
        read.lease_minutes.as_ref().and_then(LeaseMinutes::minutes),
        Some(30.0)
    );
    assert_eq!(read.format, Some(2));
    assert_eq!(
        read.labels()
            .map(|l| (l.id(), l.label()))
            .collect::<Vec<_>>(),
        [(Some("ux"), None), (Some("api"), Some("API"))]
    );
    assert_eq!(
        read.phases()
            .map(|p| (p.id(), p.name()))
            .collect::<Vec<_>>(),
        [(Some(1), Some("One"))],
        "an entry that isn't a phase is none"
    );
    assert!(matches!(
        read.labels().next(),
        Some(LabelEntry::Name(name)) if name == "ux"
    ));
}

#[test]
fn empty_settings_say_nothing() {
    assert!(ProjectInfo::default().is_empty());
    assert!(info(json!({})).is_empty());
    assert!(!info(json!({"key": "ATM"})).is_empty());
    for nothing_read in [json!({"x": 1}), json!({"key": 3})] {
        assert!(info(nothing_read.clone()).is_empty(), "{nothing_read}");
    }
}

#[test]
fn settings_are_named_in_the_order_their_type_declares_them() {
    let mut read = info(json!({"review": "none", "next_number": "x", "z": 1, "project": "A"}));
    put(&mut read.next_number, 4);
    assert_eq!(
        read.names().collect::<Vec<_>>(),
        ["project", "next_number", "review"]
    );
}

#[test]
fn a_setting_removed_goes() {
    let mut read = info(json!({"logo": "a.svg", "key": 3, "own": 1, "project": "P"}));
    assert!(read.remove("logo"));
    assert!(!read.remove("key"), "read as absent");
    assert!(!read.remove("own"), "one this atm doesn't type");
    assert!(!read.remove("logo"), "gone already");
    assert_eq!(read.names().collect::<Vec<_>>(), ["project"]);
}

#[test]
fn a_setting_adopted_is_the_others_as_they_have_it() {
    let given = info(json!({"labels": ["api"], "review": 5}));
    let mut read = info(json!({"review": "async", "labels": ["ux"], "key": "ATM"}));
    for name in ["labels", "review", "description"] {
        read.adopt(&given, name);
    }
    assert_eq!(read.names().collect::<Vec<_>>(), ["key", "labels"]);
    assert_eq!(read.review, None, "absent there");
}

#[test]
fn settings_are_the_same_by_name() {
    let one = info(json!({"key": "ATM", "format": 2, "labels": ["ux"]}));
    let other = info(json!({"key": "ATM", "format": 3, "labels": ["ux", 5]}));
    assert!(one.same_as(&other, "key"));
    assert!(!one.same_as(&other, "format"));
    assert!(one.same_as(&other, "missing"));
    assert!(one.same_as(&other, "labels"), "5 is read as no label");
    assert!(!one.same_as(&info(json!({})), "key"));
}

#[test]
fn the_workflow_is_checked_and_its_defaults_filled_in() {
    assert_eq!(ProjectInfo::default().workflow().unwrap(), None);
    let read = info(json!({"workflow": {"type": "direct"}}))
        .workflow()
        .unwrap()
        .unwrap();
    assert_eq!((read.verify(), read.max_rounds()), (Some(true), Some(3)));
    assert_eq!(
        info(json!({"workflow": {"type": "x"}}))
            .workflow()
            .unwrap_err()
            .to_string(),
        "meta.workflow.type must be one of direct, pull-request"
    );
}
