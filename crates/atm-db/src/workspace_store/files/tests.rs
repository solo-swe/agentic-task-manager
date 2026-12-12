//! The file backend's own cases, in a test's own state folder: where each file is, a damaged record moved aside, the
//! legacy `projects.json`, what isn't a workspace's file, `recent.json` as an older atm reads it, and its lock. What
//! every backend promises is `workspace_store::tests`.

use std::path::Path;

use atm_common::{Order, ProjectId, WorkspaceId, WorkspaceRecord};
use serde_json::{Value, json};

use super::{
    FileWorkspaceStore, LEGACY_REGISTRY_FILE, ORDER_FILE, RECENT_FILE, REGISTRY_FILE,
    WORKSPACES_DIR, read_record, registry_file, workspace_file,
};
use crate::jsongit::files::read_json;
use crate::workspace_store::WorkspaceStore;
use atm_common::test_dir::TestDir;

fn w(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).unwrap()
}

fn put(file: &Path, text: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

#[test]
fn each_workspace_is_a_file_named_by_its_id_and_default_is_the_registry() {
    let dir = TestDir::new();
    let home = dir.path();
    assert_eq!(
        workspace_file(home, &w("default")),
        home.join(REGISTRY_FILE)
    );
    assert_eq!(
        workspace_file(home, &w("work")),
        home.join("workspaces/work.json")
    );
    let store = FileWorkspaceStore::at(home, None);
    store.create(&w("work")).unwrap();
    assert_eq!(
        read_json(&home.join("workspaces/work.json")),
        Some(json!(WorkspaceRecord::empty()))
    );
    assert!(
        !home.join(REGISTRY_FILE).exists(),
        "default has no file until it is written"
    );
}

/// T-501: the store takes in the projects an older atm lists in the legacy folder it was given, into `default` only,
/// when that is read; given none, it reads nothing of the kind
#[test]
fn default_takes_in_the_projects_of_the_legacy_folder_it_was_given() {
    let dir = TestDir::new();
    let project = dir.path().join("p");
    put(
        &project
            .join(atm_common::TASK_DIR)
            .join(atm_common::TASKS_FILE),
        r#"{"tasks": []}"#,
    );
    let legacy = dir.path().join("legacy");
    let listing =
        json!({"version": 1, "projects": [{"id": "p", "path": project.to_str().unwrap()}]});
    put(&legacy.join(LEGACY_REGISTRY_FILE), &listing.to_string());
    let paths = |store: &FileWorkspaceStore, workspace: &str| -> Vec<String> {
        store
            .projects(&w(workspace), Order::Display)
            .iter()
            .map(|e| e.path().to_string())
            .collect()
    };
    let without = FileWorkspaceStore::at(&dir.path().join("none"), None);
    assert_eq!(paths(&without, "default"), Vec::<String>::new());
    let state = dir.path().join("state");
    let store = FileWorkspaceStore::at(&state, Some(legacy));
    store.create(&w("work")).unwrap();
    assert_eq!(paths(&store, "work"), Vec::<String>::new(), "default only");
    assert_eq!(paths(&store, "default").len(), 1);
}

#[test]
fn only_a_workspaces_json_file_with_a_valid_id_is_one() {
    let dir = TestDir::new();
    let folder = dir.path().join(WORKSPACES_DIR);
    std::fs::create_dir_all(folder.join("folder.json")).unwrap();
    for name in [
        "zeta.json",
        "alpha.json",
        "default.json",
        ".hidden.json",
        "notes.txt",
        "a b.json",
        ORDER_FILE,
    ] {
        put(&folder.join(name), "{}");
    }
    let listed = FileWorkspaceStore::at(dir.path(), None).workspaces(Order::Display);
    assert_eq!(listed, ["default", "alpha", "zeta"].map(w));
}

#[test]
fn a_missing_record_reads_as_empty_and_an_unreadable_one_is_moved_aside() {
    let dir = TestDir::new();
    let file = dir.path().join("default.json");
    assert_eq!(
        read_record(&file).unwrap(),
        (WorkspaceRecord::empty(), None)
    );
    for text in [
        "{not json",
        "[]",
        r#"{"projects": {}}"#,
        r#"{"projects": [{"id": "x"}]}"#,
        r#"{"projects": [{"path": 1}]}"#,
    ] {
        std::fs::write(&file, text).unwrap();
        let (record, damaged) = read_record(&file).unwrap();
        assert_eq!(record, WorkspaceRecord::empty(), "{text}");
        let damaged = damaged.expect("said where it went");
        assert!(
            damaged.to_string_lossy().contains("default.json.damaged-"),
            "{}",
            damaged.display()
        );
        assert_eq!(std::fs::read_to_string(&damaged).unwrap(), text);
        assert!(!file.exists());
        std::fs::remove_file(&damaged).unwrap();
    }
    std::fs::write(&file, r#"{"version": 1, "projects": [{"path": "/w/a"}]}"#).unwrap();
    let (read, damaged) = read_record(&file).unwrap();
    assert_eq!(
        (json!(read), damaged),
        (json!({"version": 1, "projects": [{"path": "/w/a"}]}), None)
    );
}

#[test]
fn a_change_to_a_damaged_record_says_where_it_went_and_writes_an_empty_one() {
    let dir = TestDir::new();
    let store = FileWorkspaceStore::at(dir.path(), None);
    store.create(&w("work")).unwrap();
    let file = workspace_file(dir.path(), &w("work"));
    std::fs::write(&file, "{not json").unwrap();
    // The cheap read shows nothing of it, and never moves it
    assert_eq!(store.projects(&w("work"), Order::Display), []);
    assert!(file.exists());
    let updated = store.update(&w("work"), &mut |_| Ok(false)).unwrap();
    let damaged = updated.damaged.expect("moved aside");
    assert_eq!(std::fs::read_to_string(damaged).unwrap(), "{not json");
    assert_eq!(
        read_json(&file),
        Some(json!(WorkspaceRecord::empty())),
        "written though unchanged"
    );
}

#[test]
fn the_legacy_projects_json_is_renamed_into_place_unless_the_registry_is_there() {
    let dir = TestDir::new();
    let home = dir.path();
    std::fs::write(home.join(LEGACY_REGISTRY_FILE), "legacy").unwrap();
    let file = registry_file(home);
    assert_eq!(file, home.join(REGISTRY_FILE));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "legacy");
    assert!(!home.join(LEGACY_REGISTRY_FILE).exists());
    std::fs::write(home.join(LEGACY_REGISTRY_FILE), "older").unwrap();
    let _ = registry_file(home);
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "legacy",
        "one found later is left alone"
    );
    assert!(home.join(LEGACY_REGISTRY_FILE).exists());
}

#[test]
fn the_cheap_read_lists_the_entries_with_a_folder_and_the_look_without_its_bad_icon() {
    let dir = TestDir::new();
    let store = FileWorkspaceStore::at(dir.path(), None);
    put(
        &workspace_file(dir.path(), &w("work")),
        r#"{"icon": "💼", "name": "Work", "projects": [{"id": "a", "path": "/w/a"}, {"id": "b"}, {"id": "c", "path": 3}]}"#,
    );
    let entries: Vec<Value> = store
        .projects(&w("work"), Order::Display)
        .iter()
        .map(|entry| json!(entry))
        .collect();
    assert_eq!(entries, [json!({"id": "a", "path": "/w/a"})]);
    assert_eq!(
        json!(store.look(&w("work"))),
        json!({"name": "Work"}),
        "an emoji from before ATM-885 isn't given"
    );
}

#[test]
fn what_was_opened_is_kept_in_recent_json_as_an_older_atm_reads_it_and_written_only_when_it_changes()
 {
    let dir = TestDir::new();
    let store = FileWorkspaceStore::at(dir.path(), None);
    store.create(&w("work")).unwrap();
    let file = dir.path().join(RECENT_FILE);
    // A file from before: its last workspace first
    put(
        &file,
        r#"{"workspace": "work", "projects": {"work": "one"}}"#,
    );
    assert_eq!(
        store.workspaces(Order::LastAccessed),
        ["work", "default"].map(w)
    );
    store
        .accessed(&w("default"), Some(&ProjectId::parse("two").unwrap()))
        .unwrap();
    let stored = read_json(&file).unwrap();
    assert_eq!(
        (&stored["workspace"], &stored["projects"]["default"]),
        (&json!("default"), &json!("two"))
    );
    let written = std::fs::metadata(&file).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    store
        .accessed(&w("default"), Some(&ProjectId::parse("two").unwrap()))
        .unwrap();
    assert_eq!(
        std::fs::metadata(&file).unwrap().modified().unwrap(),
        written,
        "unchanged: not written"
    );
    for text in ["[1]", "{not json"] {
        std::fs::write(&file, text).unwrap();
        assert_eq!(
            store.workspaces(Order::LastAccessed),
            ["default", "work"].map(w),
            "{text}"
        );
    }
}

#[test]
fn a_try_waits_for_no_other_change_and_a_change_waits_its_turn() {
    let dir = TestDir::new();
    let store = FileWorkspaceStore::at(dir.path(), None);
    let held = crate::jsongit::lock::lock(dir.path(), None).unwrap();
    let mut asked = false;
    let tried = store
        .try_update(&w("default"), &mut |_| {
            asked = true;
            Ok(true)
        })
        .unwrap();
    assert_eq!(tried, None, "busy: skipped");
    assert!(!asked);
    drop(held);
    assert!(
        store
            .try_update(&w("default"), &mut |_| Ok(true))
            .unwrap()
            .is_some()
    );
}
