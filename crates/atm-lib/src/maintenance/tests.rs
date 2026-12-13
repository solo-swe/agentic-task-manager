//! The JSON-in-git store's own operations, in a test's own project folder (outside git): where its files are, its
//! setup, bringing an old task folder up to date, the task-keys migration, the lock hook, and the merge driver routing
//! each file git merges to its merge.

use atm_common::TASK_DIR;
use atm_common::pathtext::PathText;
use serde_json::{Value, json};
use std::cell::Cell;
use std::fs;
use std::path::Path;

use super::{RenumberedTask, StoreMaintenance, StoreSetup, merge_versions_on};
use crate::runtime::MemoryRuntime;
use atm_common::test_dir::TestDir;

/// The store's operations on the project in `dir`, in a runtime of memory parts (its git answering nothing: outside
/// git), at the test's time
fn project(dir: &TestDir) -> StoreMaintenance {
    let runtime = MemoryRuntime::default().at_iso("2026-12-09T10:00:00Z");
    StoreMaintenance::of(dir.path(), &runtime.runtime())
}

fn write_json(path: &Path, value: &Value) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, value.to_string()).unwrap();
}

fn tasks_file(dir: &TestDir) -> std::path::PathBuf {
    dir.path().join(TASK_DIR).join("tasks.json")
}

#[test]
fn the_task_paths_say_where_the_files_are_and_a_legacy_file_left_behind() {
    let dir = TestDir::new();
    fs::create_dir_all(dir.path().join(TASK_DIR)).unwrap();
    let store = project(&dir);
    assert!(format!("{store:?}").starts_with("StoreMaintenance { root:"));
    let paths = store.task_paths().unwrap();
    assert!(!paths.tasks_exists);
    assert_eq!(paths.legacy, None);
    assert!(paths.dashboard.ends_with("tasks-dashboard.html"));
    assert!(paths.tasks.ends_with("tasks.json") && paths.tasks.starts_with(&paths.dir));
    // Served in this order
    let keys: Vec<String> = json!(paths).as_object().unwrap().keys().cloned().collect();
    assert_eq!(
        keys,
        [
            "root",
            "dir",
            "tasks",
            "tasks_exists",
            "dashboard",
            "legacy"
        ]
    );
    assert_eq!(paths.lines().len(), 4);
    assert!(paths.lines()[0].starts_with("root: "));
    // A task file where an older atm kept it, its dashboard beside it
    write_json(&dir.path().join("docs/tasks.json"), &json!({"tasks": []}));
    fs::write(dir.path().join("docs/tasks-dashboard.html"), "").unwrap();
    let paths = store.task_paths().unwrap();
    let legacy = paths.legacy.clone().expect("the legacy task file");
    assert!(legacy.tasks.ends_with("docs/tasks.json"));
    assert!(
        legacy
            .dashboard
            .is_some_and(|d| d.ends_with("docs/tasks-dashboard.html"))
    );
    // Said last
    assert_eq!(
        paths.lines().last(),
        Some(&format!("legacy: {}", legacy.tasks))
    );
}

#[test]
fn outside_git_the_setup_adds_no_merge_driver_and_plans_none() {
    let dir = TestDir::new();
    let none = StoreSetup {
        git: false,
        driver_registered: false,
        gitattributes_added: false,
        readme: None,
    };
    assert_eq!(project(&dir).set_up_plan().unwrap(), none);
    assert_eq!(project(&dir).set_up().unwrap(), none);
}

#[test]
fn a_migration_moves_a_legacy_task_file_into_the_task_folder() {
    let dir = TestDir::new();
    let store = project(&dir);
    // Nothing to bring up to date
    let nothing = store.migrate(None).unwrap();
    assert!(!nothing.tasks_exists);
    // A task file an older atm left in docs/
    write_json(
        &dir.path().join("docs/tasks.json"),
        &json!({"meta": {}, "tasks": []}),
    );
    let moved = store.migrate(None).unwrap();
    assert!(moved.tasks_exists);
    assert!(tasks_file(&dir).is_file() && !dir.path().join("docs/tasks.json").exists());
    assert_ne!(moved.lines, Vec::<String>::new(), "it says what it did");
}

/// Given the workspaces, a project with a task file joins the default one; one without stays out of it
#[test]
fn a_migration_given_the_workspaces_joins_the_default_one() {
    use atm_db::WorkspaceStore;
    let dir = TestDir::new();
    let workspaces = atm_db::MemoryWorkspaceStore::new();
    let store = project(&dir);
    store.migrate(Some(&workspaces)).unwrap();
    let listed = || {
        workspaces
            .projects(
                &atm_common::WorkspaceId::default_workspace(),
                atm_common::Order::Display,
            )
            .len()
    };
    assert_eq!(listed(), 0, "no task file: nothing to list");
    write_json(
        &tasks_file(&dir),
        &json!({"meta": {"id": "p1"}, "tasks": []}),
    );
    store.migrate(Some(&workspaces)).unwrap();
    assert_eq!(listed(), 1);
}

#[test]
fn the_keys_migration_numbers_a_projects_ids_once() {
    let dir = TestDir::new();
    write_json(
        &tasks_file(&dir),
        &json!({"meta": {"id": "p1", "project": "My App"}, "tasks": [
            {"id": "T-001", "name": "One", "status": "todo"},
            {"id": "T-002", "name": "Two", "status": "todo", "dependencies": ["T-001"]},
        ]}),
    );
    let store = project(&dir);
    let report = store.migrate_to_keys().unwrap().expect("a project of IDs");
    assert_eq!(
        (report.tasks, report.archived, report.old_prefix.as_deref()),
        (2, 0, Some("T"))
    );
    assert_eq!(report.renumbered, [], "T-001 and T-002 keep their numbers");
    assert_ne!(report.lines, Vec::<String>::new());
    // Served without its words
    let served = json!(report);
    assert_eq!(served.get("lines"), None);
    assert_eq!(served["renumbered"], json!([]));
    // A project with keys already
    assert_eq!(store.migrate_to_keys().unwrap(), None);
}

#[test]
fn a_renumbered_task_is_served_by_its_old_id_and_number() {
    assert_eq!(
        json!(RenumberedTask {
            from: "X-9".into(),
            number: 3
        }),
        json!({"from": "X-9", "number": 3})
    );
}

#[test]
fn the_lock_hook_logs_taking_and_releasing_the_lock() {
    let dir = TestDir::new();
    fs::create_dir_all(dir.path().join(TASK_DIR)).unwrap();
    project(&dir).hold_lock_for_test(-1.0).unwrap();
    let log = fs::read_to_string(dir.path().join(TASK_DIR).join(".lock-test.log")).unwrap();
    let pid = std::process::id();
    assert_eq!(log, format!("acquire {pid}\nrelease {pid}\n"));
}

/// Three versions of a file git merges, in the test's folder.
fn versions(dir: &TestDir, base: &str, ours: &str, theirs: &str) -> [std::path::PathBuf; 3] {
    let paths = ["base", "ours", "theirs"].map(|n| dir.path().join(n));
    for (path, text) in paths.iter().zip([base, ours, theirs]) {
        fs::write(path, text).unwrap();
    }
    paths
}

fn never_asked() -> Vec<String> {
    panic!("the base branch is asked only for a task file")
}

#[test]
fn a_task_file_is_merged_task_by_task_asking_the_base_branch_once() {
    let dir = TestDir::new();
    let doc = |tasks: Value| json!({"meta": {}, "tasks": tasks}).to_string();
    let one = json!({"id": "T-1", "name": "One", "status": "todo"});
    let two = json!({"id": "T-2", "name": "Two", "status": "todo"});
    let three = json!({"id": "T-3", "name": "Three", "status": "todo"});
    let [base, ours, theirs] = versions(
        &dir,
        &doc(json!([one])),
        &doc(json!([one, two])),
        &doc(json!([one, three])),
    );
    let asked = Cell::new(0);
    let conflicts = merge_versions_on(&base, &ours, &theirs, None, || {
        asked.set(asked.get() + 1);
        Vec::new()
    })
    .unwrap();
    assert_eq!((conflicts, asked.get()), (Vec::<String>::new(), 1));
    let merged: Value = serde_json::from_str(&fs::read_to_string(&ours).unwrap()).unwrap();
    let ids: Vec<&str> = merged["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["T-1", "T-2", "T-3"]);
}

/// ADR-009: of two tasks given one number, the one not on the base branch moves; the base branch's IDs as git has
/// them, read from its task file's text
#[test]
fn a_number_clash_moves_the_task_not_on_the_base_branch() {
    const B: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f80b2";
    const C: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f80c3";
    let dir = TestDir::new();
    let keyed = |tasks: Value| {
        json!({"meta": {"format": 2, "key": "ATM", "next_number": 5}, "tasks": tasks}).to_string()
    };
    let [base, ours, theirs] = versions(
        &dir,
        &keyed(json!([])),
        &keyed(json!([{"id": B, "number": 5}])),
        &keyed(json!([{"id": C, "number": 5}])),
    );
    merge_versions_on(&base, &ours, &theirs, None, || vec![C.to_string()]).unwrap();
    let merged: Value = serde_json::from_str(&fs::read_to_string(&ours).unwrap()).unwrap();
    assert_eq!(
        merged["tasks"][0]["number"],
        json!(6),
        "B, not on the base branch"
    );
    assert_eq!(
        super::ids_in(Some(&keyed(json!([{"id": C}, {"name": "no ID"}])))),
        [C]
    );
    assert_eq!(super::ids_in(Some("not JSON")), Vec::<String>::new());
    assert_eq!(super::ids_in(None), Vec::<String>::new());
}

#[test]
fn the_inbox_is_merged_item_by_item_an_empty_version_being_an_empty_inbox() {
    let dir = TestDir::new();
    let empty_inbox = serde_json::to_value(atm_common::inbox::Inbox::empty()).unwrap();
    let empty = empty_inbox.to_string();
    let [base, ours, theirs] = versions(&dir, "", &empty, &empty);
    let conflicts = merge_versions_on(
        &base,
        &ours,
        &theirs,
        Some(".agentic-task-manager/inbox.json"),
        never_asked,
    )
    .unwrap();
    assert_eq!(conflicts, Vec::<String>::new());
    let merged: Value = serde_json::from_str(&fs::read_to_string(&ours).unwrap()).unwrap();
    assert_eq!(merged, empty_inbox);
    // A version that isn't JSON is refused, naming it
    fs::write(&theirs, "not json").unwrap();
    let refused = merge_versions_on(
        &base,
        &ours,
        &theirs,
        Some("inbox-archive.json"),
        never_asked,
    )
    .unwrap_err();
    assert!(
        refused
            .to_string()
            .starts_with(&format!("{}: ", theirs.shown())),
        "named as atm shows a path (ATM-995): {refused}"
    );
}

#[test]
fn a_reviews_files_are_merged_by_the_review_merge() {
    let dir = TestDir::new();
    // comments.md, the base missing when both branches added it
    let [base, ours, theirs] = versions(&dir, "", "", "");
    fs::remove_file(&base).unwrap();
    let conflicts = merge_versions_on(
        &base,
        &ours,
        &theirs,
        Some("reviews/CR-1-ab12/comments.md"),
        never_asked,
    )
    .unwrap();
    assert_eq!(conflicts, Vec::<String>::new());
    // review.md whose header can't be read: git's to merge, by hand, ours as it was
    fs::write(&ours, "no header").unwrap();
    assert!(merge_versions_on(&base, &ours, &theirs, Some("review.md"), never_asked).is_err());
    assert_eq!(fs::read_to_string(&ours).unwrap(), "no header");
    // A side that can't be read
    fs::remove_file(&theirs).unwrap();
    let refused =
        merge_versions_on(&base, &ours, &theirs, Some("comments.md"), never_asked).unwrap_err();
    assert!(
        refused
            .to_string()
            .starts_with(&format!("{}: ", theirs.shown())),
        "named as atm shows a path (ATM-995): {refused}"
    );
}
