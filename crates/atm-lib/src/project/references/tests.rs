//! How a project's tasks are named, on the in-memory store: references resolved in a keys-format file and one from
//! before task keys, a working task told from an archived one, dependencies (another project's among those the
//! workspaces of its atm in memory list), and the key a task is handed on by.

use atm_common::Task;
use atm_db::MemoryStore;
use serde_json::{Value, json};

use super::Project;
use crate::runtime::MemoryRuntime;

const ONE: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8001";
const TWO: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8002";
/// A task of no project here
const ELSEWHERE: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8099";
/// Project B's one task, LFB-1
const B_TASK: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8b01";

fn tasks(list: &Value) -> Vec<Task> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|t| serde_json::from_value::<atm_common::Task>(t.clone()).unwrap())
        .collect()
}

/// The task data of a project: ATM-1 working (alias ATM-7), ATM-2 archived
fn keyed_project() -> MemoryStore {
    let meta = json!({"id": "a-id", "format": 2, "key": "ATM", "next_number": 3});
    let working =
        json!([{"id": ONE, "number": 1, "aliases": ["ATM-7"], "name": "one", "status": "todo"}]);
    let archived = json!([{"id": TWO, "number": 2, "name": "two", "status": "done"}]);
    MemoryStore::new(tasks(&working), tasks(&archived), meta.as_object().unwrap()).unwrap()
}

/// The task data of another project, `meta.id` `id`, keyed `key`, whose one task LFB-1 ([`B_TASK`]) is in progress
fn other(id: &str, key: &str) -> MemoryStore {
    let meta = json!({"id": id, "format": 2, "key": key, "next_number": 2});
    let working = json!([{"id": B_TASK, "number": 1, "name": "b", "status": "in_progress"}]);
    MemoryStore::new(tasks(&working), Vec::new(), meta.as_object().unwrap()).unwrap()
}

/// [`keyed_project`], the only project its atm lists
fn keyed() -> Project {
    MemoryRuntime::of(keyed_project()).open("p1")
}

/// T-1 working, T-2 archived, before task keys
fn legacy() -> Project {
    let working = json!([{"id": "T-1", "name": "one", "status": "todo"}]);
    let archived = json!([{"id": "T-2", "name": "two", "status": "done"}]);
    MemoryRuntime::of(
        MemoryStore::new(tasks(&working), tasks(&archived), &serde_json::Map::new()).unwrap(),
    )
    .open("p1")
}

#[test]
fn a_key_an_alias_a_uuid_or_an_old_draft_mark_resolve_to_the_stored_id() {
    let project = keyed();
    for reference in ["ATM-1", "atm-1", "~ATM-1", "ATM-7", ONE] {
        assert_eq!(project.resolve_task(reference).unwrap(), ONE, "{reference}");
    }
    assert_eq!(project.resolve_task("ATM-2").unwrap(), TWO, "archived too");
    assert!(project.resolve_task("ATM-9").is_err());
    assert_eq!(
        project
            .resolve_tasks(&["ATM-1".into(), "ATM-2".into()])
            .unwrap(),
        [ONE, TWO]
    );
    assert!(
        project
            .resolve_tasks(&["ATM-1".into(), "ATM-9".into()])
            .is_err()
    );
}

#[test]
fn before_task_keys_a_reference_is_the_id_as_it_is() {
    assert_eq!(legacy().resolve_task("T-9").unwrap(), "T-9");
    assert_eq!(legacy().resolve_task("~T-1").unwrap(), "T-1");
    // One no task's ID can be names none
    let error = legacy().resolve_task("a b").unwrap_err();
    assert!(matches!(error, atm_common::Error::NotFound(_)), "{error}");
    assert_eq!(error.to_string(), "no task a b");
}

#[test]
fn a_working_task_is_told_from_an_archived_one_and_one_there_isnt() {
    for (project, working, archived) in [(keyed(), "ATM-1", "ATM-2"), (legacy(), "T-1", "T-2")] {
        assert!(project.working_task(working).is_ok(), "{working}");
        let refused = project.working_task(archived).unwrap_err().to_string();
        assert!(refused.contains("archived"), "{refused}");
    }
    let missing = legacy().working_task("T-9").unwrap_err().to_string();
    assert!(!missing.contains("archived"), "{missing}");
}

#[test]
fn a_dependency_here_resolves_as_a_task_does() {
    let shown = |r: atm_common::TaskReference| r.to_string();
    assert_eq!(shown(keyed().resolve_dependency(" ATM-1 ").unwrap()), ONE);
    assert_eq!(
        keyed()
            .resolve_dependencies(&["ATM-7".into(), "ATM-2".into()])
            .unwrap()
            .into_iter()
            .map(shown)
            .collect::<Vec<_>>(),
        [ONE, TWO]
    );
    // Before task keys an unknown one is the ID, as for a task
    assert_eq!(shown(legacy().resolve_dependency("T-9").unwrap()), "T-9");
    // One that can't be an ID: refused, as for a task, no other project asked
    assert!(legacy().resolve_dependency("T 9").is_err());
}

#[test]
fn a_dependency_no_registered_project_has_is_refused() {
    let project = keyed();
    // Another project's task by its reference, its UUID, or a key with another prefix: none registered
    let reference = format!("other:{ELSEWHERE}");
    assert_eq!(
        project
            .resolve_dependency(&reference)
            .unwrap_err()
            .to_string(),
        format!("no task {reference} among your registered projects")
    );
    assert!(project.resolve_dependency(ELSEWHERE).is_err());
    assert!(project.resolve_dependency("LFB-1").is_err());
    assert!(project.resolve_dependency("ATM-9").is_err());
}

/// ADR-007 §5, §7: another project its atm's workspaces list, found by its reference, the task's UUID alone, or its key
/// there; its own key stays its own task; a key two other projects share is refused, naming why
#[test]
fn a_dependency_in_another_listed_project_is_stored_as_its_reference() {
    let fixture = MemoryRuntime::of(keyed_project()).listing("work", "p2", other("b-id", "LFB"));
    let project = fixture.open("p1");
    let reference = format!("b-id:{B_TASK}");
    for given in [reference.as_str(), B_TASK, "LFB-1", "lfb-1", " LFB-1 "] {
        assert_eq!(
            project.resolve_dependency(given).unwrap().to_string(),
            reference,
            "{given}"
        );
    }
    assert_eq!(
        project.resolve_dependency("ATM-1").unwrap().to_string(),
        ONE
    );
    // Not a task there, or not a project there
    assert!(project.resolve_dependency("LFB-9").is_err());
    assert!(
        project
            .resolve_dependency(&format!("b-id:{ELSEWHERE}"))
            .is_err()
    );
    // Two other projects keyed LFB: its key is ambiguous, its reference isn't
    let fixture = fixture.listing("work", "p3", other("c-id", "lfb"));
    let project = fixture.open("p1");
    let ambiguous = project.resolve_dependency("LFB-1").unwrap_err().to_string();
    assert!(
        ambiguous.contains("2 projects use the key LFB"),
        "{ambiguous}"
    );
    assert_eq!(
        project.resolve_dependency(&reference).unwrap().to_string(),
        reference
    );
}

/// ATM-991: a text's task UUIDs as people read them: each one shown by its key (a working task's, an archived one's,
/// several in one line, one at either end), a UUID of no task here kept, and a text without one, or with only part of
/// one, unchanged; before task keys there is nothing to label
#[test]
fn a_text_shows_its_tasks_by_their_keys() {
    let project = keyed();
    for (text, shown) in [
        (
            format!("{ONE} waits on {TWO}."),
            "ATM-1 waits on ATM-2.".to_string(),
        ),
        (ONE.to_string(), "ATM-1".to_string()),
        (format!("now ready: {TWO}"), "now ready: ATM-2".to_string()),
        (format!("{ONE},{ONE}"), "ATM-1,ATM-1".to_string()),
        (
            format!("{ELSEWHERE} and {ONE}"),
            format!("{ELSEWHERE} and ATM-1"),
        ),
        ("no task here".to_string(), "no task here".to_string()),
        (ONE[..30].to_string(), ONE[..30].to_string()),
        (String::new(), String::new()),
        (format!("– {ONE} –"), "– ATM-1 –".to_string()),
    ] {
        assert_eq!(project.labeled(&text), shown, "{text}");
    }
    assert_eq!(legacy().labeled("T-1 waits on T-2"), "T-1 waits on T-2");
}

#[test]
fn a_task_is_handed_on_by_its_key_or_before_task_keys_its_id() {
    let project = keyed();
    let id = |text: &str| atm_common::TaskId::parse(text).unwrap();
    let task = project.store().get_task(&id(ONE)).unwrap().unwrap().clone();
    assert_eq!(
        (project.task_key(&task), project.task_label(&task)),
        ("ATM-1".into(), "ATM-1".into())
    );
    let project = legacy();
    let task = project
        .store()
        .get_task(&id("T-1"))
        .unwrap()
        .unwrap()
        .clone();
    assert_eq!(project.task_label(&task), "T-1");
    assert_eq!(
        project.task_key(&atm_common::Task::new()),
        "",
        "a task without an ID"
    );
}
