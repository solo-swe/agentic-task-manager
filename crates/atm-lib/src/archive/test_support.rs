//! What the archive's tests share: a project on the in-memory store with tasks in both files, at a fixed time.

use std::sync::Arc;

use atm_common::{FixedClock, Task};
use atm_db::MemoryStore;
use serde_json::{Map, Value};

use super::ArchivedId;
use crate::project::Project;

/// The tests' now: 2026-05-01T08:00:00Z, so the default 14 days kept reach back to 2026-04-17
pub(super) const NOW: &str = "2026-05-01T08:00:00Z";

/// Finished long before [`NOW`]
pub(super) const OLD: &str = "2020-01-01T00:00:00Z";

/// Finished the day before [`NOW`]: within any days kept
pub(super) const RECENT: &str = "2026-04-30T00:00:00Z";

fn tasks_of(tasks: &Value) -> Vec<Task> {
    tasks
        .as_array()
        .expect("a list of tasks")
        .iter()
        .map(|t| Task::from_value(t.clone()).expect("a task"))
        .collect()
}

/// A project with `tasks`, `archived` and `meta`, at [`NOW`]
pub(super) fn project_with(tasks: &Value, archived: &Value, meta: &Value) -> Project {
    let store = MemoryStore::new(
        tasks_of(tasks),
        tasks_of(archived),
        meta.as_object().unwrap_or(&Map::new()),
    )
    .unwrap();
    Project::new(Box::new(store)).with_clock(Arc::new(FixedClock::at_iso(NOW)))
}

/// A project with `tasks` and `archived`, and nothing in its meta
pub(super) fn project(tasks: &Value, archived: &Value) -> Project {
    project_with(tasks, archived, &Value::Object(Map::new()))
}

/// These IDs, as the archive reports them
pub(super) fn ids(names: &[&str]) -> Vec<ArchivedId> {
    names.iter().map(|n| Some((*n).to_string())).collect()
}

/// The IDs of the tasks in the project's file, or its archive
pub(super) fn working_ids(p: &Project) -> Vec<ArchivedId> {
    p.store()
        .list_tasks()
        .unwrap()
        .iter()
        .map(|t| t.id().map(String::from))
        .collect()
}

pub(super) fn archived_ids(p: &Project) -> Vec<ArchivedId> {
    p.store()
        .list_archived()
        .unwrap()
        .iter()
        .map(|t| t.id().map(String::from))
        .collect()
}

/// The project's `meta` as stored now
pub(super) fn meta(p: &Project) -> Value {
    p.store()
        .document()
        .unwrap()
        .stored_meta()
        .cloned()
        .unwrap_or(Value::Null)
}
