//! What the components' tests share: a project on the in-memory store with tasks in both files.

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

/// A project with `tasks`, `archived` and `meta`
pub(super) fn project(tasks: &Value, archived: &Value, meta: &Value) -> Project {
    let store = MemoryStore::new(
        tasks_of(tasks),
        tasks_of(archived),
        meta.as_object().unwrap_or(&Map::new()),
    )
    .unwrap();
    MemoryRuntime::of(store).open("p1")
}

/// The project's task document as stored now: `{meta, tasks}`
pub(super) fn document(p: &Project) -> Value {
    serde_json::to_value(p.store().record().unwrap()).unwrap()
}

/// Archived task `id` as stored now
pub(super) fn archived(p: &Project, id: &str) -> Value {
    json!(p.store().get_archived_task(&task_id(id)).unwrap().unwrap())
}

/// The component ID `id`
pub(super) fn cid(id: &str) -> ComponentId {
    ComponentId::parse(id).unwrap()
}

/// The label `label`
pub(super) fn label(label: &str) -> Label {
    Label::parse(label).unwrap()
}

/// The task ID `id`
pub(super) fn task_id(id: &str) -> TaskId {
    TaskId::parse(id).unwrap()
}
