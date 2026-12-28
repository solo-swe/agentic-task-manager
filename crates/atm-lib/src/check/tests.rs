use atm_common::ids::SprintId;
use atm_common::project_record::VocabList;
use atm_common::rules::ForeignDependency;
use atm_common::{ForeignReference, MalformedField, MalformedValue, RecordPlace, TaskId};
use serde_json::{Map, Value, json};

use super::test_support::{record, task, typed_task};
use super::{DoctorReport, check_data, check_project};

fn checked(meta: &Value, tasks: &Value) -> (Vec<String>, Vec<String>) {
    check_data((&record(meta, tasks), &[]), None, false, &[], &no_other)
}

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

fn no_other(_: &ForeignReference) -> Option<ForeignDependency> {
    None
}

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

fn unread(record: &str, field: &str, held: &str) -> String {
    format!("{record}: '{field}' holds {held}, which atm can't read and leaves as it is")
}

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
    assert_eq!(
        report.errors,
        ["the coordination record's decision on T-2: needs a 'command' (a non-empty string)"]
    );
    assert_eq!(report.warnings, Vec::<String>::new());
}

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
    dir.with_file(
        &format!("{}/tasks.json", atm_common::TASK_DIR),
        r#"{"meta": {"statuses": [{"id": "todo", "kind": "todo"}]}, "tasks": []}"#,
    );
    let unread = errors("not JSON");
    assert_eq!(unread.len(), 1, "{unread:?}");
    assert!(
        unread[0].contains("inbox.json"),
        "no task data is read until the inbox can be: {unread:?}"
    );
    assert_eq!(
        errors(r#"{"meta": {"collection": "inbox"}, "tasks": []}"#),
        ["meta.statuses needs at least one status of the kind 'active'"]
    );
}

#[test]
fn what_each_store_finds_wrong_in_its_configuration_is_an_error() {
    let errors = |tasks: &[&str], reviews: &[&str]| {
        let owned = |found: &[&str]| found.iter().map(ToString::to_string).collect();
        let store = atm_db::MemoryStore::new(Vec::new(), Vec::new(), &Map::new())
            .unwrap()
            .with_config_problems(owned(tasks));
        let review_store =
            atm_review::memory::MemoryStore::new().with_config_problems(owned(reviews));
        let project = crate::runtime::MemoryRuntime::of(store)
            .with_reviews(
                "p1",
                std::sync::Arc::new(std::sync::Mutex::new(review_store)),
            )
            .open("p1");
        check_project(&project, false).unwrap().errors
    };
    assert_eq!(errors(&[], &[]), Vec::<String>::new());
    assert_eq!(
        errors(&["store.x: not a number"], &["reviews.x: not a number"]),
        ["store.x: not a number", "reviews.x: not a number"]
    );
}

#[test]
fn what_the_review_stores_own_check_finds_is_doctors_errors_and_warnings() {
    let store = atm_db::MemoryStore::new(Vec::new(), Vec::new(), &Map::new()).unwrap();
    let review_store =
        atm_review::memory::MemoryStore::new().with_health(atm_common::StoreFindings {
            errors: vec!["the reviews, its index: rebuild it".into()],
            warnings: vec!["the reviews, its clashes: 2 to settle".into()],
        });
    let project = crate::runtime::MemoryRuntime::of(store)
        .with_reviews(
            "p1",
            std::sync::Arc::new(std::sync::Mutex::new(review_store)),
        )
        .open("p1");
    let report = check_project(&project, false).unwrap();
    assert_eq!(report.errors, ["the reviews, its index: rebuild it"]);
    assert!(
        report
            .warnings
            .contains(&"the reviews, its clashes: 2 to settle".to_owned()),
        "{:?}",
        report.warnings
    );
}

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
fn a_store_holding_both_collections_checks_its_tasks_and_leaves_the_inbox_alone() {
    let item: atm_common::Task = serde_json::from_value(json!({
        "id": "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a02", "number": 1, "collection": "inbox",
        "name": "an idea", "status": "injected"
    }))
    .unwrap();
    let store = atm_db::MemoryStore::new(
        vec![
            serde_json::from_value::<atm_common::Task>(task("T-1", &json!({}))).unwrap(),
            item,
        ],
        vec![],
        &Map::new(),
    )
    .unwrap();
    let project = crate::runtime::MemoryRuntime::of(store).open("p1");
    assert_eq!(
        check_project(&project, false).unwrap(),
        DoctorReport {
            errors: vec![],
            warnings: vec![],
            count: Some(1),
        }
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
            ".agentic-task-manager/README.md is missing: it tells agents to use atm through its skills \
             (atm db migrate writes it)"
                .to_owned(),
            format!(
                "{}: atm doesn't know the keys future.key, stat.dir (a newer atm's, or a typo?) and ignores them",
                shown(&users)
            ),
        ]
    );
    std::fs::write(&users, "nonsense\n").unwrap();
    atm_db::readme::ensure_readme(&dir.path().join(atm_common::TASK_DIR)).unwrap();
    let warnings = check_project(&project, false).unwrap().warnings;
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(
        warnings[1].ends_with("line 1: not `key = value`"),
        "{warnings:?}"
    );
}
