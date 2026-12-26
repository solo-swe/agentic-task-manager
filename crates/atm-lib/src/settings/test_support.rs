use atm_common::Task;
use atm_db::MemoryStore;
use serde_json::{Map, Value};

use crate::project::Project;
use crate::runtime::MemoryRuntime;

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
    in_time(store)
}

pub(super) fn shared_only(meta: &Value) -> Project {
    let store = MemoryStore::new(
        Vec::new(),
        Vec::new(),
        meta.as_object().unwrap_or(&Map::new()),
    )
    .unwrap()
    .with_task_branches(atm_db::TaskBranchSupport::SharedOnly(
        "its tasks are kept with the work",
    ));
    in_time(store)
}

pub(super) fn fixed_status_ids(meta: &Value) -> Project {
    let store = MemoryStore::new(
        Vec::new(),
        Vec::new(),
        meta.as_object().unwrap_or(&Map::new()),
    )
    .unwrap()
    .with_status_ids(atm_db::StatusIdSupport::Fixed("each task holds it"));
    in_time(store)
}

pub(super) fn without_data() -> Project {
    in_time(MemoryStore::without_data())
}

fn in_time(store: MemoryStore) -> Project {
    MemoryRuntime::of(store)
        .at_iso("2026-05-01T08:00:00Z")
        .open("p1")
}

pub(super) fn meta(p: &Project) -> Value {
    serde_json::to_value(crate::test_reads::whole_record(p)).unwrap()["meta"].clone()
}
