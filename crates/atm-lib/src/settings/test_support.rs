//! What the settings' tests share: a project on the in-memory store at a fixed time, and its `meta` as stored.

use std::sync::Arc;

use atm_common::{FixedClock, Task};
use atm_db::MemoryStore;
use serde_json::{Map, Value};

use crate::project::Project;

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
    in_time(Project::new(Box::new(store)))
}

/// A project whose store holds no task data yet, as before `atm db init`
pub(super) fn without_data() -> Project {
    in_time(Project::new(Box::new(MemoryStore::without_data())))
}

fn in_time(project: Project) -> Project {
    project.with_clock(Arc::new(FixedClock::at_iso("2026-05-01T08:00:00Z")))
}

/// The project's `meta` as stored now
pub(super) fn meta(p: &Project) -> Value {
    p.store().document().unwrap().to_value()["meta"].clone()
}
