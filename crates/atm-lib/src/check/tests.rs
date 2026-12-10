//! `atm doctor`'s checks of a document as a whole: what spans its tasks (repeated IDs, the archive, closed sprints,
//! cycles), each task checked in it, and a project as its store holds it. One task's own checks are `task`'s tests.

use atm_common::ForeignReference;
use atm_common::rules::ForeignDependency;
use serde_json::{Map, Value, json};

use super::test_support::task;
use super::{DoctorReport, check_data, check_project};

/// The errors and warnings for a document with these tasks (and `meta`), nothing archived
fn checked(meta: &Value, tasks: &Value) -> (Vec<String>, Vec<String>) {
    check_data(
        &json!({"meta": meta, "tasks": tasks}),
        None,
        false,
        &[],
        &no_other,
    )
}

/// No other project's task is found (a task's checks of one are `task`'s tests)
fn no_other(_: &ForeignReference) -> Option<ForeignDependency> {
    None
}

#[test]
fn a_good_file_has_nothing_to_say() {
    let document = json!({"tasks": [
        task("T-1", &json!({"status": "done"})),
        task("T-2", &json!({"dependencies": ["T-1", "T-0"]}))
    ]});
    let archived = [serde_json::from_value::<atm_common::Task>(json!({"id": "T-0"})).unwrap()];
    assert_eq!(
        check_data(&document, None, false, &archived, &no_other),
        (Vec::new(), Vec::new())
    );
    assert_eq!(checked(&json!({}), &json!([])), (Vec::new(), Vec::new()));
}

#[test]
fn errors_and_warnings_are_named_in_order_across_the_tasks() {
    let document = json!({"tasks": [
        {"id": "T-1", "name": "a", "type": "odd", "status": "nope", "priority": "P9", "labels": ["Bad"]},
        {"id": "T-1", "name": "b", "type": "feature", "status": "todo", "dependencies": ["T-2"]},
        {"id": "T-2", "name": "c", "type": "feature", "status": "todo", "dependencies": ["T-1"], "resolution": "done"},
        {"name": "no id"}
    ]});
    let (errors, warnings) = check_data(&document, None, false, &[], &no_other);
    assert_eq!(
        errors,
        [
            "T-1: the ID is used by 2 tasks",
            "T-1: the status 'nope' is not one of the project's statuses",
            "T-1: the label 'Bad' isn't lowercase letters, digits, - and _",
            "T-2: has a resolution (done) but isn't done or skipped",
            "task #4: needs an \"id\" (a non-empty string)",
            "dependency cycle: T-1 -> T-2 -> T-1",
        ]
    );
    assert_eq!(
        warnings,
        [
            "T-1: the type 'odd' is not one of the project's types",
            "T-1: the priority 'P9' is not one of the project's priorities",
        ]
    );
}

#[test]
fn an_unusable_vocabulary_is_an_error_and_the_defaults_check_the_rest() {
    let (errors, _) = checked(
        &json!({"types": []}),
        &json!([task("T-1", &json!({"status": "nope"}))]),
    );
    assert_eq!(
        errors,
        [
            "meta.types must be a non-empty list",
            "T-1: the status 'nope' is not one of the project's statuses",
        ]
    );
}

#[test]
fn a_task_without_a_non_empty_string_id_is_named_by_its_place() {
    let (errors, _) = checked(
        &json!({}),
        &json!([task("T-1", &json!({})), {"id": ""}, {"id": 3}, "not a task"]),
    );
    assert_eq!(
        errors,
        [
            "task #2: needs an \"id\" (a non-empty string)",
            "task #3: needs an \"id\" (a non-empty string)",
            "task #4: needs an \"id\" (a non-empty string)",
        ]
    );
}

#[test]
fn a_repeated_id_is_named_once_with_its_count() {
    let (errors, _) = checked(
        &json!({}),
        &json!([
            task("T-2", &json!({})),
            task("T-1", &json!({})),
            task("T-2", &json!({})),
            task("T-2", &json!({}))
        ]),
    );
    assert_eq!(errors, ["T-2: the ID is used by 3 tasks"]);
}

#[test]
fn an_id_in_both_the_task_file_and_the_archive_is_an_error() {
    let archived = [serde_json::from_value::<atm_common::Task>(json!({"id": "T-1"})).unwrap()];
    let document = json!({"tasks": [task("T-1", &json!({}))]});
    let (errors, _) = check_data(&document, None, false, &archived, &no_other);
    assert_eq!(
        errors,
        ["T-1: in both tasks.json and the archive (atm db archive keeps the tasks.json copy)"]
    );
}

#[test]
fn an_open_task_in_a_closed_sprint_is_warned_about() {
    let meta = json!({"sprints": [{"id": "Old", "state": "closed"}]});
    let (_, warnings) = checked(
        &meta,
        &json!([
            task("T-1", &json!({"sprint": "Old"})),
            task("T-2", &json!({"sprint": "Old", "status": "done"}))
        ]),
    );
    assert_eq!(
        warnings,
        [
            "T-1: todo in the closed sprint 'Old', where the loop won't take it: atm sprint move T-1 --to backlog \
          (or --to active)"
        ]
    );
}

#[test]
fn the_releases_are_checked_with_the_document() {
    let meta = json!({"releases": [{"id": "1.0"}], "sprints": [{"id": "S1", "release": "2.0"}]});
    let tasks = json!([task(
        "T-1",
        &json!({"release": "1.0", "status": "done", "merged_at": "2026-05-01T00:00:00Z", "pr": {"number": 7}})
    )]);
    assert_eq!(
        checked(&meta, &tasks),
        (
            vec!["the sprint 'S1': the release '2.0' is not one of meta.releases".to_owned()],
            vec![
                "the release '1.0': all its tasks are merged, but it is still planned: atm vcs pushed --pr 7 \
                 releases it"
                    .to_owned()
            ]
        )
    );
}

/// What doctor says of a field atm can't read
fn unread(record: &str, field: &str, held: &str) -> String {
    format!("{record}: '{field}' holds {held}, which atm can't read and leaves as it is")
}

/// Each is named once: by the raw checks where they name it (an error), else as a field atm can't read (a warning)
#[test]
fn the_fields_atm_cant_read_are_warned_about_with_their_records() {
    let meta = json!({
        "next_id": "x",
        "releases": [{"id": "1.0", "released_at": "soon"}],
        "sprints": [{"id": "S1", "release": "x y", "start": "soon"}]
    });
    let document =
        json!({"meta": meta, "tasks": [task("T-1", &json!({"created_at": 5, "labels": "a"}))]});
    let archived =
        [serde_json::from_value::<atm_common::Task>(json!({"id": "T-0", "status": 5})).unwrap()];
    assert_eq!(
        check_data(&document, None, false, &archived, &no_other),
        (
            vec![
                "T-1: 'labels' must be a list of strings".to_owned(),
                "the sprint 'S1': the release 'x y' is not one of meta.releases".to_owned(),
            ],
            vec![
                unread("meta", "next_id", "'x'"),
                unread("the sprint 'S1'", "start", "'soon'"),
                unread("the release '1.0'", "released_at", "'soon'"),
                unread("T-1", "created_at", "5"),
                unread("T-0 in the archive", "status", "5"),
            ]
        )
    );
}

#[test]
fn a_projects_inbox_and_coordination_record_are_checked_with_it() {
    let inbox = atm_common::inbox::Inbox::read(json!({"version": 1, "next": 2, "items": [
        {"id": "IN-1", "state": "created", "text": "a", "created_at": 5}
    ]}))
    .unwrap();
    let claims = json!({"claims": {"T-1": {"agent": 5}}});
    let store = atm_db::MemoryStore::new(vec![], vec![], &Map::new())
        .unwrap()
        .with_inbox(inbox, atm_common::inbox::Inbox::empty())
        .with_claims(claims.as_object().unwrap());
    let project = crate::runtime::MemoryRuntime::of(store).open("p1");
    let report = check_project(&project, false).unwrap();
    assert_eq!(
        report.warnings,
        [
            unread("the inbox's IN-1", "created_at", "5"),
            unread("the coordination record's claim on T-1", "agent", "5"),
        ]
    );
    assert_eq!(report.errors, Vec::<String>::new());
}

#[test]
fn an_inbox_atm_cant_read_is_an_error() {
    let dir = atm_common::test_dir::TestDir::new();
    dir.with_file(
        &format!("{}/tasks.json", atm_common::TASK_DIR),
        r#"{"meta": {}, "tasks": []}"#,
    );
    let inbox = dir.with_file(
        &format!("{}/inbox.json", atm_common::TASK_DIR),
        r#"{"version": 9, "next": 1, "items": []}"#,
    );
    let project = crate::runtime::MemoryRuntime::default()
        .with_state_dir(dir.path())
        .runtime()
        .open_project(&atm_common::ProjectAddress::of_folder(dir.path()), false)
        .unwrap();
    assert_eq!(
        check_project(&project, false).unwrap().errors,
        [format!(
            "{}: the inbox: version 9, which this atm doesn't know",
            atm_common::PathText::shown(&inbox)
        )]
    );
}

#[test]
fn a_cycle_is_found_among_the_tasks_whose_dependencies_are_a_list() {
    let (errors, _) = checked(
        &json!({}),
        &json!([
            task("T-1", &json!({"dependencies": ["T-2"]})),
            task("T-2", &json!({"dependencies": ["T-3"]})),
            task("T-3", &json!({"dependencies": ["T-1"]})),
            task("T-4", &json!({"dependencies": "T-1"}))
        ]),
    );
    assert_eq!(
        errors,
        [
            "T-4: 'dependencies' must be a list of strings",
            "dependency cycle: T-1 -> T-2 -> T-3 -> T-1",
        ]
    );
}

#[test]
fn a_project_is_checked_as_its_store_holds_it_with_its_count() {
    let store = atm_db::MemoryStore::new(
        vec![
            serde_json::from_value::<atm_common::Task>(task("T-1", &json!({}))).unwrap(),
            serde_json::from_value::<atm_common::Task>(task(
                "T-2",
                &json!({"dependencies": ["T-9"]}),
            ))
            .unwrap(),
        ],
        vec![],
        &Map::new(),
    )
    .unwrap();
    let project = crate::runtime::MemoryRuntime::of(store).open("p1");
    let report = check_project(&project, false).unwrap();
    assert_eq!(
        report,
        DoctorReport {
            errors: vec!["T-2: depends on T-9, which doesn't exist".into()],
            warnings: Vec::new(),
            count: Some(2),
        }
    );
}

#[test]
fn the_config_files_keys_atm_doesnt_know_are_named_the_projects_and_the_users() {
    let dir = atm_common::test_dir::TestDir::new();
    dir.with_file(
        &format!("{}/tasks.json", atm_common::TASK_DIR),
        r#"{"meta": {}, "tasks": []}"#,
    );
    dir.with_file(
        &format!("{}/config", atm_common::TASK_DIR),
        "store = json-git\nvsc = git\n",
    );
    let users = dir.with_file(
        "user/config",
        "stat.dir = x\nfuture.key = y\nstate.dir = s\n",
    );
    let environment = atm_common::FakeEnvironment::of(&[("ATM_CONFIG", users.to_str().unwrap())]);
    let project = crate::runtime::MemoryRuntime::default()
        .in_environment(environment)
        .with_state_dir(dir.path())
        .runtime()
        .open_project(&atm_common::ProjectAddress::of_folder(dir.path()), false)
        .unwrap();
    let warnings = check_project(&project, false).unwrap().warnings;
    let shown = |file: &std::path::Path| atm_common::PathText::shown(file);
    assert_eq!(
        warnings,
        [
            format!(
                "{}: atm doesn't know the key vsc (a newer atm's, or a typo?) and ignores it",
                shown(&dir.path().join(atm_common::TASK_DIR).join("config"))
            ),
            format!(
                "{}: atm doesn't know the keys future.key, stat.dir (a newer atm's, or a typo?) and ignores them",
                shown(&users)
            ),
        ]
    );
    // A config file of the user's that can't be read is said too
    std::fs::write(&users, "nonsense\n").unwrap();
    let warnings = check_project(&project, false).unwrap().warnings;
    assert!(
        warnings[1].ends_with("line 1: not `key = value`"),
        "{warnings:?}"
    );
}
