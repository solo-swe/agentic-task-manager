use atm_common::{Instant, Person, StatusId, Task, TaskId};
use atm_db::MemoryStore;
use atm_vcs::fake::FakeRepository;
use serde_json::{Map, Value, json};

use crate::project::Project;
use crate::runtime::MemoryRuntime;

pub(super) const NOW: Instant = Instant::from_unix_seconds(1_777_622_400);

pub(super) fn from_now(seconds: i64) -> Instant {
    Instant::from_unix_seconds(NOW.unix_seconds() + seconds)
}

#[test]
fn the_tests_now_is_the_one_written() {
    assert_eq!(NOW.to_string(), "2026-05-01T08:00:00Z");
}

fn tasks_of(tasks: &Value) -> Vec<Task> {
    tasks
        .as_array()
        .expect("a list of tasks")
        .iter()
        .map(|t| serde_json::from_value::<Task>(t.clone()).expect("a task"))
        .collect()
}

pub(super) fn project_with(
    tasks: &Value,
    archived: &Value,
    meta: &Value,
    records: &Value,
    actor: &str,
    branch: &str,
) -> Project {
    let mut store_records =
        json!({"claims": {}, "completed": {}, "waiting": {}, "resolved": {}, "hints": {}});
    for (key, value) in records.as_object().into_iter().flatten() {
        store_records[key] = value.clone();
    }
    let store = MemoryStore::new(
        tasks_of(tasks),
        tasks_of(archived),
        meta.as_object().unwrap_or(&Map::new()),
    )
    .unwrap()
    .with_here(&format!("/wt/{branch}"), branch);
    MemoryRuntime::of(store)
        .with_claims("p1", store_records.as_object().unwrap())
        .at(NOW)
        .open("p1")
        .with_actor(Some(actor.into()))
}

pub(super) fn project_read_by_name(
    tasks: &Value,
    archived: &Value,
    actor: &str,
    claims: &Value,
) -> Project {
    let records =
        json!({"claims": claims, "completed": {}, "waiting": {}, "resolved": {}, "hints": {}});
    let store = MemoryStore::new(tasks_of(tasks), tasks_of(archived), &Map::new())
        .unwrap()
        .with_here("/wt/main", "main")
        .with_archive_support(atm_db::ArchiveSupport::NotNeeded("kept as items"));
    MemoryRuntime::of(store)
        .with_claims("p1", records.as_object().unwrap())
        .at(NOW)
        .open("p1")
        .with_actor(Some(actor.into()))
}

pub(super) fn project_needing_no_archive(tasks: &Value, meta: &Value, actor: &str) -> Project {
    let store = MemoryStore::new(tasks_of(tasks), Vec::new(), meta.as_object().unwrap())
        .unwrap()
        .with_archive_support(atm_db::ArchiveSupport::NotNeeded("none"));
    MemoryRuntime::of(store)
        .at(NOW)
        .open("p1")
        .with_actor(Some(actor.into()))
}

pub(super) fn project(tasks: &Value, actor: &str) -> Project {
    project_with(tasks, &json!([]), &json!({}), &json!({}), actor, "main")
}

pub(super) fn project_of_user(tasks: &Value, actor: &str, user: Option<Person>) -> Project {
    let records =
        json!({"claims": {}, "completed": {}, "waiting": {}, "resolved": {}, "hints": {}});
    let store = MemoryStore::new(tasks_of(tasks), Vec::new(), &Map::new())
        .unwrap()
        .with_here("/wt/main", "main");
    let mut repository = FakeRepository::default();
    repository.user = user;
    MemoryRuntime::of(store)
        .with_claims("p1", records.as_object().unwrap())
        .with_vcs("p1", repository.handle())
        .at(NOW)
        .open("p1")
        .with_actor(Some(actor.into()))
}

pub(super) fn project_in(tasks: &Value, actor: &str, branch: &str, claims: &Value) -> Project {
    project_with(
        tasks,
        &json!([]),
        &json!({}),
        &json!({ "claims": claims }),
        actor,
        branch,
    )
}

pub(super) fn held(task_id: &str, agent: &str, branch: &str, until: i64) -> Value {
    json!({
        "task": task_id, "agent": agent, "branch": branch, "worktree": format!("/wt/{branch}"),
        "claimed_at": from_now(-60), "lease_expires_at": from_now(until)
    })
}

pub(super) fn records(p: &Project, section: &str) -> Map<String, Value> {
    json!(p.local_record().read())
        .get(section)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

pub(super) fn field(p: &Project, id: &str, key: &str) -> Value {
    p.store()
        .get_task(&tid(id))
        .unwrap()
        .map_or(Value::Null, |t| json!(t)[key].clone())
}

pub(super) fn tid(id: &str) -> TaskId {
    TaskId::parse(id).expect("a task ID")
}

pub(super) fn sid(id: &str) -> StatusId {
    StatusId::parse(id).expect("a status ID")
}
