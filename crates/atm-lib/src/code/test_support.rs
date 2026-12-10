//! What the code module's tests share (ATM-918): a project on the in-memory store at a fixed time. Their repository is
//! atm-vcs's `FakeRepository`.

use atm_common::Task;
use atm_db::MemoryStore;
use serde_json::{Map, Value, json};

use crate::project::Project;
use crate::runtime::MemoryRuntime;
use crate::schemes::MemoryProject;

/// The tests' now: 2026-05-01T08:00:00Z
pub(super) const NOW: &str = "2026-05-01T08:00:00Z";

/// A project with `tasks` and `archived` (JSON lists), its `meta` and `claims`, worked on by `actor` at [`NOW`].
#[allow(clippy::needless_pass_by_value)] // reason: the tests build the values inline, with json!
pub(super) fn project(
    meta: Value,
    tasks: Value,
    archived: Value,
    claims: Value,
    actor: &str,
) -> Project {
    let list = |v: &Value| -> Vec<Task> {
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| Task::from_value(t.clone()))
            .collect()
    };
    let store = MemoryStore::new(
        list(&tasks),
        list(&archived),
        meta.as_object().unwrap_or(&Map::new()),
    )
    .unwrap()
    .with_claims(json!({ "claims": claims }).as_object().unwrap());
    MemoryRuntime::of(MemoryProject::new(store))
        .at_iso(NOW)
        .open("p1")
        .with_actor(Some(actor.into()))
}

/// Task `id` as the project's task file has it now.
pub(super) fn stored(project: &Project, id: &str) -> Value {
    project.store().get_task(id).unwrap().unwrap().to_value()
}
