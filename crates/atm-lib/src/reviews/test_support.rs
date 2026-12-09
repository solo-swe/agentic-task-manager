//! What the review orchestration's tests share: a project on the in-memory task store and an in-memory review store,
//! at a fixed time, its actor switched as people and agents take turns.

use std::sync::{Arc, Mutex};

use atm_common::{FixedClock, Task};
use atm_review::memory::MemoryStore as Reviews;
use serde_json::{Value, json};

use super::{
    Actor, NewReview, NewRound, Patch, Review, ReviewRef, ReviewStore, RoundKind, Status, store,
};
use crate::project::{GivenReviews, Project};

/// The tests' now: 2026-05-01T08:00:00Z
pub(crate) const NOW: &str = "2026-05-01T08:00:00Z";

/// A lease that hasn't run out at [`NOW`]
pub(crate) const LATER: &str = "2026-05-01T12:00:00Z";

/// The agent whose work is reviewed, and the person reviewing it
pub(crate) const AGENT: &str = "claude:1";
pub(crate) const HAKAN: &str = "Hakan";

/// A task in progress, started by [`AGENT`]
pub(crate) fn in_progress(id: &str) -> Value {
    json!({"id": id, "name": id, "type": "feature", "status": "in_progress", "started_by": AGENT})
}

/// A task in `status`, started by no one
pub(crate) fn with_status(id: &str, status: &str) -> Value {
    json!({"id": id, "name": id, "type": "feature", "status": status})
}

/// A claim on `task` by `agent`, its lease running out at `until`
pub(crate) fn claim(task: &str, agent: &str, until: &str) -> Value {
    json!({"task": task, "agent": agent, "claimed_at": NOW, "lease_expires_at": until})
}

/// A project of `tasks` (reviewed `blocker`), its claims `claims` (by task ID), worked on by `actor` at `clock`'s time,
/// keeping its reviews in memory
pub(crate) fn project_at(
    tasks: &Value,
    claims: &Value,
    actor: &str,
    clock: &Arc<FixedClock>,
) -> Project {
    let list: Vec<Task> = tasks
        .as_array()
        .unwrap()
        .iter()
        .map(|t| atm_common::Task::from_value(t.clone()).unwrap())
        .collect();
    let meta = json!({"project": "Reviews", "review": "blocker"});
    let store = atm_db::MemoryStore::new(list, Vec::new(), meta.as_object().unwrap())
        .unwrap()
        .with_claims(json!({"claims": claims}).as_object().unwrap().clone());
    let reviews: GivenReviews = Arc::new(Mutex::new(Reviews::new().with_clock(clock.clone())));
    Project::new(Box::new(store))
        .with_actor(Some(actor.into()))
        .with_clock(clock.clone())
        .with_reviews(reviews)
}

/// [`project_at`] at [`NOW`], with no claims
pub(crate) fn project(tasks: &Value, actor: &str) -> Project {
    project_at(tasks, &json!({}), actor, &Arc::new(FixedClock::at_iso(NOW)))
}

/// The same project, worked on by `actor` now
pub(crate) fn as_actor(project: Project, actor: &str) -> Project {
    project.with_actor(Some(actor.into()))
}

/// Task `id` as stored now
pub(crate) fn task(project: &Project, id: &str) -> Value {
    project.store().get_task(id).unwrap().unwrap().to_value()
}

/// Task `id`'s notes' texts, in order
pub(crate) fn notes(project: &Project, id: &str) -> Vec<String> {
    task(project, id)["notes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| n["text"].as_str().map(String::from))
        .collect()
}

/// Review `reference` as stored now
pub(crate) fn review(project: &Project, reference: &str) -> Review {
    store(project)
        .unwrap()
        .get_review(&ReviewRef(reference.into()))
        .unwrap()
}

/// Whether the project has review `reference`
pub(crate) fn has_review(project: &Project, reference: &str) -> bool {
    store(project)
        .unwrap()
        .get_review(&ReviewRef(reference.into()))
        .is_ok()
}

/// A round of a range, made by `by`
pub(crate) fn round(by: &str) -> NewRound {
    NewRound {
        kind: RoundKind::Range {
            base: "a".repeat(40),
            head: "b".repeat(40),
        },
        submodule: None,
        files: Vec::new(),
        patch: Patch(String::new()),
        by: Actor::from(by),
    }
}

/// A review of `tasks` titled "The change", `status`, by `author` (none: not known yet), decided by Hakan
pub(crate) fn new_review(tasks: &[&str], status: Status, author: Option<&str>) -> NewReview {
    NewReview {
        title: "The change".into(),
        summary: String::new(),
        tasks: tasks.iter().map(|t| (*t).to_owned()).collect(),
        author: author.map(Actor::from),
        reviewers: vec![Actor::from(HAKAN)],
        status,
        first: round(author.unwrap_or(HAKAN)),
    }
}

/// The tasks of a project, as a list `project` takes
pub(crate) fn tasks(list: &[Value]) -> Value {
    Value::Array(list.to_vec())
}
