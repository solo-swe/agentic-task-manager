use atm_common::{ComponentId, Label, Task, TaskId};
use atm_db::MemoryStore;
use serde_json::{Map, Value, json};

use crate::project::Project;
use crate::runtime::MemoryRuntime;

fn tasks_of(tasks: &Value) -> Vec<Task> {
    tasks
        .as_array()
        .expect("a list of tasks")
        .iter()
        .map(|t| serde_json::from_value(t.clone()).expect("a task"))
        .collect()
}

pub(super) fn project(tasks: &Value, archived: &Value, meta: &Value) -> Project {
    let store = MemoryStore::new(
        tasks_of(tasks),
        tasks_of(archived),
        meta.as_object().unwrap_or(&Map::new()),
    )
    .unwrap();
    MemoryRuntime::of(store).open("p1")
}

pub(super) fn document(p: &Project) -> Value {
    serde_json::to_value(crate::test_reads::whole_record(p)).unwrap()
}

pub(super) fn archived(p: &Project, id: &str) -> Value {
    json!(p.store().get_archived_task(&task_id(id)).unwrap().unwrap())
}

pub(super) fn cid(id: &str) -> ComponentId {
    ComponentId::parse(id).unwrap()
}

pub(super) fn label(label: &str) -> Label {
    Label::parse(label).unwrap()
}

pub(super) fn task_id(id: &str) -> TaskId {
    TaskId::parse(id).unwrap()
}
