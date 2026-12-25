use atm_common::Task;
use atm_db::MemoryStore;
use serde_json::{Value, json};

use super::Project;
use crate::runtime::MemoryRuntime;

const ONE: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8001";
const TWO: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8002";
const ELSEWHERE: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8099";
const B_TASK: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8b01";

fn tasks(list: &Value) -> Vec<Task> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|t| serde_json::from_value::<atm_common::Task>(t.clone()).unwrap())
        .collect()
}

fn keyed_project() -> MemoryStore {
    let meta = json!({"id": "a-id", "format": 2, "key": "ATM", "next_number": 3});
    let working =
        json!([{"id": ONE, "number": 1, "aliases": ["ATM-7"], "name": "one", "status": "todo"}]);
    let archived = json!([{"id": TWO, "number": 2, "name": "two", "status": "done"}]);
    MemoryStore::new(tasks(&working), tasks(&archived), meta.as_object().unwrap()).unwrap()
}

fn other(id: &str, key: &str) -> MemoryStore {
    let meta = json!({"id": id, "format": 2, "key": key, "next_number": 2});
    let working = json!([{"id": B_TASK, "number": 1, "name": "b", "status": "in_progress"}]);
    MemoryStore::new(tasks(&working), Vec::new(), meta.as_object().unwrap()).unwrap()
}

fn keyed() -> Project {
    MemoryRuntime::of(keyed_project()).open("p1")
}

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
fn a_store_that_reads_by_index_resolves_every_reference_as_the_whole_record_does() {
    let lazily = MemoryRuntime::of(keyed_project().reading_lazily()).open("p1");
    let whole = keyed();
    for reference in [
        "ATM-1", "atm-1", "~ATM-1", "ATM-7", ONE, "ATM-2", "ATM-9", TWO, "x",
    ] {
        assert_eq!(
            lazily.resolve_task(reference).map_err(|e| e.to_string()),
            whole.resolve_task(reference).map_err(|e| e.to_string()),
            "{reference}"
        );
    }
    let legacy_lazily = MemoryRuntime::of(
        MemoryStore::new(
            tasks(&json!([{"id": "T-1", "name": "one", "status": "todo"}])),
            Vec::new(),
            &serde_json::Map::new(),
        )
        .unwrap()
        .reading_lazily(),
    )
    .open("p1");
    assert_eq!(legacy_lazily.resolve_task("T-1").unwrap(), "T-1");
    assert!(legacy_lazily.resolve_task("not an id!").is_err());
}

#[test]
fn before_task_keys_a_reference_is_the_id_as_it_is() {
    assert_eq!(legacy().resolve_task("T-9").unwrap(), "T-9");
    assert_eq!(legacy().resolve_task("~T-1").unwrap(), "T-1");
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
    assert_eq!(shown(legacy().resolve_dependency("T-9").unwrap()), "T-9");
    assert!(legacy().resolve_dependency("T 9").is_err());
}

#[test]
fn a_dependency_no_registered_project_has_is_refused() {
    let project = keyed();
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
    assert!(project.resolve_dependency("LFB-9").is_err());
    assert!(
        project
            .resolve_dependency(&format!("b-id:{ELSEWHERE}"))
            .is_err()
    );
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
