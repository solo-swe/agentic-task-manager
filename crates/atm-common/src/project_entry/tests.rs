//! A workspace's entry for a project is one only with a folder; it is read by what it is, refreshed when the project
//! is met again, and listed with what is read then.

use serde_json::json;

use super::ProjectEntry;
use crate::Instant;

const AT: &str = "2026-12-09T10:00:00Z";
const LATER: &str = "2026-12-10T10:00:00Z";

fn at(text: &str) -> Instant {
    Instant::parse(text).unwrap()
}

/// The address is the entry's `path` read as one: a folder's as atm has always written it, or another scheme's
#[test]
fn an_entrys_address_is_its_path() {
    let folder = ProjectEntry::new("p1", "App", "/home/me/app", at(AT));
    assert_eq!(folder.address().unwrap().to_string(), "file:///home/me/app");
    let memory = ProjectEntry::new("p1", "App", "memory:app", at(AT));
    assert_eq!(memory.address().unwrap().scheme(), "memory");
    let none = ProjectEntry::from_value(json!({"path": ""})).unwrap();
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
        assert_eq!(
            ProjectEntry::from_value(no_entry.clone()),
            None,
            "{no_entry}"
        );
    }
    let bare = ProjectEntry::from_value(json!({"path": "/work/a"})).expect("an entry");
    assert_eq!(
        (bare.id(), bare.name(), bare.path(), bare.seen_at()),
        (None, None, "/work/a", None)
    );
    let unreadable =
        ProjectEntry::from_value(json!({"path": "/work/a", "seen_at": "soon"})).unwrap();
    assert_eq!(unreadable.seen_at(), None, "a stamp that isn't a time");
    assert_eq!(bare.folder(), std::path::PathBuf::from("/work/a"));
}

#[test]
fn a_new_entry_was_added_and_seen_when_it_was_listed() {
    let entry = ProjectEntry::new("ab12cd34", "Atlas", "/work/atlas", at(AT));
    assert_eq!(
        serde_json::to_string(&entry).unwrap(),
        r#"{"id":"ab12cd34","name":"Atlas","path":"/work/atlas","added_at":"2026-12-09T10:00:00Z","seen_at":"2026-12-09T10:00:00Z"}"#
    );
    assert_eq!(
        (entry.id(), entry.name(), entry.path(), entry.seen_at()),
        (Some("ab12cd34"), Some("Atlas"), "/work/atlas", Some(at(AT)))
    );
}

#[test]
fn a_refresh_changes_how_it_is_known_and_when_it_was_seen_and_nothing_else() {
    let stored = json!({
        "id": "old", "name": "Old", "path": "/work/a", "added_at": AT, "seen_at": AT, "pinned": true
    });
    let mut entry = ProjectEntry::from_value(stored).unwrap();
    entry.refresh("new", "New", at(LATER));
    assert_eq!(
        entry.to_value(),
        json!({
            "id": "new", "name": "New", "path": "/work/a", "added_at": AT, "seen_at": LATER, "pinned": true
        })
    );
}
