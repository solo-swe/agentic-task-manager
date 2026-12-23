//! `atm doctor`'s checks of a document as a whole: what spans its tasks (repeated IDs, the archive, closed sprints,
//! cycles), each task checked in it, and a project as its store holds it. One task's own checks are `task`'s tests.

use atm_common::ids::SprintId;
use atm_common::project_record::VocabList;
use atm_common::rules::ForeignDependency;
use atm_common::{ForeignReference, MalformedField, MalformedValue, RecordPlace, TaskId};
use serde_json::{Map, Value, json};

use super::test_support::{record, task, typed_task};
use super::{DoctorReport, check_data, check_project};

/// The errors and warnings for a record with these tasks (and `meta`), nothing archived, nothing the store couldn't
/// read
fn checked(meta: &Value, tasks: &Value) -> (Vec<String>, Vec<String>) {
    check_data((&record(meta, tasks), &[]), None, false, &[], &no_other)
}

/// The value `held` (`text` when it is a text) at `place` that the store couldn't read, in its field `name`
fn malformed(place: RecordPlace, name: &'static str, held: &str) -> MalformedValue {
    let text = held
        .strip_prefix('\'')
        .and_then(|held| held.strip_suffix('\''))
        .map(String::from);
    MalformedValue {
        place,
        field: MalformedField::new(name, held.to_string(), text),
    }
}

fn task_at(id: Option<&str>, at: usize) -> RecordPlace {
    RecordPlace::Task {
        id: id.map(|id| TaskId::parse(id).unwrap()),
        at,
    }
}

/// No other project's task is found (a task's checks of one are `task`'s tests)
fn no_other(_: &ForeignReference) -> Option<ForeignDependency> {
    None
}

/// With `files`, a finished task's files that aren't in the working copy are named; an unfinished task's aren't
/// looked for, nor any without `files`
#[test]
fn a_finished_tasks_files_that_dont_exist_are_warned_about_when_asked() {
    let dir = atm_common::test_dir::TestDir::new();
    dir.with_file("src/here.rs", "");
    let tasks = json!([
        task(
            "T-1",
            &json!({"status": "done", "files": ["src/here.rs", "src/gone.rs"]})
        ),
        task("T-2", &json!({"files": ["src/gone.rs"]})),
        // A path its text only mentions is not looked for: it may name a file the task removed
        task(
            "T-3",
            &json!({"status": "done", "description": "Removed `src/old.rs`."})
        )
    ]);
    let data = record(&json!({}), &tasks);
    let (_, warnings) = check_data((&data, &[]), Some(dir.path()), true, &[], &no_other);
    assert_eq!(warnings, ["T-1: the file src/gone.rs doesn't exist"]);
    let (_, unasked) = check_data((&data, &[]), Some(dir.path()), false, &[], &no_other);
    assert_eq!(unasked, Vec::<String>::new());
}

#[test]
fn a_good_file_has_nothing_to_say() {
    let tasks = json!([
        task("T-1", &json!({"status": "done"})),
        task("T-2", &json!({"dependencies": ["T-1", "T-0"]}))
    ]);
    let archived = [typed_task("T-0", &json!({"status": "done"}))];
    assert_eq!(
        check_data(
            (&record(&json!({}), &tasks), &[]),
            None,
            false,
            &archived,
            &no_other
        ),
        (Vec::new(), Vec::new())
    );
    assert_eq!(checked(&json!({}), &json!([])), (Vec::new(), Vec::new()));
}

#[test]
fn errors_and_warnings_are_named_in_order_across_the_tasks() {
    let tasks = json!([
        {"id": "T-1", "name": "a", "type": "odd", "status": "nope", "priority": "P9", "labels": ["Bad"]},
        {"id": "T-1", "name": "b", "type": "feature", "status": "todo", "dependencies": ["T-2"]},
        {"id": "T-2", "name": "c", "type": "feature", "status": "todo", "dependencies": ["T-1"], "resolution": "done"},
        {"name": "no id"}
    ]);
    let (errors, warnings) = checked(&json!({}), &tasks);
    assert_eq!(
        errors,
        [
            "T-1: the ID is used by 2 tasks",
            "T-1: the status 'nope' is not one of the project's statuses",
            "T-2: has a resolution (done) but isn't done or skipped",
            "task #4: needs an \"id\" (a non-empty string)",
            "task #4: needs a 'type' (a non-empty string)",
            "task #4: needs a 'status' (a non-empty string)",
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

/// A field atm can't read is named once, as one, by the store's report; a task by its place among the tasks
#[test]
fn a_task_without_a_non_empty_text_id_is_named_by_its_place() {
    let data = record(
        &json!({}),
        &json!([task("T-1", &json!({})), {"id": ""}, "not a task", {"id": 3, "name": 4}, {}]),
    );
    let unreadable = [
        malformed(RecordPlace::TaskList, "tasks", "'not a task'"),
        malformed(task_at(None, 3), "id", "3"),
        malformed(task_at(None, 3), "name", "4"),
    ];
    let (errors, warnings) = check_data((&data, &unreadable), None, false, &[], &no_other);
    let needs = |place: usize, fields: &[&str]| -> Vec<String> {
        fields
            .iter()
            .map(|named| format!("task #{place}: needs {named} (a non-empty string)"))
            .collect()
    };
    let every = ["an \"id\"", "a 'name'", "a 'type'", "a 'status'"];
    let mut expected = vec![unread("the task file", "tasks", "'not a task'")];
    expected.extend(needs(2, &every));
    expected.extend(needs(3, &every[2..]));
    expected.extend([unread("task #3", "id", "3"), unread("task #3", "name", "4")]);
    expected.extend(needs(4, &every));
    assert_eq!(errors, expected);
    assert_eq!(warnings, Vec::<String>::new());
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
    let archived = [typed_task("T-1", &json!({"status": "done"}))];
    let tasks = record(&json!({}), &json!([task("T-1", &json!({}))]));
    let (errors, _) = check_data((&tasks, &[]), None, false, &archived, &no_other);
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
            task("T-2", &json!({"sprint": "Old", "status": "done"})),
            // One with no ID: named by its place among the errors, not here
            json!({"name": "x", "type": "feature", "status": "todo", "sprint": "Old"})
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

/// Each value the store couldn't read is named once: an error, in every record, even where atm works on without it;
/// the settings' first, each task's after its own checks, the archive's last
#[test]
fn the_values_the_store_couldnt_read_are_errors_named_with_their_records() {
    let meta = json!({"sprints": [{"id": "S1"}]});
    let tasks = json!([task("T-1", &json!({}))]);
    let archived = [typed_task("T-0", &json!({"status": "done"}))];
    let sprint = RecordPlace::Sprint(SprintId::parse("S1").unwrap());
    let archived_place = RecordPlace::ArchivedTask {
        id: Some(TaskId::parse("T-0").unwrap()),
        at: 1,
    };
    let unreadable = [
        malformed(archived_place, "priority", "5"),
        malformed(task_at(Some("T-1"), 1), "created_at", "5"),
        malformed(RecordPlace::Settings, "next_id", "'x'"),
        malformed(sprint, "start", "'soon'"),
    ];
    assert_eq!(
        check_data(
            (&record(&meta, &tasks), &unreadable),
            None,
            false,
            &archived,
            &no_other
        ),
        (
            vec![
                unread("meta", "next_id", "'x'"),
                unread("the sprint 'S1'", "start", "'soon'"),
                unread("T-1", "created_at", "5"),
                unread("T-0 in the archive", "priority", "5"),
            ],
            Vec::new()
        )
    );
}

/// An archived task needs what a working one needs, named by its ID or its place in the archive
#[test]
fn an_archived_task_needs_its_required_fields() {
    let archived = [
        serde_json::from_value::<atm_common::Task>(json!({"id": "T-0", "status": "done"})).unwrap(),
        serde_json::from_value::<atm_common::Task>(
            json!({"id": "", "name": "n", "type": "feature", "status": "done"}),
        )
        .unwrap(),
    ];
    let (errors, _) = check_data(
        (&record(&json!({}), &json!([])), &[]),
        None,
        false,
        &archived,
        &no_other,
    );
    assert_eq!(
        errors,
        [
            "T-0 in the archive: needs a 'name' (a non-empty string)",
            "T-0 in the archive: needs a 'type' (a non-empty string)",
            "task #2 in the archive: needs an \"id\" (a non-empty string)",
        ]
    );
}

/// The settings' values the store couldn't read are named before what the vocabulary makes of the rest, which reads
/// each as absent
#[test]
fn the_settings_the_store_couldnt_read_are_named_first() {
    let meta = json!({"statuses": [
        {"id": "todo", "kind": "todo"}, {"id": "doing", "kind": "active"}, {"id": "done", "kind": 5}
    ]});
    let tasks = json!([task("T-1", &json!({}))]);
    let entry = RecordPlace::Term {
        list: VocabList::Status,
        at: 3,
        id: Some("done".into()),
    };
    let unreadable = [malformed(entry, "kind", "5")];
    assert_eq!(
        check_data((&record(&meta, &tasks), &unreadable), None, false, &[], &no_other),
        (
            vec![
                unread("the entry 'done' of meta.statuses", "kind", "5"),
                "meta.statuses: \"done\" has the kind none; use one of todo, active, review, blocked, done, skipped"
                    .to_owned(),
            ],
            Vec::new()
        )
    );
    // Read as absent, a setting of the wrong type is its default
    let meta = json!({"sprints": [{"id": "S1", "goal": 5}], "review": 5});
    assert_eq!(checked(&meta, &json!([])), (Vec::new(), Vec::new()));
}

#[test]
fn a_projects_coordination_record_is_checked_with_it() {
    let claims = json!({"claims": {"T-1": {"agent": 5}}, "resolved": {"T-2": {"by": "x"}}});
    let store = atm_db::MemoryStore::new(vec![], vec![], &Map::new()).unwrap();
    let project = crate::runtime::MemoryRuntime::of(store)
        .with_claims("p1", claims.as_object().unwrap())
        .open("p1");
    let report = check_project(&project, false).unwrap();
    // What a local record in memory couldn't read is none: jsongit's names what its file holds
    assert_eq!(
        report.errors,
        ["the coordination record's decision on T-2: needs a 'command' (a non-empty string)"]
    );
    assert_eq!(report.warnings, Vec::<String>::new());
}

/// The inbox collection's file that atm can't read is an error, and so is one still in the inbox's own shape (read as
/// an empty collection, which `atm db migrate` rewrites, ATM-1170)
#[test]
fn an_inbox_atm_cant_read_is_an_error() {
    let dir = atm_common::test_dir::TestDir::new();
    dir.with_file(
        &format!("{}/tasks.json", atm_common::TASK_DIR),
        r#"{"meta": {}, "tasks": []}"#,
    );
    let inbox = format!("{}/inbox.json", atm_common::TASK_DIR);
    let errors = |text: &str| {
        dir.with_file(&inbox, text);
        let project = crate::runtime::MemoryRuntime::default()
            .with_state_dir(dir.path())
            .runtime()
            .open_project(&atm_common::ProjectAddress::of_folder(dir.path()))
            .unwrap();
        check_project(&project, false).unwrap().errors
    };
    let unreadable = errors("not JSON");
    assert_eq!(unreadable.len(), 1, "{unreadable:?}");
    assert!(unreadable[0].contains("inbox.json"), "{unreadable:?}");
    let old = errors(r#"{"version": 1, "next": 2, "items": [{"id": "IN-1"}]}"#);
    assert_eq!(old.len(), 1, "{old:?}");
    assert!(old[0].contains("atm db migrate rewrites it"), "{old:?}");
    assert_eq!(
        errors(r#"{"meta": {"collection": "inbox"}, "tasks": []}"#),
        Vec::<String>::new()
    );
    // What is wrong with the tasks is said once: the store, which fails reading them, says nothing more until it is fixed
    dir.with_file(
        &format!("{}/tasks.json", atm_common::TASK_DIR),
        r#"{"meta": {"statuses": [{"id": "todo", "kind": "todo"}]}, "tasks": []}"#,
    );
    let tasks = errors("not JSON");
    assert_eq!(tasks.len(), 1, "{tasks:?}");
    assert!(tasks[0].contains("'active'"), "{tasks:?}");
}

/// ATM-1082: a sync interval atm can't use is an error, read as none; a good one, or none, is nothing to report
#[test]
fn a_sync_interval_atm_cant_use_is_an_error() {
    let dir = atm_common::test_dir::TestDir::new();
    dir.with_file(
        &format!("{}/tasks.json", atm_common::TASK_DIR),
        r#"{"meta": {}, "tasks": []}"#,
    );
    let config = format!("{}/config", atm_common::TASK_DIR);
    let errors = |text: &str| {
        dir.with_file(&config, text);
        let project = crate::runtime::MemoryRuntime::default()
            .with_state_dir(dir.path())
            .runtime()
            .open_project(&atm_common::ProjectAddress::of_folder(dir.path()))
            .unwrap();
        check_project(&project, false).unwrap().errors
    };
    for key in ["store.sync_interval", "reviews.sync_interval"] {
        for bad in ["soon", "0", "-5", "1.5"] {
            let found = errors(&format!("{key} = {bad}\n"));
            assert_eq!(found.len(), 1, "{bad}: {found:?}");
            assert!(found[0].starts_with(&format!("{key}: ")), "{found:?}");
        }
        assert_eq!(errors(&format!("{key} = 300\n")), Vec::<String>::new());
    }
    assert_eq!(errors("store = json-git\n"), Vec::<String>::new());
}

/// ADR-007 §8: another project in the workspaces with this one's key, in any case, is named with its workspace
#[test]
fn another_registered_project_with_the_same_key_is_warned_about() {
    let project = keyed_projects().open("p1");
    assert_eq!(
        super::shared_key_warning(&project, Some("ATM")).as_deref(),
        Some(
            "Two projects in your workspaces use the key ATM (p2 (workspace default), p2 (workspace work)): their keys \
             read the same across projects, so they show by UUID there; rename one with `atm project key set`"
        )
    );
    assert_eq!(
        super::shared_key_warning(&project, Some("XYZ"))
            .as_deref()
            .map(|w| w.contains("p3")),
        Some(true)
    );
    assert_eq!(super::shared_key_warning(&project, Some("NONE")), None);
    assert_eq!(super::shared_key_warning(&project, None), None);
}

/// An atm whose `default` workspace lists `p1` (key `ATM`), `p2` (`atm`) and `p3` (`XYZ`), and whose `work` lists `p2`
/// again
fn keyed_projects() -> crate::runtime::MemoryRuntime {
    let keyed = |key: &str| {
        let meta = json!({"format": 2, "key": key, "next_number": 1});
        atm_db::MemoryStore::new(vec![], vec![], meta.as_object().unwrap()).unwrap()
    };
    crate::runtime::MemoryRuntime::of(keyed("ATM"))
        .listing("default", "p2", keyed("atm"))
        .listing("default", "p3", keyed("XYZ"))
        .listing("work", "p2", keyed("atm"))
}

/// The projects with a key, in any case, are found in every workspace that lists them, the one asking left out
#[test]
fn the_projects_sharing_a_key_are_found_in_every_workspace_but_the_one_asking() {
    let runtime = keyed_projects();
    let work = atm_common::WorkspaceId::parse("work").unwrap();
    let default = atm_common::WorkspaceId::parse("default").unwrap();
    assert_eq!(
        super::key_users(&runtime.open("p1"), "ATM"),
        [(default.clone(), "p2".to_owned()), (work, "p2".to_owned())]
    );
    assert_eq!(super::key_users(&runtime.open("p3"), "xyz"), []);
    assert_eq!(
        super::key_users(&runtime.open("p3"), "atm")[0],
        (default, "p1".to_owned())
    );
    assert_eq!(super::key_users(&runtime.open("p1"), "NONE"), []);
}

#[test]
fn a_file_with_no_task_list_is_not_a_task_file() {
    let dir = atm_common::test_dir::TestDir::new();
    dir.with_file(
        &format!("{}/tasks.json", atm_common::TASK_DIR),
        r#"{"meta": {}}"#,
    );
    let project = crate::runtime::MemoryRuntime::default()
        .with_state_dir(dir.path())
        .runtime()
        .open_project(&atm_common::ProjectAddress::of_folder(dir.path()))
        .unwrap();
    assert_eq!(
        check_project(&project, false).unwrap(),
        DoctorReport {
            errors: vec![
                "tasks.json is not a task file (expected an object with a 'tasks' list)".into()
            ],
            warnings: Vec::new(),
            count: None,
        }
    );
}

#[test]
fn a_cycle_is_found_among_the_tasks_whose_dependencies_are_a_list() {
    let (errors, warnings) = checked(
        &json!({}),
        &json!([
            task("T-1", &json!({"dependencies": ["T-2"]})),
            task("T-2", &json!({"dependencies": ["T-3"]})),
            task("T-3", &json!({"dependencies": ["T-1"]})),
            task("T-4", &json!({"dependencies": "T-1"}))
        ]),
    );
    assert_eq!(errors, ["dependency cycle: T-1 -> T-2 -> T-3 -> T-1"]);
    assert_eq!(warnings, Vec::<String>::new());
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
            // On another project's task, one no workspace lists: asked of the runtime, and said
            serde_json::from_value::<atm_common::Task>(task(
                "T-3",
                &json!({"dependencies": ["b-id:0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a01"]}),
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
            warnings: vec![
                "T-3: depends on b-id:0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a01, another project's task that can't be \
                 found (its project not registered, or the task gone); it counts as not done"
                    .into()
            ],
            count: Some(3),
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
        .open_project(&atm_common::ProjectAddress::of_folder(dir.path()))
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
            // The task folder's README for agents, missing (ATM-972)
            ".agentic-task-manager/README.md is missing: it tells agents to use atm through its skills \
             (atm db migrate writes it)"
                .to_owned(),
            format!(
                "{}: atm doesn't know the keys future.key, stat.dir (a newer atm's, or a typo?) and ignores them",
                shown(&users)
            ),
        ]
    );
    // A config file of the user's that can't be read is said too; a current README isn't
    std::fs::write(&users, "nonsense\n").unwrap();
    atm_db::readme::ensure_readme(&dir.path().join(atm_common::TASK_DIR)).unwrap();
    let warnings = check_project(&project, false).unwrap().warnings;
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(
        warnings[1].ends_with("line 1: not `key = value`"),
        "{warnings:?}"
    );
}
