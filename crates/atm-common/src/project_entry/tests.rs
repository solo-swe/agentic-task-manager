//! A workspace's entry for a project is one only with a folder; it is read by what it is, refreshed when the project
//! is met again, and written back as the file had it, what it doesn't read kept.

use super::ProjectEntry;
use crate::{ConfigEntry, ConfigValues, Instant, ProjectId};

const AT: &str = "2026-12-09T10:00:00Z";
const LATER: &str = "2026-12-10T10:00:00Z";

/// The list entry of `value` and `keys`
fn listed(value: Option<&str>, keys: &[(&str, &str)]) -> ConfigEntry {
    ConfigEntry {
        value: value.map(String::from),
        keys: ConfigValues::of(keys).unwrap(),
    }
}

/// The project the entry of `value` and `keys` is, none when it is none.
fn entry(value: Option<&str>, keys: &[(&str, &str)]) -> Option<ProjectEntry> {
    ProjectEntry::from_config(&listed(value, keys))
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
    let none = entry(None, &[("path", "memory:")]).unwrap();
    assert!(none.address().is_err());
}

#[test]
fn an_entry_is_one_with_a_folder() {
    for no_entry in [
        entry(Some("a"), &[]),
        entry(Some("a"), &[("name", "A")]),
        entry(None, &[("path", "")]),
    ] {
        assert_eq!(no_entry, None);
    }
    let bare = entry(None, &[("path", "/work/a")]).expect("an entry");
    assert_eq!(
        (bare.id(), bare.name(), bare.path(), bare.seen_at()),
        (None, None, "/work/a", None)
    );
    assert_eq!(bare.folder(), std::path::PathBuf::from("/work/a"));
}

#[test]
fn a_new_entry_was_added_and_seen_when_it_was_listed() {
    let entry = ProjectEntry::new(&id("ab12cd34"), "Atlas", "/work/atlas", at(AT));
    assert_eq!(
        entry.to_config(),
        listed(
            Some("ab12cd34"),
            &[
                ("name", "Atlas"),
                ("path", "/work/atlas"),
                ("added_at", AT),
                ("seen_at", AT)
            ]
        )
    );
    assert_eq!(
        serde_json::to_string(&entry).unwrap(),
        r#"{"id":"ab12cd34","name":"Atlas","path":"/work/atlas","added_at":"2026-12-09T10:00:00Z","seen_at":"2026-12-09T10:00:00Z"}"#,
        "served with its known fields"
    );
}

#[test]
fn a_refresh_changes_how_it_is_known_and_when_it_was_seen_and_nothing_else() {
    let keys = [
        ("name", "Old"),
        ("path", "/work/a"),
        ("added_at", AT),
        ("seen_at", "soon"),
        ("pinned", "true"),
    ];
    let mut refreshed = entry(Some("not an id"), &keys).unwrap();
    refreshed.refresh(&id("new"), "New", at(LATER));
    assert_eq!(
        refreshed.to_config(),
        listed(
            Some("new"),
            &[
                ("name", "New"),
                ("path", "/work/a"),
                ("added_at", AT),
                ("seen_at", LATER),
                ("pinned", "true"),
            ]
        )
    );
}

#[test]
fn an_entry_is_written_back_as_the_file_had_it() {
    for (value, keys) in [
        (
            Some("p1"),
            vec![
                ("name", "App"),
                ("path", "/work/a"),
                ("added_at", AT),
                ("seen_at", LATER),
            ],
        ),
        (None, vec![("path", "/work/a")]),
        (Some("p1"), vec![("path", "C:/work/a"), ("custom", "x")]),
    ] {
        let given = listed(value, &keys);
        let read = ProjectEntry::from_config(&given).unwrap();
        assert_eq!(read.to_config(), given);
    }
}

/// A value that isn't what it should be (an ID that isn't one too) reads as absent, is written back as it was, and is
/// named as malformed; one this atm doesn't know isn't
#[test]
fn a_malformed_value_reads_as_absent_and_is_kept_and_named() {
    let keys = [
        ("path", "/work/a"),
        ("added_at", "soon"),
        ("seen_at", "1"),
        ("custom", "1"),
    ];
    let given = listed(Some("not an id"), &keys);
    let entry = ProjectEntry::from_config(&given).unwrap();
    assert_eq!(
        (entry.id(), entry.added_at(), entry.seen_at()),
        (None, None, None)
    );
    assert_eq!(entry.to_config(), given);
    assert_eq!(
        entry.malformed(),
        [
            ("id", "not an id".to_string()),
            ("added_at", "soon".to_string()),
            ("seen_at", "1".to_string())
        ]
    );
}

/// A workspace's file from before the state folder was config is read leniently, to be moved
#[test]
fn an_entry_of_a_json_file_is_read_to_be_moved() {
    let read: ProjectEntry =
        serde_json::from_str(r#"{"id":"p1","name":7,"path":"/work/a","seen_at":"soon"}"#).unwrap();
    assert_eq!(
        (read.id(), read.name(), read.path(), read.seen_at()),
        (Some(&id("p1")), None, "/work/a", None)
    );
    assert!(serde_json::from_str::<ProjectEntry>(r#"{"id":"p1"}"#).is_err());
}
