//! The JSON-in-git store's own operations, in a test's own project folder (outside git): where its files are, its
//! setup, bringing an old task folder up to date, the task-keys migration, the lock hook, and the merge of its task
//! files and inbox.

use std::cell::Cell;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use atm_common::test_dir::TestDir;
use atm_common::{FakeProcesses, FixedClock, Instant, TASK_DIR};
use serde_json::{Value, json};

use super::{RenumberedTask, StoreMaintenance, StoreSetup, merge_store_file};
use crate::test_support::outside_git;

/// The store's operations on the project in `dir`, outside git, at the test's time
fn project(dir: &TestDir) -> StoreMaintenance {
    StoreMaintenance::new(
        dir.path(),
        Arc::new(FixedClock::at(
            Instant::parse("2026-12-09T10:00:00Z").unwrap(),
        )),
        Arc::new(FakeProcesses::default()),
        outside_git(),
    )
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

/// A task folder linked elsewhere fails every operation's checks
#[cfg(unix)]
#[test]
fn a_task_folder_linked_elsewhere_is_refused_by_every_operation() {
    let dir = TestDir::new();
    let elsewhere = TestDir::new();
    std::os::unix::fs::symlink(elsewhere.path(), dir.path().join(TASK_DIR)).unwrap();
    let store = project(&dir);
    assert!(store.task_paths().is_err());
    assert!(store.set_up().is_err());
    assert!(store.set_up_plan().is_err());
    assert!(store.track_reviews().is_err());
    assert!(store.migrate().is_err());
    assert!(store.migrate_to_keys().is_err());
    assert!(store.hold_lock_for_test(0.0).is_err());
}

#[test]
fn outside_git_the_setup_adds_no_merge_driver_and_plans_none() {
    let dir = TestDir::new();
    let none = StoreSetup {
        git: false,
        driver_registered: false,
        gitattributes_added: false,
        readme: None,
        rewrite_hook: None,
    };
    assert_eq!(project(&dir).set_up_plan().unwrap(), none);
    assert_eq!(project(&dir).set_up().unwrap(), none);
    assert!(
        !project(&dir).track_reviews().unwrap(),
        "no merge for reviews outside git"
    );
}

/// With task data, the setup writes the task folder's README, and plans to
#[test]
fn with_task_data_the_setup_writes_the_readme() {
    let dir = TestDir::new();
    write_json(&tasks_file(&dir), &json!({"meta": {}, "tasks": []}));
    let store = project(&dir);
    assert_eq!(
        store.set_up_plan().unwrap().readme,
        Some(crate::readme::ReadmeState::Missing)
    );
    assert_eq!(
        store.set_up().unwrap().readme,
        Some(crate::readme::ReadmeState::Missing)
    );
    assert_eq!(
        store.set_up().unwrap().readme,
        Some(crate::readme::ReadmeState::Current),
        "written once"
    );
}

#[test]
fn a_migration_moves_a_legacy_task_file_into_the_task_folder() {
    let dir = TestDir::new();
    let store = project(&dir);
    // Nothing to bring up to date
    let nothing = store.migrate().unwrap();
    assert!(!nothing.tasks_exists);
    // A task file an older atm left in docs/
    write_json(
        &dir.path().join("docs/tasks.json"),
        &json!({"meta": {}, "tasks": []}),
    );
    let moved = store.migrate().unwrap();
    assert!(moved.tasks_exists);
    assert!(tasks_file(&dir).is_file() && !dir.path().join("docs/tasks.json").exists());
    assert_ne!(moved.lines, Vec::<String>::new(), "it says what it did");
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

/// A task file, the tasks' or a collection's (the inbox's, ADR-019), merged task by task, the base branch asked once
#[test]
fn a_task_file_is_merged_task_by_task_asking_the_base_branch_once() {
    let one = json!({"id": "T-1", "name": "One", "status": "todo"});
    let two = json!({"id": "T-2", "name": "Two", "status": "todo"});
    let three = json!({"id": "T-3", "name": "Three", "status": "todo"});
    for meta in [json!({}), json!({"collection": "inbox"})] {
        let doc = |tasks: Value| json!({"meta": meta, "tasks": tasks}).to_string();
        let dir = TestDir::new();
        let [base, ours, theirs] = versions(
            &dir,
            &doc(json!([one])),
            &doc(json!([one, two])),
            &doc(json!([one, three])),
        );
        let asked = Cell::new(0);
        let conflicts = merge_store_file(&base, &ours, &theirs, || {
            asked.set(asked.get() + 1);
            Vec::new()
        })
        .unwrap();
        assert_eq!(
            (conflicts, asked.get()),
            (Vec::<String>::new(), 1),
            "{meta}"
        );
        let merged: Value = serde_json::from_str(&fs::read_to_string(&ours).unwrap()).unwrap();
        let ids: Vec<&str> = merged["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["T-1", "T-2", "T-3"], "{meta}");
        assert_eq!(
            merged["meta"].get("collection"),
            meta.get("collection"),
            "its collection kept"
        );
    }
}

/// ADR-009: of two tasks given one number, the one not on the base branch moves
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
    merge_store_file(&base, &ours, &theirs, || vec![C.to_string()]).unwrap();
    let merged: Value = serde_json::from_str(&fs::read_to_string(&ours).unwrap()).unwrap();
    assert_eq!(
        merged["tasks"][0]["number"],
        json!(6),
        "B, not on the base branch"
    );
}

/// The base branch is asked for the IDs in the files of the collection merged: the inbox's for one of its files
#[test]
fn the_base_branch_is_asked_for_the_merged_collections_files() {
    let tasks = ["tasks.json", "tasks-archive.json"];
    let inbox = ["inbox.json", "inbox-archive.json"];
    for (path, files) in [
        (None, tasks),
        (Some(".agentic-task-manager/tasks.json"), tasks),
        (Some("tasks-archive.json"), tasks),
        (Some(".agentic-task-manager/inbox.json"), inbox),
        (Some("inbox-archive.json"), inbox),
        (Some("x/inbox.json.bak"), tasks),
    ] {
        assert_eq!(super::collection_files(path), files, "{path:?}");
    }
}

/// The base branch's task IDs, read from its task file's text: none from a file that isn't JSON, or none at all
#[test]
fn the_base_branchs_ids_are_read_from_its_task_file() {
    const C: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f80c3";
    let text = json!({"tasks": [{"id": C}, {"name": "no ID"}]}).to_string();
    assert_eq!(super::ids_in(Some(&text)), [C]);
    assert_eq!(super::ids_in(Some("not JSON")), Vec::<String>::new());
    assert_eq!(super::ids_in(None), Vec::<String>::new());
}

/// The base is the branch this side's file names, else the default; its task file and archive are each read there
#[test]
fn the_base_branchs_tasks_are_read_from_the_branch_ours_names_else_the_default() {
    const A: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f80a1";
    const C: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f80c3";
    let dir = TestDir::new();
    let ours = dir.path().join("ours");
    let branch = |name: &str| atm_common::BranchName::parse(name).unwrap();
    let asked = std::cell::RefCell::new(Vec::new());
    let on_remote = |on: &atm_common::BranchName, file: &str| {
        asked.borrow_mut().push(format!("{on}:{file}"));
        let id = if file.ends_with("tasks.json") { C } else { A };
        Some(json!({"tasks": [{"id": id}]}).to_string())
    };
    write_json(
        &ours,
        &json!({"meta": {"workflow": {"base": "dev"}}, "tasks": []}),
    );
    let found = super::tasks_on_base_branch(&ours, None, || panic!("a base named"), on_remote);
    assert_eq!(found, [C, A]);
    assert_eq!(
        asked.take(),
        [
            "dev:.agentic-task-manager/tasks.json",
            "dev:.agentic-task-manager/tasks-archive.json"
        ]
    );
    // None named, or a file that can't be read: the default
    for text in [json!({"tasks": []}).to_string(), "not JSON".to_owned()] {
        fs::write(&ours, text).unwrap();
        let path = Some(".agentic-task-manager/inbox.json");
        super::tasks_on_base_branch(&ours, path, || branch("main"), on_remote);
        assert_eq!(
            asked.take(),
            [
                "main:.agentic-task-manager/inbox.json",
                "main:.agentic-task-manager/inbox-archive.json"
            ]
        );
    }
    // What the base branch hasn't: none
    assert_eq!(
        super::tasks_on_base_branch(&ours, None, || branch("main"), |_, _| None),
        Vec::<String>::new()
    );
}
