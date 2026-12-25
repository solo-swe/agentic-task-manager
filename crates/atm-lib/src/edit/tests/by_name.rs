use atm_common::{TaskId, TaskReference};
use atm_db::MemoryStore;
use serde_json::{Value, json};

use super::{edit_of, entry, fields, list};
use crate::edit::{add_new_tasks, edit_existing_task};
use crate::project::Project;
use crate::runtime::MemoryRuntime;

const ONE: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8001";
const TWO: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8002";
const THREE: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8003";
const NINE: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8009";

fn keyed(tasks: Value, next: u64) -> Project {
    let meta = json!({"format": 2, "key": "ATM", "next_number": next});
    MemoryRuntime::of(
        MemoryStore::new(list(tasks), Vec::new(), &fields(meta))
            .unwrap()
            .reading_lazily(),
    )
    .open("p1")
    .with_actor(Some("claude:a".into()))
}

fn id(text: &str) -> TaskId {
    TaskId::parse(text).unwrap()
}

fn chain() -> Value {
    json!([
        {"id": ONE, "number": 1, "name": "one", "status": "todo", "dependencies": [TWO]},
        {"id": TWO, "number": 2, "name": "two", "status": "todo", "dependencies": [THREE]},
        {"id": THREE, "number": 3, "name": "three", "status": "todo"},
        {"id": NINE, "number": 9, "name": "nine", "status": "done"}
    ])
}

#[test]
fn new_tasks_on_a_store_read_by_name_take_the_numbers_after_the_highest_and_name_tasks_by_key() {
    let mut p = keyed(chain(), 4);
    let added = add_new_tasks(
        &mut p,
        &[
            entry(json!({"name": "a", "type": "feature", "dependencies": ["ATM-3"]})),
            entry(json!({"id": "new-1", "name": "b", "type": "feature"})),
            entry(json!({"name": "c", "type": "feature", "dependencies": ["new-1", "ATM-9"]})),
        ],
    )
    .unwrap();
    let numbers: Vec<Option<u64>> = added.tasks.iter().map(atm_common::Task::number).collect();
    assert_eq!(numbers, [Some(10), Some(11), Some(12)]);
    assert_eq!(
        added.tasks[0].dependencies().cloned().collect::<Vec<_>>(),
        [TaskReference::Task(id(THREE))]
    );
    assert_eq!(p.store().record().unwrap().next_number(), Some(13));
    assert_eq!(p.store().list_tasks().unwrap().len(), 7);
    let again = add_new_tasks(&mut p, &[entry(json!({"name": "d", "type": "feature"}))]).unwrap();
    assert_eq!(again.tasks[0].number(), Some(13));
}

#[test]
fn a_new_task_naming_one_there_isnt_is_refused_and_nothing_is_written() {
    let mut p = keyed(chain(), 4);
    let error = add_new_tasks(
        &mut p,
        &[entry(
            json!({"name": "a", "type": "feature", "dependencies": ["ATM-77"]}),
        )],
    )
    .unwrap_err();
    assert!(error.to_string().contains("which doesn't exist"), "{error}");
    assert_eq!(p.store().list_tasks().unwrap().len(), 4);
    assert_eq!(p.store().record().unwrap().next_number(), Some(4));
}

#[test]
fn an_edit_on_a_store_read_by_name_sees_a_cycle_through_tasks_it_didnt_name() {
    let mut p = keyed(chain(), 10);
    let error = edit_existing_task(
        &mut p,
        &id(THREE),
        &edit_of(|e| e.add_dependencies = vec![TaskReference::Task(id(ONE))]),
    )
    .unwrap_err();
    assert!(error.to_string().contains("would make a cycle"), "{error}");
    let edited = edit_existing_task(
        &mut p,
        &id(THREE),
        &edit_of(|e| e.add_dependencies = vec![TaskReference::Task(id(NINE))]),
    )
    .unwrap();
    assert_eq!(edited.changed, ["dependencies"]);
    let stored = p.store().get_task(&id(THREE)).unwrap().unwrap().clone();
    assert_eq!(
        stored.dependencies().cloned().collect::<Vec<_>>(),
        [TaskReference::Task(id(NINE))]
    );
}
