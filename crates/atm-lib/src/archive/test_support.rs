//! What the archive's tests share: a project on the in-memory store with tasks in both files, at a fixed time.

use atm_common::{Task, TaskId};
use atm_db::MemoryStore;
use serde_json::{Map, Value};

use crate::project::Project;
use crate::runtime::MemoryRuntime;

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
        .map(|t| serde_json::from_value::<Task>(t.clone()).expect("a task"))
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
    MemoryRuntime::of(store).at_iso(NOW).open("p1")
}

/// A project with `tasks` on a store that needs no archive (as the sidedb store), at [`NOW`]
pub(super) fn project_needing_no_archive(tasks: &Value) -> Project {
    let store = MemoryStore::new(tasks_of(tasks), Vec::new(), &Map::new())
        .unwrap()
        .with_archive_support(atm_db::ArchiveSupport::NotNeeded("no archive here"));
    MemoryRuntime::of(store).at_iso(NOW).open("p1")
}

/// A project with `tasks` and `archived`, and nothing in its meta
pub(super) fn project(tasks: &Value, archived: &Value) -> Project {
    project_with(tasks, archived, &Value::Object(Map::new()))
}

/// These IDs, as the archive reports them
pub(super) fn ids(names: &[&str]) -> Vec<Option<TaskId>> {
    names.iter().map(|n| Some(task_id(n))).collect()
}

/// These IDs, as a command takes them
pub(super) fn task_ids(names: &[&str]) -> Vec<TaskId> {
    names.iter().map(|n| task_id(n)).collect()
}

/// A task's ID, for the tests
pub(super) fn task_id(id: &str) -> TaskId {
    TaskId::parse(id).expect("a task ID")
}

/// The IDs of the tasks in the project's file, or its archive
pub(super) fn working_ids(p: &Project) -> Vec<Option<TaskId>> {
    p.store()
        .list_tasks()
        .unwrap()
        .iter()
        .map(|t| t.id().cloned())
        .collect()
}

pub(super) fn archived_ids(p: &Project) -> Vec<Option<TaskId>> {
    p.store()
        .list_archived()
        .unwrap()
        .iter()
        .map(|t| t.id().cloned())
        .collect()
}

/// The project's `meta` as stored now
pub(super) fn meta(p: &Project) -> Value {
    serde_json::to_value(p.store().record().unwrap()).unwrap()["meta"].clone()
}
