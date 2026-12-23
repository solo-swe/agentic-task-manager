//! The file backend's own cases, in a test's own state folder: where each file is, a damaged record moved aside, an
//! earlier atm's JSON files moved to config (the legacy `projects.json` too), what isn't a workspace's file,
//! `recent.conf`, and its lock. What every backend promises is `workspace_store::tests`.

use std::path::Path;

use atm_common::{Order, ProjectId, WorkspaceId, WorkspaceRecord};

use super::{
    FileWorkspaceStore, LEGACY_REGISTRY_FILE, ORDER_FILE, RECENT_FILE, REGISTRY_FILE,
    WORKSPACES_DIR, read_record, registry_file, workspace_file,
};
use crate::workspace_store::WorkspaceStore;
use atm_common::test_dir::TestDir;

fn w(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).unwrap()
}

fn put(file: &Path, text: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

fn text(file: &Path) -> String {
    std::fs::read_to_string(file).unwrap()
}

/// The names of the files in `folder`, sorted, a moved-aside file's time cut off.
fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .flatten()
        .map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.split_once(".damaged-")
                .map_or(name.clone(), |(file, _)| format!("{file}.damaged"))
        })
        .collect();
    names.sort();
    names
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
        home.join("workspaces/work.conf")
    );
    let store = FileWorkspaceStore::at(home, None);
    store.create(&w("work")).unwrap();
    assert_eq!(text(&home.join("workspaces/work.conf")), "");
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
    std::fs::create_dir_all(project.join(atm_common::TASK_DIR)).unwrap();
    let legacy = dir.path().join("legacy");
    let listing = format!(
        r#"{{"version": 1, "projects": [{{"id": "p", "path": {}}}]}}"#,
        serde_json::to_string(project.to_str().unwrap()).unwrap()
    );
    put(&legacy.join(LEGACY_REGISTRY_FILE), &listing);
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
fn only_a_workspaces_file_with_a_valid_id_is_one() {
    let dir = TestDir::new();
    let folder = dir.path().join(WORKSPACES_DIR);
    std::fs::create_dir_all(folder.join("folder.conf")).unwrap();
    for name in [
        "zeta.conf",
        "alpha.conf",
        "default.conf",
        ".hidden.conf",
        "notes.txt",
        "a b.conf",
        ORDER_FILE,
    ] {
        put(&folder.join(name), "");
    }
    put(&folder.join("beta.json"), r#"{"projects": []}"#);
    let listed = FileWorkspaceStore::at(dir.path(), None).workspaces(Order::Display);
    assert_eq!(
        listed,
        ["default", "alpha", "beta", "zeta"].map(w),
        "an earlier atm's file is one too"
    );
}

#[test]
fn a_missing_record_reads_as_empty_and_an_unreadable_one_is_moved_aside() {
    let dir = TestDir::new();
    let file = dir.path().join("default.conf");
    assert_eq!(
        read_record(&file).unwrap(),
        (WorkspaceRecord::empty(), None)
    );
    for text in ["not a key value line", "Bad Key = 1", "a = 1\na = 2"] {
        std::fs::write(&file, text).unwrap();
        let (record, damaged) = read_record(&file).unwrap();
        assert_eq!(record, WorkspaceRecord::empty(), "{text}");
        let damaged = damaged.expect("said where it went");
        assert!(
            damaged.to_string_lossy().contains("default.conf.damaged-"),
            "{}",
            damaged.display()
        );
        assert_eq!(std::fs::read_to_string(&damaged).unwrap(), text);
        assert!(!file.exists());
        std::fs::remove_file(&damaged).unwrap();
    }
    let kept = "later.key = 1\nworkspace.projects.0.path = /w/a\n";
    std::fs::write(&file, kept).unwrap();
    let (read, damaged) = read_record(&file).unwrap();
    assert_eq!(
        (read.to_config().to_text(), damaged),
        (kept.to_string(), None)
    );
}

#[test]
fn a_change_to_a_damaged_record_says_where_it_went_and_writes_an_empty_one() {
    let dir = TestDir::new();
    let store = FileWorkspaceStore::at(dir.path(), None);
    store.create(&w("work")).unwrap();
    let file = workspace_file(dir.path(), &w("work"));
    std::fs::write(&file, "not config").unwrap();
    // The cheap read shows nothing of it, and never moves it
    assert_eq!(store.projects(&w("work"), Order::Display), []);
    assert!(file.exists());
    let updated = store.update(&w("work"), &mut |_| Ok(false)).unwrap();
    let damaged = updated.damaged.expect("moved aside");
    assert_eq!(std::fs::read_to_string(damaged).unwrap(), "not config");
    assert_eq!(text(&file), "", "written though unchanged");
}

/// An earlier atm's JSON files are moved to config the first time they are met: written as config and removed, one
/// that can't be read moved aside; a config file there already is left alone
#[test]
fn an_earlier_atms_json_files_are_moved_to_config() {
    let dir = TestDir::new();
    let home = dir.path();
    let folder = home.join(WORKSPACES_DIR);
    put(
        &folder.join("work.json"),
        r#"{"version": 1, "name": "Work", "projects": [{"id": "a", "path": "/w/a"}, {"id": "b"}]}"#,
    );
    put(&folder.join("lab.json"), "{not json");
    put(
        &folder.join(".order.json"),
        r#"{"version": 1, "order": ["work", "default"]}"#,
    );
    put(
        &home.join("recent.json"),
        r#"{"accessed": {"workspaces": ["work"], "projects": {"work": ["a"]}}}"#,
    );
    let store = FileWorkspaceStore::at(home, None);
    assert_eq!(store.workspaces(Order::Display), ["work", "default"].map(w));
    assert_eq!(
        text(&folder.join("work.conf")),
        "workspace.name = Work\nworkspace.projects.0 = a\nworkspace.projects.0.path = /w/a\n"
    );
    assert_eq!(
        text(&folder.join(ORDER_FILE)),
        "order.0 = work\norder.1 = default\n"
    );
    assert_eq!(
        store.workspaces(Order::LastAccessed),
        ["work", "default"].map(w)
    );
    assert_eq!(
        text(&home.join(RECENT_FILE)),
        "recent.0 = work\nrecent.0.projects.0 = a\n"
    );
    assert!(!home.join("recent.json").exists());
    assert_eq!(
        names(&folder),
        [".order.conf", "lab.json.damaged", "work.conf"],
        "lab was moved aside, and has no file now"
    );
    assert!(!store.exists(&w("lab")));

    put(&folder.join("work.json"), r#"{"projects": []}"#);
    assert_eq!(
        store.projects(&w("work"), Order::Display).len(),
        1,
        "config wins"
    );
    assert!(
        folder.join("work.json").exists(),
        "and the JSON is left alone"
    );
}

#[test]
fn the_legacy_projects_json_is_moved_into_place_unless_the_registry_is_there() {
    let dir = TestDir::new();
    let home = dir.path();
    std::fs::write(
        home.join(LEGACY_REGISTRY_FILE),
        r#"{"projects": [{"id": "a", "path": "/w/a"}]}"#,
    )
    .unwrap();
    let file = registry_file(home);
    assert_eq!(file, home.join(REGISTRY_FILE));
    assert_eq!(
        text(&file),
        "workspace.projects.0 = a\nworkspace.projects.0.path = /w/a\n"
    );
    assert!(!home.join(LEGACY_REGISTRY_FILE).exists());
    std::fs::write(home.join(LEGACY_REGISTRY_FILE), r#"{"projects": []}"#).unwrap();
    let _ = registry_file(home);
    assert!(
        text(&file).contains("/w/a"),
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
        "workspace.icon = 💼\nworkspace.name = Work\nworkspace.projects.0 = a\nworkspace.projects.0.path = /w/a\nworkspace.projects.1 = b\n",
    );
    let ids: Vec<String> = store
        .projects(&w("work"), Order::Display)
        .iter()
        .map(|entry| format!("{:?} {}", entry.id().map(ProjectId::as_str), entry.path()))
        .collect();
    assert_eq!(ids, [r#"Some("a") /w/a"#]);
    let look = store.look(&w("work"));
    assert_eq!(
        (look.name.as_deref(), look.icon.as_deref()),
        (Some("Work"), None),
        "an emoji from before ATM-885 isn't given"
    );
}

#[test]
fn what_was_opened_is_kept_in_recent_conf_and_written_only_when_it_changes() {
    let dir = TestDir::new();
    let store = FileWorkspaceStore::at(dir.path(), None);
    store.create(&w("work")).unwrap();
    let file = dir.path().join(RECENT_FILE);
    put(&file, "recent.0 = work\nrecent.0.projects.0 = one\n");
    assert_eq!(
        store.workspaces(Order::LastAccessed),
        ["work", "default"].map(w)
    );
    store
        .accessed(&w("default"), Some(&ProjectId::parse("two").unwrap()))
        .unwrap();
    assert_eq!(
        text(&file),
        "recent.0 = default\nrecent.0.projects.0 = two\nrecent.1 = work\nrecent.1.projects.0 = one\n"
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
    for text in ["[1]", "not config"] {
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
