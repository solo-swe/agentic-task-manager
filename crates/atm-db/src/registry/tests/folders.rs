//! Projects, each given as the folder it is listed by and its record, added to, listed in, removed from and pruned out
//! of a workspace kept in memory, and registered in `default`; the legacy registry an older atm writes, taken into a
//! state folder's files.

use atm_common::json_text::to_json;
use serde_json::{Value, json};

use super::super::*;
use super::project;
use crate::MemoryWorkspaceStore;
use crate::workspace_store::files::FileWorkspaceStore;
use atm_common::test_dir::TestDir;

fn w(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).unwrap()
}

/// What a workspace's entries store
fn stored(entries: &[ProjectEntry]) -> Vec<Value> {
    entries.iter().map(|entry| json!(entry)).collect()
}

/// A made-up folder a project is listed by, absolute on every platform and never on the disk (ATM-994)
fn folder(name: &str) -> PathBuf {
    atm_common::test_path::absolute(&format!("w/{name}"))
}

/// The record of a project known by `id`
fn known(id: &str) -> ProjectRecord {
    project(json!({"id": id, "project": id}))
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

/// Each entry is marked missing as the judge given says (atm-lib's, opening its project)
#[test]
fn listing_marks_each_project_missing_as_judged() {
    let store = work_listing(&[
        json!({"id": "here", "path": folder("here").shown()}),
        json!({"id": "gone", "path": folder("gone").shown()}),
    ]);
    let gone = |entry: &ProjectEntry| entry.id().is_some_and(|id| id.as_str() == "gone");
    let list = json!(list_projects(&store, &w("work"), &gone).unwrap());
    assert_eq!(list["damaged"], Value::Null);
    let missing: Vec<&Value> = list["projects"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["missing"])
        .collect();
    assert_eq!(missing, [&json!(false), &json!(true)]);
    assert!(matches!(
        list_projects(&store, &w("nope"), &gone),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn adding_a_project_lists_it_once_by_its_folder() {
    let store = work_listing(&[]);
    let path = folder("one");
    let added = json!(add_project(&store, &w("work"), &path, &known("one")).unwrap());
    assert_eq!(
        added.get("set_up"),
        None,
        "only an addition that could set it up says"
    );
    assert_eq!(added["result"], json!("added"));
    assert_eq!(added["project"]["id"], json!("one"));
    assert_eq!(added["project"]["path"], json!(path.shown()));
    assert_eq!(added["damaged"], Value::Null);
    let again = add_project(&store, &w("work"), &path, &known("one")).unwrap();
    assert_eq!(again.result, Registration::Unchanged);
    assert_eq!(listed(&store, "work").len(), 1);
}

#[test]
fn adding_refuses_a_project_that_opted_out_and_writes_nothing() {
    let store = work_listing(&[]);
    let out = project(json!({"dashboard": {"listed": false}}));
    let error = add_project(&store, &w("work"), &folder("out"), &out).unwrap_err();
    assert!(
        error.to_string().contains("opts out of the dashboard"),
        "{error}"
    );
    assert_eq!(error.code(), 1);
    assert_eq!(
        listed(&store, "work"),
        Vec::<Value>::new(),
        "nothing was written"
    );
    assert!(matches!(
        add_project(&store, &w("nope"), &folder("fine"), &known("fine")),
        Err(Error::NotFound(_))
    ));
}

/// A project is removed by its ID, or by any of the readings of the target it is given (as a path, the folder its
/// project is listed by); an unknown one is an error, and no target refused
#[test]
fn a_project_is_removed_by_its_id_or_a_reading_of_the_target_and_an_unknown_one_is_an_error() {
    let store = work_listing(&[]);
    for name in ["one", "two"] {
        add_project(&store, &w("work"), &folder(name), &known(name)).unwrap();
    }
    assert_eq!(
        remove_project(&store, &w("work"), "one", &[])
            .unwrap()
            .removed
            .id()
            .map(ProjectId::as_str),
        Some("one")
    );
    let two = [folder("elsewhere").shown(), folder("two").shown()];
    assert_eq!(
        remove_project(&store, &w("work"), "~/two", &two)
            .unwrap()
            .removed
            .id()
            .map(ProjectId::as_str),
        Some("two")
    );
    assert_eq!(listed(&store, "work"), Vec::<Value>::new());
    let error = remove_project(&store, &w("work"), "one", &[]).unwrap_err();
    assert_eq!(
        error.to_string(),
        "no project one in the workspace work (see `atm workspace projects`)"
    );
    assert_eq!(
        remove_project(&store, &w("work"), "", &[folder("one").shown()])
            .unwrap_err()
            .code(),
        2
    );
}

#[test]
fn pruning_removes_the_projects_judged_missing_and_keeps_the_rest() {
    let (here, gone) = (folder("here").shown(), folder("gone").shown());
    let entry = |id: &str, path: &str| json!({"id": id, "path": path});
    let store = work_listing(&[entry("gone", &gone), entry("here", &here)]);
    let missing = |e: &ProjectEntry| e.path() == gone;
    let pruned = prune(&store, &w("work"), &missing).unwrap();
    assert_eq!(stored(&pruned.removed), [entry("gone", &gone)]);
    assert_eq!(listed(&store, "work"), [entry("here", &here)]);
    assert_eq!(
        prune(&store, &w("work"), &missing).unwrap().removed,
        [],
        "nothing more to prune"
    );
}

#[test]
fn a_project_atm_meets_is_registered_in_default_once_and_its_id_read_back() {
    let store = MemoryWorkspaceStore::new();
    let (path, web) = (folder("web"), known("web"));
    assert_eq!(
        registered_id(&store, &path, &web),
        ("web".to_string(), true),
        "before: its own ID"
    );
    assert!(!seen_lately(&store, &path));
    assert_eq!(register(&store, &path, &web, true).unwrap(), "added");
    assert_eq!(register(&store, &path, &web, false).unwrap(), "unchanged");
    assert!(seen_lately(&store, &path));
    assert_eq!(listed(&store, "default").len(), 1);
    // Its ID taken by another project in default: it is given another, and read back as that
    let (other, copy) = (
        folder("copy"),
        project(json!({"id": "web", "project": "copy"})),
    );
    assert_eq!(register(&store, &other, &copy, true).unwrap(), "added");
    let (given, listed_on_dashboard) = registered_id(&store, &other, &copy);
    assert!(given.starts_with("web-") && listed_on_dashboard, "{given}");
}

#[test]
fn a_project_that_opted_out_leaves_default() {
    let store = MemoryWorkspaceStore::new();
    let path = folder("web");
    register(&store, &path, &known("web"), true).unwrap();
    let out = project(json!({"id": "web", "dashboard": {"listed": false}}));
    assert_eq!(register(&store, &path, &out, true).unwrap(), "removed");
    assert_eq!(listed(&store, "default"), Vec::<Value>::new());
    assert!(!registered_id(&store, &path, &out).1, "no longer listed");
    assert_eq!(register(&store, &path, &out, true).unwrap(), "unlisted");
}

#[test]
fn registering_without_waiting_skips_while_another_change_is_under_way() {
    let dir = TestDir::new();
    let home = dir.path().join("state");
    let store = FileWorkspaceStore::at(&home, None);
    let (path, web) = (folder("web"), known("web"));
    std::fs::create_dir_all(&home).unwrap();
    let held = lock(&home, None).unwrap();
    assert_eq!(register(&store, &path, &web, false).unwrap(), "busy");
    drop(held);
    assert_eq!(register(&store, &path, &web, false).unwrap(), "added");
}

/// A project in `dir/<name>`: a task folder there, whatever store keeps its tasks
fn a_project_folder(dir: &Path, name: &str) -> String {
    let folder = dir.join(name);
    std::fs::create_dir_all(folder.join(TASK_DIR)).unwrap();
    folder.shown()
}

/// T-501: an older atm keeps listing projects in `~/.agentic-task-manager` after its content moved; they join
/// `default` by the ID and name it gave them, only added, only when that list changed, and a folder that's gone (or
/// holds no task folder) stays out
#[test]
fn projects_an_older_atm_listed_after_the_move_join_default() {
    let dir = TestDir::new();
    let (legacy, home) = (dir.path().join("legacy"), dir.path().join("state"));
    std::fs::create_dir_all(&legacy).unwrap();
    let (kept, theirs, other) = (
        a_project_folder(dir.path(), "kept"),
        a_project_folder(dir.path(), "theirs"),
        a_project_folder(dir.path(), "other"),
    );
    let only_kept: WorkspaceRecord = serde_json::from_value(
        json!({"version": 1, "projects": [{"id": "kept", "name": "kept", "path": kept}]}),
    )
    .unwrap();
    write_record(&registry_file(&home), &only_kept).unwrap();
    let gone = dir.path().join("gone").shown();
    let plain = dir.path().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let plain = plain.shown();
    let older = |paths: &[&str]| {
        let projects: Vec<Value> = paths
            .iter()
            .map(|p| json!({"id": "theirs", "name": "Theirs", "path": p}))
            .collect();
        std::fs::write(
            legacy.join(LEGACY_REGISTRY_FILE),
            to_json(&json!({"version": 1, "projects": projects})),
        )
        .unwrap();
    };
    let listing = || -> Vec<ProjectEntry> {
        std::fs::read_to_string(registry_file(&home))
            .ok()
            .and_then(|text| serde_json::from_str::<WorkspaceListing>(&text).ok())
            .unwrap_or_default()
            .projects()
            .to_vec()
    };
    let listed_paths =
        || -> Vec<String> { listing().iter().map(|e| e.path().to_string()).collect() };
    older(&[&kept, &theirs, &gone, &plain]);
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
    let adopted = &listing()[1];
    assert_eq!(
        (adopted.id().map(ProjectId::as_str), adopted.name()),
        (Some("theirs"), Some("Theirs")),
        "by the ID and name the older atm gave it"
    );
    // Unchanged since: nothing is taken in again, so a project removed from `default` stays removed
    write_record(&registry_file(&home), &only_kept).unwrap();
    assert_eq!(
        adopt_legacy_projects(&legacy, &home).unwrap(),
        Vec::<String>::new()
    );
    assert_eq!(listed_paths(), vec![kept.clone()]);
    // The older atm lists another project: that one joins (and `theirs`, which it still lists), each with an ID of its
    // own
    older(&[&theirs, &other, "/a/folder/that/is/gone/too"]);
    assert_eq!(
        adopt_legacy_projects(&legacy, &home).unwrap(),
        vec![theirs.clone(), other.clone()]
    );
    let ids: Vec<String> = listing()
        .iter()
        .filter_map(|e| e.id().map(|id| id.as_str().to_string()))
        .collect();
    assert!(ids[2].starts_with("theirs-"), "{ids:?}");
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
