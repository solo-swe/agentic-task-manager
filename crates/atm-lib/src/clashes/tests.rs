use atm_common::clash::{ClashField, ClashId, ClashValue, FieldClash};
use atm_common::{Actor, Error, Task, TaskId};
use atm_db::MemoryStore;
use serde_json::{Map, json};

use super::{ClashSettlement, project_clashes, settle};
use crate::runtime::MemoryRuntime;

fn task(id: &str, collection: Option<&str>) -> Task {
    let mut value = json!({"id": id, "name": id, "status": "todo"});
    if let Some(collection) = collection {
        value["collection"] = json!(collection);
    }
    serde_json::from_value(value).expect("a task")
}

fn clash(id: &str, task: &str) -> FieldClash {
    FieldClash {
        id: ClashId::of(id),
        task: TaskId::parse(task).expect("an ID"),
        field: ClashField::of("name"),
        kept: Some(ClashValue::Text("kept".into())),
        sides: Vec::new(),
    }
}

/// A store of a task and an inbox item, each with a clash
fn syncing() -> MemoryStore {
    MemoryStore::new(
        vec![task("T-1", None), task("IN-1", Some("inbox"))],
        Vec::new(),
        &Map::new(),
    )
    .expect("a store")
    .with_clashes(vec![clash("c1", "T-1"), clash("c2", "IN-1")])
}

fn ids(atm: &MemoryRuntime) -> Vec<String> {
    project_clashes(&atm.open("p1"))
        .expect("its clashes")
        .clashes
        .iter()
        .map(|c| c.id.as_str().to_owned())
        .collect()
}

fn settlement(id: &str) -> ClashSettlement {
    ClashSettlement {
        clash: ClashId::of(id),
        value: Some(ClashValue::Text("mine".into())),
    }
}

/// The clashes of both collections are the project's, the tasks' first
#[test]
fn a_projects_clashes_are_its_tasks_and_its_inboxs() {
    let atm = MemoryRuntime::of(syncing());
    assert_eq!(ids(&atm), ["c1", "c2"]);
}

/// A person settles one, which then is listed no more, from another open too; settled again it is the store's
/// conflict
#[test]
fn a_person_settles_a_clash_once() {
    let atm = MemoryRuntime::of(syncing());
    let mut project = atm.open("p1").with_actor(Some(Actor::from("Ada")));
    settle(&mut project, &settlement("c2")).expect("settled");
    assert_eq!(ids(&atm), ["c1"]);
    assert!(matches!(
        settle(&mut project, &settlement("c2")),
        Err(Error::Conflict(_))
    ));
}

/// An agent never settles one: refused, nothing settled
#[test]
fn an_agent_settles_none() {
    let atm = MemoryRuntime::of(syncing());
    let mut project = atm.open("p1").with_actor(Some(Actor::from("claude:a")));
    assert!(matches!(
        settle(&mut project, &settlement("c1")),
        Err(Error::Refused(_))
    ));
    assert_eq!(ids(&atm), ["c1", "c2"]);
}

/// A store that keeps no clashes lists none and settles none
#[test]
fn a_store_without_clashes_lists_and_settles_none() {
    let store =
        MemoryStore::new(vec![task("T-1", None)], Vec::new(), &Map::new()).expect("a store");
    let atm = MemoryRuntime::of(store);
    assert_eq!(ids(&atm), Vec::<String>::new());
    let mut project = atm.open("p1");
    assert!(matches!(
        settle(&mut project, &settlement("c1")),
        Err(Error::NotFound(_))
    ));
}

/// The page's request: the clash and its value, a value left out unsetting the field, an unknown field refused
#[test]
fn a_settlement_reads_the_clash_and_its_value() {
    let read = |body: serde_json::Value| serde_json::from_value::<ClashSettlement>(body);
    assert_eq!(
        read(json!({"clash": "c1", "value": "mine"})).expect("read"),
        settlement("c1")
    );
    assert_eq!(read(json!({"clash": "c1"})).expect("read").value, None);
    assert_eq!(
        read(json!({"clash": "c1", "value": ["a", 1]}))
            .expect("read")
            .value,
        Some(ClashValue::List(vec![
            ClashValue::Text("a".into()),
            ClashValue::Whole(1)
        ]))
    );
    assert!(read(json!({"clash": "c1", "other": 1})).is_err());
}
