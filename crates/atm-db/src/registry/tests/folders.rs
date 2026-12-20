//! Project folders in a test's own folder, added to, listed in, removed from and pruned out of a workspace kept in
//! memory, and registered in `default`; the legacy registry an older atm writes, taken into a state folder's files.

use atm_common::json_text::to_json;
use serde_json::json;

use super::super::*;
use crate::MemoryWorkspaceStore;
use crate::folder::ProjectFolder;
use crate::test_support::outside_git;
use crate::workspace_store::files::FileWorkspaceStore;
use atm_common::test_dir::TestDir;

fn w(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).unwrap()
}

/// What a workspace's entries store
fn stored(entries: &[ProjectEntry]) -> Vec<Value> {
    entries.iter().map(|entry| json!(entry)).collect()
}

/// A project in `dir/<id>`, known by `id`: its folder
fn a_project(dir: &Path, id: &str) -> String {
    a_project_with(dir, id, &json!({"id": id, "project": id}))
}

fn a_project_with(dir: &Path, folder: &str, meta: &Value) -> String {
    let folder = dir.join(folder);
    std::fs::create_dir_all(folder.join(TASK_DIR)).unwrap();
    std::fs::write(
        folder.join(TASK_DIR).join(TASKS_FILE),
        to_json(&json!({"meta": meta, "tasks": []})),
    )
    .unwrap();
    folder.shown()
}

/// A store with `work` made, listing these entries
fn work_listing(entries: &[Value]) -> MemoryWorkspaceStore {
    let entries = entries
        .iter()
        .map(|e| serde_json::from_value::<ProjectEntry>(e.clone()).unwrap())
        .collect();
    MemoryWorkspaceStore::new().with_projects(&w("work"), entries)
}

fn listed(store: &dyn WorkspaceStore, workspace: &str) -> Vec<Value> {
    stored(&store.projects(&w(workspace), Order::Display))
}

#[test]
fn listing_marks_each_project_missing_or_not() {
    let dir = TestDir::new();
    let here = a_project(dir.path(), "here");
    let gone = dir.path().join("gone").shown();
    let store = work_listing(&[
        json!({"id": "here", "path": here}),
        json!({"id": "gone", "path": gone}),
        // Another scheme's project is its scheme's to open: the registry, judging folders, never calls it missing
        json!({"id": "elsewhere", "path": "memory:app"}),
        json!({"id": "nowhere", "path": ""}),
    ]);
    let list = json!(list_projects(&store, &w("work")).unwrap());
    assert_eq!(list["damaged"], Value::Null);
    let missing: Vec<&Value> = list["projects"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["missing"])
        .collect();
    assert_eq!(
        missing,
        [&json!(false), &json!(true), &json!(false), &json!(true)]
    );
    assert!(matches!(
        list_projects(&store, &w("nope")),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn adding_a_project_lists_it_once_by_its_folder_relative_to_here() {
    let dir = TestDir::new();
    let store = work_listing(&[]);
    let path = a_project(dir.path(), "one");
    let added = json!(
        add_project(
            &store,
            &w("work"),
            Some("one"),
            dir.path(),
            &outside_git(),
            None
        )
        .unwrap()
    );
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
    let again = add_project(
        &store,
        &w("work"),
        None,
        &dir.path().join("one").join(TASK_DIR),
        &outside_git(),
        None,
    )
    .unwrap();
    assert_eq!(again.result, Registration::Unchanged);
    assert_eq!(listed(&store, "work").len(), 1);
}

#[test]
fn adding_refuses_what_is_not_a_listed_project_and_writes_nothing() {
    let dir = TestDir::new();
    let store = work_listing(&[]);
    std::fs::create_dir_all(dir.path().join("empty")).unwrap();
    a_project_with(dir.path(), "out", &json!({"dashboard": {"listed": false}}));
    a_project(dir.path(), "fine");
    // (the target, the start of the message, the exit code)
    for (target, message, code) in [
        ("nowhere", "nowhere: not a directory", 2),
        ("empty", "no tasks.json in ", 1),
        ("out", "", 1),
    ] {
        let error = add_project(
            &store,
            &w("work"),
            Some(target),
            dir.path(),
            &outside_git(),
            None,
        )
        .unwrap_err();
        assert!(error.to_string().starts_with(message), "{target}: {error}");
        assert_eq!(error.code(), code, "{target}");
    }
    let error = add_project(
        &store,
        &w("work"),
        Some("out"),
        dir.path(),
        &outside_git(),
        None,
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("opts out of the dashboard"),
        "{error}"
    );
    assert_eq!(
        listed(&store, "work"),
        Vec::<Value>::new(),
        "nothing was written"
    );
    assert!(matches!(
        add_project(
            &store,
            &w("nope"),
            Some("fine"),
            dir.path(),
            &outside_git(),
            None
        ),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn a_project_is_removed_by_its_id_or_its_path_and_an_unknown_one_is_an_error() {
    let dir = TestDir::new();
    let store = work_listing(&[]);
    // `~` the home folder it is given
    let home = Some(dir.path());
    for name in ["one", "two"] {
        a_project(dir.path(), name);
        let target = format!("~/{name}");
        add_project(
            &store,
            &w("work"),
            Some(&target),
            &atm_common::test_path::absolute(""),
            &outside_git(),
            home,
        )
        .unwrap();
    }
    assert_eq!(
        remove_project(
            &store,
            &w("work"),
            "one",
            &atm_common::test_path::absolute(""),
            &outside_git(),
            None
        )
        .unwrap()
        .removed
        .id()
        .map(ProjectId::as_str),
        Some("one")
    );
    assert_eq!(
        remove_project(
            &store,
            &w("work"),
            "~/two",
            &atm_common::test_path::absolute(""),
            &outside_git(),
            home
        )
        .unwrap()
        .removed
        .id()
        .map(ProjectId::as_str),
        Some("two")
    );
    assert_eq!(listed(&store, "work"), Vec::<Value>::new());
    let error =
        remove_project(&store, &w("work"), "one", dir.path(), &outside_git(), None).unwrap_err();
    assert_eq!(
        error.to_string(),
        "no project one in the workspace work (see `atm workspace projects`)"
    );
    assert_eq!(
        remove_project(&store, &w("work"), "", dir.path(), &outside_git(), None)
            .unwrap_err()
            .code(),
        2
    );
}

#[test]
fn removing_by_path_finds_the_project_by_a_folder_inside_it() {
    let dir = TestDir::new();
    let path = a_project(dir.path(), "one");
    // Listed under another ID, so only its path finds it
    let store = work_listing(&[json!({"id": "x", "path": path})]);
    let removed = remove_project(
        &store,
        &w("work"),
        TASK_DIR,
        &dir.path().join("one"),
        &outside_git(),
        None,
    )
    .unwrap();
    assert_eq!(removed.removed.id().map(ProjectId::as_str), Some("x"));
}

#[test]
fn pruning_removes_the_projects_whose_task_file_is_gone_and_keeps_the_rest() {
    let dir = TestDir::new();
    let here = a_project(dir.path(), "here");
    let gone = dir.path().join("gone").shown();
    let entry = |id: &str, path: &str| json!({"id": id, "path": path});
    let store = work_listing(&[entry("gone", &gone), entry("here", &here)]);
    let pruned = prune(&store, &w("work")).unwrap();
    assert_eq!(stored(&pruned.removed), [entry("gone", &gone)]);
    assert_eq!(listed(&store, "work"), [entry("here", &here)]);
    assert_eq!(
        prune(&store, &w("work")).unwrap().removed,
        [],
        "nothing more to prune"
    );
}

#[test]
fn a_project_atm_meets_is_registered_in_default_once_and_its_id_read_back() {
    let dir = TestDir::new();
    let store = MemoryWorkspaceStore::new();
    let folder = a_project(dir.path(), "web");
    let paths = ProjectFolder::find(Path::new(&folder), &outside_git()).unwrap();
    assert_eq!(
        registered_id(&store, &paths),
        ("web".to_string(), true),
        "before: its own ID"
    );
    assert_eq!(register(&store, &paths, true).unwrap(), Some("added"));
    assert_eq!(register(&store, &paths, false).unwrap(), Some("unchanged"));
    assert_eq!(
        register_if_needed(&store, &paths).unwrap(),
        Some("unchanged")
    );
    assert_eq!(listed(&store, "default").len(), 1);
    // Its ID taken by another project in default: it is given another, and read back as that
    let other = a_project_with(dir.path(), "copy", &json!({"id": "web", "project": "copy"}));
    let theirs = ProjectFolder::find(Path::new(&other), &outside_git()).unwrap();
    assert_eq!(register(&store, &theirs, true).unwrap(), Some("added"));
    let (given, listed_on_dashboard) = registered_id(&store, &theirs);
    assert!(given.starts_with("web-") && listed_on_dashboard, "{given}");
}

#[test]
fn a_folder_without_a_project_isnt_registered_and_one_that_opted_out_leaves_default() {
    let dir = TestDir::new();
    let store = MemoryWorkspaceStore::new();
    std::fs::create_dir_all(dir.path().join("plain").join(TASK_DIR)).unwrap();
    let plain = ProjectFolder::find(&dir.path().join("plain"), &outside_git()).unwrap();
    assert_eq!(register(&store, &plain, true).unwrap(), None);
    let folder = a_project(dir.path(), "web");
    let paths = ProjectFolder::find(Path::new(&folder), &outside_git()).unwrap();
    register(&store, &paths, true).unwrap();
    a_project_with(
        dir.path(),
        "web",
        &json!({"id": "web", "dashboard": {"listed": false}}),
    );
    assert_eq!(register(&store, &paths, true).unwrap(), Some("removed"));
    assert_eq!(listed(&store, "default"), Vec::<Value>::new());
    assert!(!registered_id(&store, &paths).1, "no longer listed");
}

#[test]
fn registering_without_waiting_skips_while_another_change_is_under_way() {
    let dir = TestDir::new();
    let home = dir.path().join("state");
    let store = FileWorkspaceStore::at(&home, None);
    let folder = a_project(dir.path(), "web");
    let paths = ProjectFolder::find(Path::new(&folder), &outside_git()).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    let held = lock(&home, None).unwrap();
    assert_eq!(register(&store, &paths, false).unwrap(), Some("busy"));
    assert_eq!(register_if_needed(&store, &paths).unwrap(), Some("busy"));
    drop(held);
    assert_eq!(register_if_needed(&store, &paths).unwrap(), Some("added"));
}

/// T-501: an older atm keeps listing projects in `~/.agentic-task-manager` after its content moved; they join
/// `default`, only added, only when that list changed, and a folder that's gone stays out
#[test]
fn projects_an_older_atm_listed_after_the_move_join_default() {
    let dir = TestDir::new();
    let (legacy, home) = (dir.path().join("legacy"), dir.path().join("state"));
    std::fs::create_dir_all(&legacy).unwrap();
    let (kept, theirs, other) = (
        a_project(dir.path(), "kept"),
        a_project(dir.path(), "theirs"),
        a_project(dir.path(), "other"),
    );
    let only_kept: WorkspaceRecord = serde_json::from_value(
        json!({"version": 1, "projects": [{"id": "kept", "name": "kept", "path": kept}]}),
    )
    .unwrap();
    write_record(&registry_file(&home), &only_kept).unwrap();
    let gone = dir.path().join("gone").shown();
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
    let listed_paths = || -> Vec<String> {
        let stored = read_json(&registry_file(&home)).unwrap_or(Value::Null);
        serde_json::from_value::<WorkspaceListing>(stored)
            .unwrap_or_default()
            .projects()
            .iter()
            .map(|e| e.path().to_string())
            .collect()
    };
    // A folder whose tasks.json holds no list of tasks isn't a project to add
    let not_tasks = dir.path().join("not-tasks");
    std::fs::create_dir_all(not_tasks.join(TASK_DIR)).unwrap();
    std::fs::write(
        not_tasks.join(TASK_DIR).join(TASKS_FILE),
        r#"{"tasks": {}}"#,
    )
    .unwrap();
    let not_tasks = not_tasks.shown();
    older(&[&kept, &theirs, &gone, &not_tasks]);
    // While another change to the list is under way: left for the next read
    std::fs::create_dir_all(&home).unwrap();
    let held = lock(&home, None).unwrap();
    assert_eq!(
        adopt_legacy_projects(&legacy, &home).unwrap(),
        Vec::<String>::new()
    );
    drop(held);
    assert_eq!(
        adopt_legacy_projects(&legacy, &home).unwrap(),
        vec![theirs.clone()]
    );
    assert_eq!(listed_paths(), vec![kept.clone(), theirs.clone()]);
    // Unchanged since: nothing is taken in again, so a project removed from `default` stays removed
    write_record(&registry_file(&home), &only_kept).unwrap();
    assert_eq!(
        adopt_legacy_projects(&legacy, &home).unwrap(),
        Vec::<String>::new()
    );
    assert_eq!(listed_paths(), vec![kept.clone()]);
    // The older atm lists another project: that one joins (and `theirs`, which it still lists)
    older(&[&theirs, &other, "/a/folder/that/is/gone/too"]);
    assert_eq!(
        adopt_legacy_projects(&legacy, &home).unwrap(),
        vec![theirs.clone(), other.clone()]
    );
    // Changed, but listing only projects listed already: nothing added, nothing written
    older(&[&theirs]);
    assert_eq!(
        adopt_legacy_projects(&legacy, &home).unwrap(),
        Vec::<String>::new()
    );
    // What is said: nothing without a legacy folder or when it works; why, when it fails (where it was seen can't
    // be written)
    assert_eq!(adopted_from(None, &home), None);
    older(&[&kept]);
    assert_eq!(adopted_from(Some(legacy.clone()), &home), None);
    older(&[&other]);
    std::fs::remove_file(home.join(LEGACY_ADOPTED_FILE)).unwrap();
    std::fs::create_dir(home.join(LEGACY_ADOPTED_FILE)).unwrap();
    let said = adopted_from(Some(legacy.clone()), &home).unwrap();
    assert!(
        said.starts_with("atm: couldn't add the projects an older atm listed in "),
        "{said}"
    );
    std::fs::remove_dir(home.join(LEGACY_ADOPTED_FILE)).unwrap();
    // No legacy registry at all: nothing happens
    std::fs::remove_file(legacy.join(LEGACY_REGISTRY_FILE)).unwrap();
    assert_eq!(
        adopt_legacy_projects(&legacy, &home).unwrap(),
        Vec::<String>::new()
    );
}

/// `~` and `~/…` are in the home folder; another path, or one without a home folder, as it is
#[test]
fn a_tilde_is_the_home_folder() {
    let home = || Some(Path::new("/home/ana"));
    assert_eq!(expand_home_in("~", home()), Path::new("/home/ana"));
    assert_eq!(expand_home_in("~/p", home()), Path::new("/home/ana/p"));
    assert_eq!(expand_home_in("~ana/p", home()), Path::new("~ana/p"));
    assert_eq!(expand_home_in("~/p", None), Path::new("~/p"));
    assert_eq!(expand_home_in("/abs", home()), Path::new("/abs"));
}
