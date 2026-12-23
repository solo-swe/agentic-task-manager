//! The values the store couldn't read, named by record, each an error: the settings, sprints, releases and
//! components, the task list, a task, the coordination record and this project's workspace entries. An optional field
//! that holds an empty text has no value, and isn't named.

use atm_common::ids::{ComponentId, ReleaseId, SprintId};
use atm_common::project_record::VocabList;
use atm_common::test_dir::TestDir;
use atm_common::{MalformedField, MalformedValue, ProjectAddress, RecordPlace, TASK_DIR, TaskId};

use super::{check, check_workspace_entries, fields_at, of_the_settings, record_name};
use crate::runtime::MemoryRuntime;

/// What doctor says of a field: `record`, the field and what it holds
fn said(record: &str, field: &str, held: &str) -> String {
    format!("{record}: '{field}' holds {held}, which atm can't read and leaves as it is")
}

fn errors_of(check: impl FnOnce(&mut Vec<String>)) -> Vec<String> {
    let mut errors = Vec::new();
    check(&mut errors);
    errors
}

fn value(place: RecordPlace, name: &'static str, held: &str, text: Option<&str>) -> MalformedValue {
    MalformedValue {
        place,
        field: MalformedField::new(name, held.to_string(), text.map(String::from)),
    }
}

fn task(id: &str, at: usize) -> RecordPlace {
    RecordPlace::Task {
        id: Some(TaskId::parse(id).unwrap()),
        at,
    }
}

#[test]
fn each_record_is_named_as_doctor_names_it() {
    let cases = [
        (RecordPlace::Settings, "meta"),
        (RecordPlace::Workflow, "meta.workflow"),
        (
            RecordPlace::Term {
                list: VocabList::Status,
                at: 2,
                id: Some("x".into()),
            },
            "the entry 'x' of meta.statuses",
        ),
        (
            RecordPlace::Term {
                list: VocabList::Type,
                at: 4,
                id: None,
            },
            "entry #4 of meta.types",
        ),
        (
            RecordPlace::Sprint(SprintId::parse("S1").unwrap()),
            "the sprint 'S1'",
        ),
        (
            RecordPlace::Release(ReleaseId::parse("1.0").unwrap()),
            "the release '1.0'",
        ),
        (
            RecordPlace::Component(ComponentId::parse("api").unwrap()),
            "the component 'api'",
        ),
        (RecordPlace::TaskList, "the task file"),
        (task("T-1", 1), "T-1"),
        (RecordPlace::Task { id: None, at: 3 }, "task #3"),
        (
            RecordPlace::ArchivedTask {
                id: Some(TaskId::parse("T-9").unwrap()),
                at: 1,
            },
            "T-9 in the archive",
        ),
        (
            RecordPlace::ArchivedTask { id: None, at: 2 },
            "task #2 in the archive",
        ),
        (
            RecordPlace::Coordination {
                section: "claims",
                task: "T-1".into(),
            },
            "the coordination record's claim on T-1",
        ),
        (
            RecordPlace::Coordination {
                section: "completed",
                task: "T-2".into(),
            },
            "the coordination record's completion of T-2",
        ),
        (
            RecordPlace::Coordination {
                section: "waiting",
                task: "T-3".into(),
            },
            "the coordination record's wait of T-3",
        ),
        (
            RecordPlace::Coordination {
                section: "resolved",
                task: "T-4".into(),
            },
            "the coordination record's decision on T-4",
        ),
    ];
    for (place, name) in cases {
        assert_eq!(record_name(&place), name);
    }
}

/// Each at the places asked for; an empty text isn't named, but in the task list, where it is no task
#[test]
fn the_values_at_the_places_asked_for_are_named_but_an_empty_text() {
    let values = [
        value(RecordPlace::Settings, "review", "5", None),
        value(RecordPlace::Settings, "key", "''", Some("")),
        value(RecordPlace::TaskList, "tasks", "''", Some("")),
        value(task("T-1", 1), "number", "'7'", Some("7")),
    ];
    assert_eq!(
        errors_of(|errors| check(&values, of_the_settings, errors)),
        [
            said("meta", "review", "5"),
            said("the task file", "tasks", "''")
        ]
    );
    assert_eq!(
        errors_of(|errors| check(&values, |at| *at == task("T-1", 1), errors)),
        [said("T-1", "number", "'7'")]
    );
    assert_eq!(fields_at(&values, &task("T-1", 1)).len(), 1);
    assert_eq!(fields_at(&values, &task("T-2", 2)), []);
}

#[test]
fn the_settings_records_are_all_but_the_tasks_and_the_coordination_record() {
    assert!(of_the_settings(&RecordPlace::Workflow));
    assert!(of_the_settings(&RecordPlace::TaskList));
    assert!(!of_the_settings(&task("T-1", 1)));
    assert!(!of_the_settings(&RecordPlace::ArchivedTask {
        id: None,
        at: 1
    }));
    assert!(!of_the_settings(&RecordPlace::Coordination {
        section: "claims",
        task: "T-1".into()
    }));
}

#[test]
fn only_the_entries_of_this_project_in_the_workspaces_are_named() {
    let dir = TestDir::new();
    dir.with_file(
        &format!("{TASK_DIR}/tasks.json"),
        r#"{"meta": {}, "tasks": []}"#,
    );
    let here = dir.path().to_str().unwrap();
    let other = dir.path().join("other");
    let listing = |n: usize, path: &str| {
        format!(
            "workspace.projects.{n} = p1\nworkspace.projects.{n}.path = {path}\nworkspace.projects.{n}.added_at = soon\nworkspace.projects.{n}.custom = 1\n"
        )
    };
    let workspace = listing(0, here) + &listing(1, other.to_str().unwrap());
    dir.with_file("state/workspaces/default.conf", workspace);
    let runtime = MemoryRuntime::default()
        .with_state_dir(dir.path())
        .keeping_workspaces_in_state_folder()
        .runtime();
    let project = runtime
        .open_project(&ProjectAddress::of_folder(dir.path()))
        .unwrap();
    assert_eq!(
        errors_of(|errors| check_workspace_entries(&project, errors)),
        [said(
            "the workspace default's entry of this project",
            "added_at",
            "'soon'"
        )]
    );
    // A copy of the project on another working copy's data is found nowhere
    let copy = project.on_store(Box::new(atm_db::MemoryStore::without_data()));
    assert_eq!(
        errors_of(|errors| check_workspace_entries(&copy, errors)),
        Vec::<String>::new()
    );
}
