//! What the settings' tests share: a project on the in-memory store at a fixed time, and its `meta` as stored.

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
        .map(|t| Task::from_value(t.clone()).expect("a task"))
        .collect()
}

/// A project with `tasks`, `archived` and `meta`, at 2026-05-01T08:00:00Z
pub(super) fn project_with(tasks: &Value, archived: &Value, meta: &Value) -> Project {
    let store = MemoryStore::new(
        tasks_of(tasks),
        tasks_of(archived),
        meta.as_object().unwrap_or(&Map::new()),
    )
    .unwrap();
    in_time(store)
}

/// A project whose store holds no task data yet, as before `atm db init`
pub(super) fn without_data() -> Project {
    in_time(MemoryStore::without_data())
}

/// The project of `store`, opened in an atm in memory at 2026-05-01T08:00:00Z
fn in_time(store: MemoryStore) -> Project {
    MemoryRuntime::of(MemoryProject::new(store))
        .at_iso("2026-05-01T08:00:00Z")
        .open("p1")
}

/// The project's `meta` as stored now
pub(super) fn meta(p: &Project) -> Value {
    p.store().record().unwrap().to_value()["meta"].clone()
}
