//! `migrate` on a project in a folder of the test's own, its files read, written and moved. The steps on a document
//! are the tests above.

use super::*;
use crate::jsongit::files::read_json;
use crate::jsongit::paths::find_paths;
use crate::test_support::outside_git;
use atm_common::TASK_DIR;
use atm_common::test_dir::TestDir;

fn project(tasks: &str) -> (TestDir, Paths) {
    let dir = TestDir::new();
    std::fs::create_dir(dir.path().join(TASK_DIR)).unwrap();
    std::fs::write(dir.path().join(TASK_DIR).join("tasks.json"), tasks).unwrap();
    let paths = find_paths(dir.path(), &outside_git()).unwrap();
    (dir, paths)
}

#[test]
fn a_legacy_task_file_is_moved_and_the_folder_set_up() {
    let dir = TestDir::new();
    std::fs::create_dir(dir.path().join("docs")).unwrap();
    std::fs::write(dir.path().join("docs/tasks.json"), r#"{"tasks": []}"#).unwrap();
    std::fs::write(dir.path().join("docs/tasks-dashboard.html"), "old").unwrap();
    let paths = find_paths(dir.path(), &outside_git()).unwrap();
    let result = migrate(&paths, atm_common::Instant::now()).unwrap();
    assert_eq!(
        result["moved"],
        json!({"from": "docs/tasks.json", "to": ".agentic-task-manager/tasks.json", "git": false})
    );
    assert_eq!(
        result["removed_dashboard"],
        json!("docs/tasks-dashboard.html")
    );
    assert!(paths.tasks.is_file() && !dir.path().join("docs/tasks.json").exists());
    let ignore = std::fs::read_to_string(paths.dir.join(".gitignore")).unwrap();
    assert!(ignore.starts_with("# atm runtime files (managed by atm)\ntasks-dashboard.html\n"));
    assert_eq!(
        describe_migration(&result, &paths)[0],
        "Moved docs/tasks.json to .agentic-task-manager/tasks.json; removed docs/tasks-dashboard.html (the \
         dashboard now comes with atm: /atm-serve)."
    );
    // A second run has nothing to do
    let again = migrate(&paths, atm_common::Instant::now()).unwrap();
    assert_eq!(describe_migration(&again, &paths), ["Nothing to migrate."]);
}

#[test]
fn a_project_without_a_config_file_gets_one_saying_the_defaults_and_one_there_is_kept() {
    let (_dir, paths) = project(r#"{"tasks": []}"#);
    let config = paths.dir.join(crate::open::CONFIG_FILE);
    let result = migrate(&paths, atm_common::Instant::now()).unwrap();
    assert_eq!(
        result["config_created"],
        json!({"staged": false}),
        "outside git"
    );
    assert_eq!(
        std::fs::read_to_string(&config).unwrap(),
        crate::open::default_config_text()
    );
    assert!(describe_migration(&result, &paths).contains(
        &"Wrote .agentic-task-manager/config, this project's atm configuration: its store and version control, the \
          defaults."
            .to_string()
    ));
    // Inside git it is staged, and said so
    let staged = json!({"config_created": {"staged": true}});
    assert!(
        describe_migration(staged.as_object().unwrap(), &paths)[0]
            .ends_with("(staged, not committed).")
    );
    // One the user wrote is theirs
    std::fs::write(&config, "vcs = git\n").unwrap();
    let again = migrate(&paths, atm_common::Instant::now()).unwrap();
    assert_eq!(again["config_created"], json!(false));
    assert_eq!(std::fs::read_to_string(&config).unwrap(), "vcs = git\n");
}

#[test]
fn finish_times_and_with_user_are_filled_in_once() {
    let (_dir, paths) = project(
        r#"{"tasks": [
            {"id": "T-1", "status": "done", "updated_at": "2026-01-01T00:00:00Z"},
            {"id": "T-2", "status": "todo", "labels": ["interactive"]}
        ]}"#,
    );
    let result = migrate(&paths, atm_common::Instant::now()).unwrap();
    assert_eq!(
        (
            result["finish_times_filled"].clone(),
            result["with_user_from_label"].clone()
        ),
        (json!(1), json!(1))
    );
    let document = read_json(&paths.tasks).unwrap();
    assert_eq!(
        document["tasks"][0]["completed_at"],
        json!("2026-01-01T00:00:00Z")
    );
    assert_eq!(document["tasks"][1]["with"], json!("user"));
    // The label moved to `with: user` (ATM-721): gone from the task
    assert!(document["tasks"][1].get("labels").is_none());
    assert_eq!(
        document["meta"]["migrations"],
        json!(["interactive-label", "interactive-label-moved"])
    );
}

/// ATM-721 (decision 1): `with: user` alone says a task was done with the user, so the label `interactive` moves to it
/// on every task, finished and archived ones too, once; a `with` a task has stays
#[test]
fn the_interactive_label_moves_to_with_user_everywhere_once() {
    let (_dir, paths) = project(
        r#"{"meta": {"migrations": ["interactive-label"]}, "tasks": [
            {"id": "T-1", "status": "done", "completed_at": "2026-01-01T00:00:00Z", "labels": ["ux", "interactive"]},
            {"id": "T-2", "status": "todo", "with": "agent", "labels": ["interactive"]},
            {"id": "T-3", "status": "todo", "labels": ["ux"]}
        ]}"#,
    );
    std::fs::write(
        paths.archive(),
        r#"{"tasks": [{"id": "T-0", "status": "done", "completed_at": "2026-01-01T00:00:00Z", "labels": ["interactive"]}]}"#,
    )
    .unwrap();
    let result = migrate(&paths, atm_common::Instant::now()).unwrap();
    assert_eq!(result["interactive_label_moved"], json!(3));
    assert!(describe_migration(&result, &paths).contains(
        &"Moved the label interactive to `with: user` on 3 tasks, finished ones too: `with: user` alone says the work was done with you."
            .to_string()
    ));
    let document = read_json(&paths.tasks).unwrap();
    assert_eq!(document["tasks"][0]["labels"], json!(["ux"]));
    assert_eq!(document["tasks"][0]["with"], json!("user"));
    assert_eq!(document["tasks"][1]["with"], json!("agent"));
    assert!(document["tasks"][1].get("labels").is_none());
    assert_eq!(document["tasks"][2]["labels"], json!(["ux"]));
    let archived = read_json(&paths.archive()).unwrap();
    assert_eq!(archived["tasks"][0]["with"], json!("user"));
    // Once: a label put back later stays
    let mut again = document.clone();
    again["tasks"][2]["labels"] = json!(["interactive"]);
    std::fs::write(&paths.tasks, serde_json::to_string(&again).unwrap()).unwrap();
    assert_eq!(
        migrate(&paths, atm_common::Instant::now()).unwrap()["interactive_label_moved"],
        json!(0)
    );
}

/// ADR-009 (ATM-635): `key_final`, true or false, leaves the task file and the archive once, and says so; after it
/// the files are left alone
#[test]
fn key_final_is_dropped_from_the_tasks_and_the_archive_once() {
    let (_dir, paths) = project(
        r#"{"meta": {"format": 2, "key": "ATM"}, "tasks": [
            {"id": "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8001", "number": 1, "key_final": true, "status": "todo"},
            {"id": "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8002", "number": 2, "key_final": false, "status": "todo"},
            {"id": "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8003", "number": 3, "status": "todo"}
        ]}"#,
    );
    std::fs::write(
        paths.archive(),
        r#"{"tasks": [{"id": "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8000", "number": 9, "key_final": true, "status": "done"}]}"#,
    )
    .unwrap();
    let result = migrate(&paths, atm_common::Instant::now()).unwrap();
    assert_eq!(result["key_final_dropped"], json!(3));
    assert!(
        describe_migration(&result, &paths)
            .contains(&"Task keys are plain now (ADR-009): dropped key_final from 3 tasks (staged, not committed).".to_string())
    );
    for file in [paths.tasks.clone(), paths.archive()] {
        let document = read_json(&file).unwrap();
        assert!(
            document["tasks"]
                .as_array()
                .unwrap()
                .iter()
                .all(|t| t.get("key_final").is_none()),
            "{}",
            file.display()
        );
    }
    let document = read_json(&paths.tasks).unwrap();
    assert_eq!(
        document["tasks"][1]["number"],
        json!(2),
        "nothing else changed"
    );
    let again = migrate(&paths, atm_common::Instant::now()).unwrap();
    assert_eq!(again["key_final_dropped"], json!(0));
    assert_eq!(describe_migration(&again, &paths), ["Nothing to migrate."]);
}

/// Phases become sprints in the task file and the archive, which loses its phases, once
#[test]
fn phases_become_sprints_in_the_files_once() {
    let (_dir, paths) = project(
        r#"{"meta": {"phases": [{"id": 1, "name": "Setup"}]}, "tasks": [
            {"id": "T-2", "phase": 1, "status": "todo", "created_at": "2026-01-01T00:00:00Z"}
        ]}"#,
    );
    std::fs::write(
        paths.archive(),
        r#"{"meta": {"phases": [{"id": 1, "name": "Setup"}]}, "tasks": [
            {"id": "T-1", "phase": 1, "status": "done", "completed_at": "2026-01-02T00:00:00Z"}
        ]}"#,
    )
    .unwrap();
    let now = atm_common::Instant::parse("2026-05-01T08:00:00Z").unwrap();
    let result = migrate(&paths, now).unwrap();
    assert_eq!(result["sprints_from_phases"][0]["id"], json!("Setup"));
    assert!(
        describe_migration(&result, &paths)
            .iter()
            .any(|line| line.starts_with("Phases are now sprints"))
    );
    let document = read_json(&paths.tasks).unwrap();
    assert_eq!(document["tasks"][0]["sprint"], json!("Setup"));
    assert_eq!(document["meta"].get("phases"), None);
    let archived = read_json(&paths.archive()).unwrap();
    assert_eq!(archived["tasks"][0]["sprint"], json!("Setup"));
    assert_eq!(archived["meta"].get("phases"), None);
    assert_eq!(
        migrate(&paths, now).unwrap()["sprints_from_phases"],
        Value::Null
    );
}

/// A finished archived task without a finish time gets one too, counted with the task file's
#[test]
fn finish_times_are_filled_in_the_archive_too() {
    let (_dir, paths) = project(
        r#"{"tasks": [{"id": "T-2", "status": "skipped", "updated_at": "2026-01-03T00:00:00Z"}]}"#,
    );
    std::fs::write(
        paths.archive(),
        r#"{"tasks": [{"id": "T-1", "status": "done", "updated_at": "2026-01-02T00:00:00Z"}]}"#,
    )
    .unwrap();
    let result = migrate(&paths, atm_common::Instant::now()).unwrap();
    assert_eq!(result["finish_times_filled"], json!(2));
    assert!(describe_migration(&result, &paths).contains(
        &"Filled in the finish time of 2 finished tasks that had none, from the last update (completed_at/skipped_at)."
            .to_string()
    ));
    assert_eq!(
        read_json(&paths.tasks).unwrap()["tasks"][0]["skipped_at"],
        json!("2026-01-03T00:00:00Z")
    );
    assert_eq!(
        read_json(&paths.archive()).unwrap()["tasks"][0]["completed_at"],
        json!("2026-01-02T00:00:00Z")
    );
}

/// A per-project dashboard's leftovers (its copy, its server's record and log) are removed and said so; a record
/// that isn't one asks no server anything
#[test]
fn an_old_dashboards_files_are_removed() {
    let (_dir, paths) = project(r#"{"tasks": []}"#);
    for name in [DASHBOARD_FILE, OLD_SERVER_RECORD, OLD_SERVER_LOG] {
        std::fs::write(paths.dir.join(name), "old").unwrap();
    }
    let result = migrate(&paths, atm_common::Instant::now()).unwrap();
    assert_eq!(
        result["cleaned_up"],
        json!({"dashboard": true, "server": null})
    );
    for name in [DASHBOARD_FILE, OLD_SERVER_RECORD, OLD_SERVER_LOG] {
        assert!(!paths.dir.join(name).exists(), "{name}");
    }
    assert!(describe_migration(&result, &paths).contains(
        &"Removed this project's old dashboard files: one dashboard for all your projects now comes with atm \
          (/atm-serve)."
            .to_string()
    ));
    // A server stopped is said with its pid
    let stopped = json!({"cleaned_up": {"dashboard": false, "server": 42}});
    assert!(
        describe_migration(stopped.as_object().unwrap(), &paths)[0]
            .contains("stopped its old dashboard server (pid 42)")
    );
    assert_eq!(
        migrate(&paths, atm_common::Instant::now()).unwrap()["cleaned_up"],
        Value::Null
    );
}

/// An old task file beside the new one is left where it is, with a warning, the new one used
#[test]
fn an_old_task_file_beside_the_new_one_is_a_warning() {
    let (dir, paths) = project(r#"{"tasks": []}"#);
    std::fs::create_dir(dir.path().join("docs")).unwrap();
    std::fs::write(dir.path().join("docs/tasks.json"), r#"{"tasks": []}"#).unwrap();
    let result = migrate(&paths, atm_common::Instant::now()).unwrap();
    assert_eq!(result["moved"], Value::Null);
    assert_eq!(
        describe_migration(&result, &paths)[0],
        "warning: both docs/tasks.json and .agentic-task-manager/tasks.json exist; using \
         .agentic-task-manager/tasks.json. Remove the old file when you no longer need it."
    );
    assert!(dir.path().join("docs/tasks.json").is_file());
}

/// A move tracked by git, and no task file at all, as the migration says them
#[test]
fn a_move_with_git_and_no_task_file_are_said() {
    let (dir, paths) = project(r#"{"tasks": []}"#);
    let moved = json!({"moved": {"from": "tasks.json", "to": ".agentic-task-manager/tasks.json", "git": true}});
    assert_eq!(
        describe_migration(moved.as_object().unwrap(), &paths)[0],
        "Moved tasks.json to .agentic-task-manager/tasks.json (staged with git mv, not committed)."
    );
    std::fs::remove_file(&paths.tasks).unwrap();
    let result = migrate(&paths, atm_common::Instant::now()).unwrap();
    assert_eq!(
        describe_migration(&result, &paths),
        ["No tasks.json found. Run /atm-create-tasks to create one."]
    );
    assert!(dir.path().join(TASK_DIR).is_dir());
}

/// The task-keys migration rewrites the task file and the archive in the keys format and says what it renumbered;
/// a file in it already is left alone
#[test]
fn the_keys_migration_rewrites_the_files_once() {
    let (_dir, paths) = project(
        r#"{"meta": {"id": "3f2a9c1e", "project": "Agentic Task Manager", "next_id": 14}, "tasks": [
            {"id": "T-012", "name": "twelve", "status": "todo"},
            {"id": "T-P1-03", "name": "odd", "status": "todo"}
        ]}"#,
    );
    std::fs::write(
        paths.archive(),
        r#"{"meta": {}, "tasks": [{"id": "T-001", "name": "one", "status": "done"}]}"#,
    )
    .unwrap();
    let report = migrate_to_keys(&paths).unwrap().expect("migrated");
    assert_eq!((report.tasks, report.archived), (3, 1));
    assert_eq!(
        describe_keys_migration(&report),
        [
            "Task keys: 3 tasks (1 archived) are stored by UUID now and shown as ATM-<number>, keeping their \
             numbers; T-<number> still finds each (staged, not committed).",
            "  T-P1-03 is ATM-14 (its old ID still finds it)"
        ]
    );
    assert_eq!(read_json(&paths.tasks).unwrap()["meta"]["format"], json!(2));
    assert_eq!(
        read_json(&paths.archive()).unwrap()["tasks"][0]["number"],
        json!(1)
    );
    assert!(migrate_to_keys(&paths).unwrap().is_none());
}

/// ADR-009 (ATM-636): what a merge renumbered is said once by the next migrate, then forgotten
#[test]
fn what_a_merge_renumbered_is_said_once() {
    let (_dir, paths) = project(
        r#"{"meta": {"format": 2, "key": "ATM", "renumbered": [{"from": "ATM-5", "to": "ATM-9"}]}, "tasks": [
            {"id": "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8009", "number": 9, "aliases": ["ATM-5"], "status": "todo"}
        ]}"#,
    );
    let result = migrate(&paths, atm_common::Instant::now()).unwrap();
    assert_eq!(
        result["renumbered"],
        json!([{"from": "ATM-5", "to": "ATM-9"}])
    );
    assert!(describe_migration(&result, &paths).contains(
        &"ATM-5 is now ATM-9 (both branches made ATM-5); ATM-5 still finds it.".to_string()
    ));
    assert_eq!(
        read_json(&paths.tasks).unwrap()["meta"].get("renumbered"),
        None
    );
    let again = migrate(&paths, atm_common::Instant::now()).unwrap();
    assert_eq!(again["renumbered"], json!([]));
    assert_eq!(describe_migration(&again, &paths), ["Nothing to migrate."]);
}
