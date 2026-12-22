//! What the status changes' tests share: a project on the in-memory store at a fixed time, in a worktree of its own
//! sharing the clone's records with the others, and a claim held there.

use atm_common::{Instant, Person, StatusId, Task, TaskId};
use atm_db::MemoryStore;
use atm_vcs::fake::FakeRepository;
use serde_json::{Map, Value, json};

use crate::project::Project;
use crate::runtime::MemoryRuntime;

/// The changes' now, in these tests: 2026-05-01T08:00:00Z
pub(super) const NOW: Instant = Instant::from_unix_seconds(1_777_622_400);

/// `seconds` from [`NOW`] (before it, when negative)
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

/// A project with `tasks`, `archived` and `meta`, in the worktree `/wt/<branch>` on `branch`, whose clone's records
/// (claims, completed, waiting, resolved, hints) are `records` over empty ones, worked on by `actor` at [`NOW`].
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

/// A project with `tasks` and `meta` on a store that needs no archive (as the sidedb store), worked on by `actor`
pub(super) fn project_needing_no_archive(tasks: &Value, meta: &Value, actor: &str) -> Project {
    let store = MemoryStore::new(tasks_of(tasks), Vec::new(), meta.as_object().unwrap())
        .unwrap()
        .with_archive_support(atm_db::ArchiveSupport::NotNeeded("none"));
    MemoryRuntime::of(store)
        .at(NOW)
        .open("p1")
        .with_actor(Some(actor.into()))
}

/// A project with `tasks` and nothing else, worked on by `actor` in the main worktree
pub(super) fn project(tasks: &Value, actor: &str) -> Project {
    project_with(tasks, &json!([]), &json!({}), &json!({}), actor, "main")
}

/// A project with `tasks`, worked on by `actor` in a working copy whose version control commits as `user` (none: it
/// has no user)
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

/// A project in the worktree of `branch`, sharing `claims` (the clone's claims) with the others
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

/// A claim on `task_id` by `agent` in the worktree of `branch`, its lease running out `until` seconds from now.
pub(super) fn held(task_id: &str, agent: &str, branch: &str, until: i64) -> Value {
    json!({
        "task": task_id, "agent": agent, "branch": branch, "worktree": format!("/wt/{branch}"),
        "claimed_at": from_now(-60), "lease_expires_at": from_now(until)
    })
}

/// One of the clone's records (`claims`, `completed`, `waiting`, `resolved`, `hints`) as the project's local record has
/// it
pub(super) fn records(p: &Project, section: &str) -> Map<String, Value> {
    json!(p.local_record().read())
        .get(section)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// Task `id`'s field `key` as the project's task file has it
pub(super) fn field(p: &Project, id: &str, key: &str) -> Value {
    p.store()
        .get_task(&tid(id))
        .unwrap()
        .map_or(Value::Null, |t| json!(t)[key].clone())
}

/// A task's ID, as the commands take it
pub(super) fn tid(id: &str) -> TaskId {
    TaskId::parse(id).expect("a task ID")
}

/// A status's ID
pub(super) fn sid(id: &str) -> StatusId {
    StatusId::parse(id).expect("a status ID")
}
