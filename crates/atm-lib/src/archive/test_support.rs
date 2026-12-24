use atm_common::{Task, TaskId};
use atm_db::MemoryStore;
use serde_json::{Map, Value};

use crate::project::Project;
use crate::runtime::MemoryRuntime;

pub(super) const NOW: &str = "2026-05-01T08:00:00Z";

pub(super) const OLD: &str = "2020-01-01T00:00:00Z";

pub(super) const RECENT: &str = "2026-04-30T00:00:00Z";

fn tasks_of(tasks: &Value) -> Vec<Task> {
    tasks
        .as_array()
        .expect("a list of tasks")
        .iter()
        .map(|t| serde_json::from_value::<Task>(t.clone()).expect("a task"))
        .collect()
}

pub(super) fn project_with(tasks: &Value, archived: &Value, meta: &Value) -> Project {
    let store = MemoryStore::new(
        tasks_of(tasks),
        tasks_of(archived),
        meta.as_object().unwrap_or(&Map::new()),
    )
    .unwrap();
    MemoryRuntime::of(store).at_iso(NOW).open("p1")
}

pub(super) fn project_needing_no_archive(tasks: &Value) -> Project {
    let store = MemoryStore::new(tasks_of(tasks), Vec::new(), &Map::new())
        .unwrap()
        .with_archive_support(atm_db::ArchiveSupport::NotNeeded("no archive here"));
    MemoryRuntime::of(store).at_iso(NOW).open("p1")
}

pub(super) fn project(tasks: &Value, archived: &Value) -> Project {
    project_with(tasks, archived, &Value::Object(Map::new()))
}

pub(super) fn ids(names: &[&str]) -> Vec<Option<TaskId>> {
    names.iter().map(|n| Some(task_id(n))).collect()
}

pub(super) fn task_ids(names: &[&str]) -> Vec<TaskId> {
    names.iter().map(|n| task_id(n)).collect()
}

pub(super) fn task_id(id: &str) -> TaskId {
    TaskId::parse(id).expect("a task ID")
}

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

pub(super) fn meta(p: &Project) -> Value {
    serde_json::to_value(p.store().record().unwrap()).unwrap()["meta"].clone()
}
