//! A workspace's entry for a project is one only with a folder; it is read by what it is, refreshed when the project
//! is met again, listed with what is read then, and written back as the file had it.

use serde_json::{Value, json};

use super::ProjectEntry;
use crate::{Instant, ProjectId};

const AT: &str = "2026-12-09T10:00:00Z";
const LATER: &str = "2026-12-10T10:00:00Z";

/// The entry the file's `stored` is, none when it is none.
fn entry(stored: Value) -> Option<ProjectEntry> {
    serde_json::from_value(stored).ok()
}

fn at(text: &str) -> Instant {
    Instant::parse(text).unwrap()
}

fn id(text: &str) -> ProjectId {
    ProjectId::parse(text).unwrap()
}

/// The address is the entry's `path` read as one: a folder's as atm has always written it, or another scheme's
#[test]
fn an_entrys_address_is_its_path() {
    let folder = ProjectEntry::new(&id("p1"), "App", "/home/me/app", at(AT));
    assert_eq!(folder.address().unwrap().to_string(), "file:///home/me/app");
    let memory = ProjectEntry::new(&id("p1"), "App", "memory:app", at(AT));
    assert_eq!(memory.address().unwrap().scheme(), "memory");
    let none = entry(json!({"path": ""})).unwrap();
    assert!(none.address().is_err());
}

#[test]
fn an_entry_is_an_object_with_a_folder() {
    for no_entry in [
        json!({"id": "a"}),
        json!({"id": "a", "path": 3}),
        json!({"path": null}),
        json!("/work/a"),
        json!(null),
    ] {
        assert_eq!(entry(no_entry.clone()), None, "{no_entry}");
    }
    let bare = entry(json!({"path": "/work/a"})).expect("an entry");
    assert_eq!(
        (bare.id(), bare.name(), bare.path(), bare.seen_at()),
        (None, None, "/work/a", None)
    );
    let unreadable = entry(json!({"path": "/work/a", "seen_at": "soon"})).unwrap();
    assert_eq!(unreadable.seen_at(), None, "a stamp that isn't a time");
    assert_eq!(bare.folder(), std::path::PathBuf::from("/work/a"));
}

#[test]
fn a_new_entry_was_added_and_seen_when_it_was_listed() {
    let entry = ProjectEntry::new(&id("ab12cd34"), "Atlas", "/work/atlas", at(AT));
    assert_eq!(
        serde_json::to_string(&entry).unwrap(),
        r#"{"id":"ab12cd34","name":"Atlas","path":"/work/atlas","added_at":"2026-12-09T10:00:00Z","seen_at":"2026-12-09T10:00:00Z"}"#
    );
    assert_eq!(
        (entry.id(), entry.name(), entry.path()),
        (Some(&id("ab12cd34")), Some("Atlas"), "/work/atlas")
    );
    assert_eq!(
        (entry.added_at(), entry.seen_at()),
        (Some(at(AT)), Some(at(AT)))
    );
}

#[test]
fn a_refresh_changes_how_it_is_known_and_when_it_was_seen_and_nothing_else() {
    let stored = json!({
        "id": "old", "name": "Old", "path": "/work/a", "added_at": AT, "seen_at": AT, "pinned": true
    });
    let mut refreshed = entry(stored).unwrap();
    refreshed.refresh(&id("new"), "New", at(LATER));
    assert_eq!(
        serde_json::to_string(&refreshed).unwrap(),
        format!(
            r#"{{"id":"new","name":"New","path":"/work/a","added_at":"{AT}","seen_at":"{LATER}","pinned":true}}"#
        )
    );
}

#[test]
fn an_entry_atm_wrote_is_written_back_byte_for_byte() {
    for text in [
        format!(
            r#"{{"id":"p1","name":"App","path":"/work/a","added_at":"{AT}","seen_at":"{LATER}"}}"#
        ),
        format!(r#"{{"path":"C:/work/a","seen_at":"{AT}","id":"p1"}}"#),
        r#"{"path":"/work/a"}"#.to_string(),
    ] {
        let entry: ProjectEntry = serde_json::from_str(&text).unwrap();
        assert_eq!(serde_json::to_string(&entry).unwrap(), text);
    }
}

/// A field of the wrong type (an ID that isn't one too) reads as absent and is written back as it was
#[test]
fn a_malformed_field_reads_as_absent_and_is_kept() {
    let text = r#"{"id":"not an id","name":7,"path":"/work/a","added_at":"soon","seen_at":1}"#;
    let entry: ProjectEntry = serde_json::from_str(text).unwrap();
    assert_eq!(
        (entry.id(), entry.name(), entry.added_at(), entry.seen_at()),
        (None, None, None, None)
    );
    assert_eq!(serde_json::to_string(&entry).unwrap(), text);
    assert_eq!(
        entry.layout.unread_names().collect::<Vec<_>>(),
        ["id", "name", "added_at", "seen_at"]
    );
}

#[test]
fn an_entry_names_its_malformed_fields_not_those_it_doesnt_know() {
    let text = r#"{"id":"not an id","custom":1,"path":"/work/a","added_at":"soon"}"#;
    let entry: ProjectEntry = serde_json::from_str(text).unwrap();
    assert_eq!(
        crate::json_record::held_by_name(&entry.malformed_fields()),
        [("id", "'not an id'".into()), ("added_at", "'soon'".into())]
    );
}
