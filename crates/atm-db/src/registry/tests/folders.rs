//! The registry through its files, in a test's own folders: the workspaces' files read, written, moved aside when
//! damaged, and their projects and workspaces added, removed, renamed and ordered.

use super::super::*;

/// A workspace's file holding `stored`, whatever it is (a file atm wouldn't write, too)
fn put(file: &Path, stored: &Value) {
    std::fs::create_dir_all(file.parent().expect("a folder")).unwrap();
    std::fs::write(file, to_json(stored) + "\n").unwrap();
}

/// What a registry's entries store
fn stored(entries: &[ProjectEntry]) -> Vec<Value> {
    entries.iter().map(ProjectEntry::to_value).collect()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("atm-db-registry-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn a_project(dir: &Path, id: &str) -> String {
    let folder = dir.join(id);
    std::fs::create_dir_all(folder.join(TASK_DIR)).unwrap();
    std::fs::write(
        folder.join(TASK_DIR).join(TASKS_FILE),
        to_json(&json!({"meta": {"id": id, "project": id}, "tasks": []})),
    )
    .unwrap();
    folder.shown()
}

fn listed_paths(home: &Path) -> Vec<String> {
    FileRegistry::at(home)
        .entries()
        .iter()
        .map(|e| e.path().to_string())
        .collect()
}

/// T-501: an older atm keeps listing projects in `~/.agentic-task-manager` after its content moved; they join
/// `default`, only added, only when that list changed, and a folder that's gone stays out
#[test]
fn projects_an_older_atm_listed_after_the_move_join_default() {
    let dir = scratch("legacy");
    let (legacy, home) = (dir.join("legacy"), dir.join("state"));
    std::fs::create_dir_all(&legacy).unwrap();
    let (kept, theirs, other) = (
        a_project(&dir, "kept"),
        a_project(&dir, "theirs"),
        a_project(&dir, "other"),
    );
    // The state folder already lists `kept`; the older atm lists `kept`, `theirs`, and a folder that's gone
    put(
        &registry_file(&home),
        &json!({"version": 1, "projects": [{"id": "kept", "name": "kept", "path": kept}]}),
    );
    let gone = dir.join("gone").shown();
    let older = |paths: &[&str]| {
        let projects: Vec<Value> = paths
            .iter()
            .map(|p| json!({"id": "x", "path": p}))
            .collect();
        std::fs::write(
            legacy.join(LEGACY_REGISTRY_FILE),
            to_json(&json!({"version": 1, "projects": projects})),
        )
        .unwrap();
    };
    older(&[&kept, &theirs, &gone]);
    assert_eq!(
        adopt_legacy_projects(&legacy, &home).unwrap(),
        vec![theirs.clone()]
    );
    assert_eq!(listed_paths(&home), vec![kept.clone(), theirs.clone()]);
    // Unchanged since: nothing is taken in again, so a project removed from `default` stays removed
    put(
        &registry_file(&home),
        &json!({"version": 1, "projects": [{"id": "kept", "name": "kept", "path": kept}]}),
    );
    assert_eq!(
        adopt_legacy_projects(&legacy, &home).unwrap(),
        Vec::<String>::new()
    );
    assert_eq!(listed_paths(&home), vec![kept.clone()]);
    // The older atm lists another project: that one joins (and `theirs`, which it still lists)
    older(&[&theirs, &other, "/a/folder/that/is/gone/too"]);
    assert_eq!(
        adopt_legacy_projects(&legacy, &home).unwrap(),
        vec![theirs.clone(), other.clone()]
    );
    // No legacy registry at all: nothing happens
    std::fs::remove_file(legacy.join(LEGACY_REGISTRY_FILE)).unwrap();
    assert_eq!(
        adopt_legacy_projects(&legacy, &home).unwrap(),
        Vec::<String>::new()
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_missing_registry_reads_as_empty_and_an_unreadable_one_is_moved_aside() {
    let dir = crate::test_dir::TestDir::new();
    let file = dir.path().join("default.json");
    assert_eq!(
        read_registry(&file).unwrap(),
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
        let (registry, damaged) = read_registry(&file).unwrap();
        assert_eq!(registry, WorkspaceRecord::empty(), "{text}");
        let damaged = damaged.expect("said where it went");
        assert!(damaged.contains("default.json.damaged-"), "{damaged}");
        assert_eq!(std::fs::read_to_string(&damaged).unwrap(), text);
        assert!(!file.exists());
        std::fs::remove_file(&damaged).unwrap();
    }
    std::fs::write(&file, r#"{"version": 1, "projects": [{"path": "/w/a"}]}"#).unwrap();
    let (read, damaged) = read_registry(&file).unwrap();
    assert_eq!(
        (read.to_value(), damaged),
        (json!({"version": 1, "projects": [{"path": "/w/a"}]}), None)
    );
}

#[test]
fn the_legacy_projects_json_is_renamed_into_place_unless_the_workspace_file_is_there() {
    let dir = crate::test_dir::TestDir::new();
    let home = dir.path();
    std::fs::write(home.join(LEGACY_REGISTRY_FILE), "legacy").unwrap();
    let file = registry_file(home);
    assert_eq!(file, home.join(REGISTRY_FILE));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "legacy");
    assert!(!home.join(LEGACY_REGISTRY_FILE).exists());
    // A legacy file found later, beside the workspace file, is left alone
    std::fs::write(home.join(LEGACY_REGISTRY_FILE), "older").unwrap();
    let _ = registry_file(home);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "legacy");
    assert!(home.join(LEGACY_REGISTRY_FILE).exists());
}

#[test]
fn a_workspaces_file_is_its_id_in_the_workspaces_folder_and_only_default_always_exists() {
    let dir = crate::test_dir::TestDir::new();
    let home = dir.path();
    assert_eq!(
        workspace_file(home, "default"),
        home.join("workspaces/default.json")
    );
    assert_eq!(
        workspace_file(home, "work"),
        home.join("workspaces/work.json")
    );
    assert!(FileRegistry::at(home).exists());
    let work = FileRegistry::workspace(home, "work");
    assert_eq!(work.id(), "work");
    assert!(!work.exists());
    work.create().unwrap();
    assert!(work.exists());
}

#[test]
fn entries_are_those_with_a_path_and_none_without_a_file() {
    let dir = crate::test_dir::TestDir::new();
    let registry = FileRegistry::workspace(dir.path(), "work");
    assert_eq!(registry.entries(), []);
    put(
        &registry.file(),
        &json!({"projects": [{"id": "a", "path": "/w/a"}, {"id": "b"}, {"id": "c", "path": 3}]}),
    );
    assert_eq!(
        stored(&registry.entries()),
        [json!({"id": "a", "path": "/w/a"})]
    );
}

#[test]
fn the_stamp_is_null_without_a_file_and_changes_with_the_list() {
    let dir = crate::test_dir::TestDir::new();
    let registry = FileRegistry::workspace(dir.path(), "work");
    assert_eq!(registry.stamp(), Value::Null);
    registry.create().unwrap();
    let before = registry.stamp();
    assert!(before.is_array());
    put(
        &registry.file(),
        &json!({"version": 1, "projects": [{"path": "/w/a"}]}),
    );
    assert_ne!(registry.stamp(), before);
}

#[test]
fn listing_marks_each_project_missing_or_not_and_replaces_a_damaged_file() {
    let dir = crate::test_dir::TestDir::new();
    let home = dir.path().join("state");
    let registry = FileRegistry::workspace(&home, "work");
    let here = a_project(dir.path(), "here");
    let gone = dir.path().join("gone").shown();
    put(
        &registry.file(),
        &json!({"projects": [{"id": "here", "path": here}, {"id": "gone", "path": gone}]}),
    );
    let listed = registry.list_projects().unwrap().to_value();
    assert_eq!(listed["damaged"], Value::Null);
    let missing: Vec<&Value> = listed["projects"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["missing"])
        .collect();
    assert_eq!(missing, [&json!(false), &json!(true)]);
    std::fs::write(registry.file(), "{not json").unwrap();
    let listed = registry.list_projects().unwrap().to_value();
    assert!(listed["damaged"].is_string());
    assert_eq!(listed["projects"], json!([]));
    assert_eq!(
        read_json(&registry.file()),
        Some(WorkspaceRecord::empty().to_value())
    );
}

#[test]
fn adding_a_project_lists_it_once_by_its_folder_relative_to_here() {
    let dir = crate::test_dir::TestDir::new();
    let registry = FileRegistry::workspace(&dir.path().join("state"), "work");
    let path = a_project(dir.path(), "one");
    let added = registry
        .add_project(Some("one"), dir.path())
        .unwrap()
        .to_value();
    assert_eq!(
        added.get("set_up"),
        None,
        "only an addition that could set it up says"
    );
    assert_eq!(added["result"], json!("added"));
    assert_eq!(added["project"]["id"], json!("one"));
    assert_eq!(added["project"]["path"], json!(path));
    assert_eq!(added["damaged"], Value::Null);
    // Again, from inside it with no target: the same entry
    let again = registry
        .add_project(None, &dir.path().join("one").join(TASK_DIR))
        .unwrap();
    assert_eq!(again.result, Registration::Unchanged);
    assert_eq!(registry.entries().len(), 1);
}

#[test]
fn adding_refuses_what_is_not_a_listed_project() {
    let dir = crate::test_dir::TestDir::new();
    let registry = FileRegistry::workspace(&dir.path().join("state"), "work");
    std::fs::create_dir_all(dir.path().join("empty")).unwrap();
    let out = dir.path().join("out");
    std::fs::create_dir_all(out.join(TASK_DIR)).unwrap();
    std::fs::write(
        out.join(TASK_DIR).join(TASKS_FILE),
        to_json(&json!({"meta": {"dashboard": {"listed": false}}, "tasks": []})),
    )
    .unwrap();
    // (the target, the start of the message, the exit code)
    for (target, message, code) in [
        ("nowhere", "nowhere: not a directory", 2),
        ("empty", "no tasks.json in ", 1),
        ("out", "", 1),
    ] {
        let error = registry.add_project(Some(target), dir.path()).unwrap_err();
        assert!(error.to_string().starts_with(message), "{target}: {error}");
        assert_eq!(error.code(), code, "{target}");
    }
    let error = registry.add_project(Some("out"), dir.path()).unwrap_err();
    assert!(
        error.to_string().contains("opts out of the dashboard"),
        "{error}"
    );
    assert!(!registry.file().exists(), "nothing was written");
}

#[test]
fn a_project_is_removed_by_its_id_or_its_path_and_an_unknown_one_is_an_error() {
    let dir = crate::test_dir::TestDir::new();
    let registry = FileRegistry::workspace(&dir.path().join("state"), "work");
    for name in ["one", "two"] {
        a_project(dir.path(), name);
        registry.add_project(Some(name), dir.path()).unwrap();
    }
    let removed = registry.remove_project("one", Path::new("/")).unwrap();
    assert_eq!(removed.removed.id(), Some("one"));
    let removed = registry.remove_project("two", dir.path()).unwrap();
    assert_eq!(removed.removed.id(), Some("two"));
    assert_eq!(registry.entries(), []);
    let error = registry.remove_project("one", dir.path()).unwrap_err();
    assert_eq!(
        error.to_string(),
        "no project one in the workspace work (see `atm workspace projects`)"
    );
    assert_eq!(
        registry.remove_project("", dir.path()).unwrap_err().code(),
        2
    );
}

#[test]
fn removing_by_path_finds_the_project_by_a_folder_inside_it() {
    let dir = crate::test_dir::TestDir::new();
    let registry = FileRegistry::workspace(&dir.path().join("state"), "work");
    let path = a_project(dir.path(), "one");
    // Listed under another ID, so only its path finds it
    put(
        &registry.file(),
        &json!({"projects": [{"id": "x", "path": path}]}),
    );
    let removed = registry
        .remove_project(TASK_DIR, &dir.path().join("one"))
        .unwrap();
    assert_eq!(removed.removed.id(), Some("x"));
}

#[test]
fn pruning_removes_the_projects_whose_task_file_is_gone_and_keeps_the_rest() {
    let dir = crate::test_dir::TestDir::new();
    let registry = FileRegistry::workspace(&dir.path().join("state"), "work");
    let here = a_project(dir.path(), "here");
    let gone = dir.path().join("gone").shown();
    let entry = |id: &str, path: &str| json!({"id": id, "path": path});
    put(
        &registry.file(),
        &json!({"projects": [entry("gone", &gone), entry("here", &here)]}),
    );
    let pruned = registry.prune().unwrap();
    assert_eq!(stored(&pruned.removed), [entry("gone", &gone)]);
    assert_eq!(stored(&registry.entries()), [entry("here", &here)]);
    // Nothing more to prune: nothing removed
    assert_eq!(registry.prune().unwrap().removed, []);
}

#[test]
fn a_workspace_is_made_once_and_only_with_a_valid_id() {
    let dir = crate::test_dir::TestDir::new();
    let work = FileRegistry::workspace(dir.path(), "work");
    assert!(work.create().unwrap());
    assert!(!work.create().unwrap(), "already there");
    assert_eq!(
        read_json(&work.file()),
        Some(WorkspaceRecord::empty().to_value())
    );
    for id in [".hidden", "a b", ""] {
        let error = FileRegistry::workspace(dir.path(), id)
            .create()
            .unwrap_err();
        assert!(matches!(error, Error::Invalid(_)), "{id:?}: {error:?}");
    }
}

#[test]
fn a_workspace_is_deleted_unless_it_is_default_or_unknown() {
    let dir = crate::test_dir::TestDir::new();
    let work = FileRegistry::workspace(dir.path(), "work");
    work.create().unwrap();
    work.delete().unwrap();
    assert!(!work.exists());
    assert!(matches!(work.delete(), Err(Error::NotFound(_))));
    assert!(matches!(
        FileRegistry::workspace(dir.path(), "../x").delete(),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        FileRegistry::at(dir.path()).delete(),
        Err(Error::Refused(_))
    ));
}

#[test]
fn a_workspace_is_renamed_to_a_free_valid_id_and_default_never_takes_part() {
    let dir = crate::test_dir::TestDir::new();
    let home = dir.path();
    let work = FileRegistry::workspace(home, "work");
    work.create().unwrap();
    FileRegistry::workspace(home, "taken").create().unwrap();
    assert!(matches!(work.rename("default"), Err(Error::Refused(_))));
    assert!(matches!(
        FileRegistry::at(home).rename("other"),
        Err(Error::Refused(_))
    ));
    assert!(matches!(work.rename(".x"), Err(Error::Invalid(_))));
    assert!(matches!(work.rename("taken"), Err(Error::Invalid(_))));
    assert!(matches!(
        FileRegistry::workspace(home, "unknown").rename("other"),
        Err(Error::NotFound(_))
    ));
    work.rename("other").unwrap();
    assert!(!work.exists());
    assert!(FileRegistry::workspace(home, "other").exists());
}

#[test]
fn the_workspace_ids_are_default_first_then_the_valid_ones_sorted() {
    let dir = crate::test_dir::TestDir::new();
    let home = dir.path();
    assert_eq!(workspace_ids(home), ["default"]);
    let folder = home.join(WORKSPACES_DIR);
    std::fs::create_dir_all(folder.join("folder.json")).unwrap();
    for name in [
        "zeta.json",
        "alpha.json",
        "default.json",
        ".hidden.json",
        "notes.txt",
        "a b.json",
    ] {
        std::fs::write(folder.join(name), "{}").unwrap();
    }
    assert_eq!(workspace_ids(home), ["default", "alpha", "zeta"]);
}

/// ATM-839: a workspace's name, icon and color are set, cleared and kept with its projects; each checked
#[test]
fn a_workspaces_look_is_set_cleared_and_checked() {
    let dir = crate::test_dir::TestDir::new();
    let home = dir.path();
    let work = FileRegistry::workspace(home, "work");
    work.create().unwrap();
    assert!(work.look().is_empty(), "none until set");
    let look = work
        .edit_look(Some("Work"), Some("briefcase"), Some("blue"))
        .unwrap();
    assert_eq!(
        Value::Object(look),
        json!({"name": "Work", "icon": "briefcase", "color": "blue"})
    );
    // One field changed, the others kept; its projects kept too
    let project = a_project(home, "atm");
    work.add_project(Some(&project), home).unwrap();
    work.edit_look(None, Some("flask-conical"), None).unwrap();
    assert_eq!(
        Value::Object(work.look()),
        json!({"name": "Work", "icon": "flask-conical", "color": "blue"})
    );
    assert_eq!(work.entries().len(), 1);
    // Empty clears
    work.edit_look(Some(""), None, Some("")).unwrap();
    assert_eq!(Value::Object(work.look()), json!({"icon": "flask-conical"}));
    work.edit_look(None, Some("heart"), None).unwrap();
    // Refused, nothing written (ATM-885): only the workspace icons, Lucide's names; an emoji is none
    for icon in [
        "W",
        "Heart",
        "alarm-clock-off",
        "💼",
        "heart x",
        " ",
        "\u{7}",
    ] {
        assert!(
            matches!(
                work.edit_look(None, Some(icon), None),
                Err(Error::Invalid(_))
            ),
            "{icon:?}"
        );
    }
    assert!(matches!(
        work.edit_look(None, None, Some("teal")),
        Err(Error::Invalid(_))
    ));
    for name in ["   ", "a\nb", &"x".repeat(65)] {
        assert!(
            matches!(
                work.edit_look(Some(name), None, None),
                Err(Error::Invalid(_))
            ),
            "{name:?}"
        );
    }
    assert_eq!(Value::Object(work.look()), json!({"icon": "heart"}));
    // An emoji kept from before ATM-885 isn't given: the workspace shows its initial
    let file = home.join(WORKSPACES_DIR).join("work.json");
    let mut kept: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    kept["icon"] = json!("💼");
    std::fs::write(&file, kept.to_string()).unwrap();
    assert_eq!(Value::Object(work.look()), json!({}));
    // Clearing it still clears it
    work.edit_look(None, Some(""), None).unwrap();
    let after: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert!(after.get("icon").is_none());
    // default's name is its own to change; an unknown workspace isn't there
    FileRegistry::at(home)
        .edit_look(Some("Everything"), None, None)
        .unwrap();
    assert_eq!(FileRegistry::at(home).look()["name"], json!("Everything"));
    assert!(matches!(
        FileRegistry::workspace(home, "unknown").edit_look(Some("x"), None, None),
        Err(Error::NotFound(_))
    ));
}

/// ATM-839: the workspaces' order, moved before another or to the end; a rename keeps the place, a delete drops it
#[test]
fn workspaces_are_moved_and_the_order_follows_renames_and_deletes() {
    let dir = crate::test_dir::TestDir::new();
    let home = dir.path();
    for id in ["work", "home", "lab"] {
        FileRegistry::workspace(home, id).create().unwrap();
    }
    // Until moved, default first and the rest sorted; the order's file is never a workspace
    assert_eq!(
        ordered_workspace_ids(home),
        ["default", "home", "lab", "work"]
    );
    assert_eq!(
        move_workspace(home, "work", Some("default")).unwrap(),
        ["work", "default", "home", "lab"]
    );
    assert_eq!(
        move_workspace(home, "default", None).unwrap(),
        ["work", "home", "lab", "default"]
    );
    assert!(home.join(WORKSPACES_DIR).join(ORDER_FILE).is_file());
    assert_eq!(workspace_ids(home), ["default", "home", "lab", "work"]);
    // Refused, the order unchanged
    assert!(matches!(
        move_workspace(home, "lab", Some("lab")),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        move_workspace(home, "nope", None),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        move_workspace(home, "lab", Some("nope")),
        Err(Error::NotFound(_))
    ));
    assert_eq!(
        ordered_workspace_ids(home),
        ["work", "home", "lab", "default"]
    );
    // A rename keeps its place; a delete drops it; a new one goes at the end
    FileRegistry::workspace(home, "home")
        .rename("house")
        .unwrap();
    assert_eq!(
        ordered_workspace_ids(home),
        ["work", "house", "lab", "default"]
    );
    FileRegistry::workspace(home, "lab").delete().unwrap();
    FileRegistry::workspace(home, "new").create().unwrap();
    assert_eq!(
        ordered_workspace_ids(home),
        ["work", "house", "default", "new"]
    );
}

#[test]
fn what_was_opened_last_is_written_and_read_back_and_is_empty_without_a_readable_file() {
    let dir = crate::test_dir::TestDir::new();
    let home = dir.path().join("state");
    assert_eq!(read_recent(&home), Map::new());
    let Value::Object(recent) = json!({"workspace": "work", "projects": {"work": "one"}}) else {
        unreachable!("an object")
    };
    write_recent(&home, &recent).unwrap();
    assert_eq!(read_recent(&home), recent);
    for text in ["[1]", "{not json"] {
        std::fs::write(home.join(RECENT_FILE), text).unwrap();
        assert_eq!(read_recent(&home), Map::new(), "{text}");
    }
}
