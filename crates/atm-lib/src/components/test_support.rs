//! What the components' tests share: a project on the in-memory store with tasks in both files.

use atm_common::Task;
use atm_db::MemoryStore;
use serde_json::{Map, Value};

use crate::project::Project;
use crate::runtime::MemoryRuntime;
use crate::schemes::MemoryProject;

fn tasks_of(tasks: &Value) -> Vec<Task> {
    tasks
        .as_array()
        .expect("a list of tasks")
        .iter()
        .map(|t| atm_common::Task::from_value(t.clone()).expect("a task"))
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
    MemoryRuntime::of(MemoryProject::new(store)).open("p1")
}

/// The project's task document as stored now: `{meta, tasks}`
pub(super) fn document(p: &Project) -> Value {
    p.store().record().unwrap().to_value()
}

/// Archived task `id` as stored now
pub(super) fn archived(p: &Project, id: &str) -> Value {
    p.store().get_archived_task(id).unwrap().unwrap().to_value()
}
