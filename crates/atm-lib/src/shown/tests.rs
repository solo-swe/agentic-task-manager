//! What the page shows of a project changing, on a project in memory: a lease renewed is no change, a new holder or a
//! changed task is one, told once; a project that appears is one too.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use atm_common::{Claim, Task};
use atm_db::MemoryStore;
use serde_json::{Map, json};

use super::*;
use crate::runtime::MemoryRuntime;
use crate::schemes::MemoryProject;

/// A project with one task, claimed by `claude:a` until `until`
fn project(until: &str) -> MemoryProject {
    let task = Task::from_value(json!({"id": "T-1", "name": "One", "status": "in_progress"}));
    let project =
        MemoryProject::new(MemoryStore::new(vec![task.unwrap()], Vec::new(), &Map::new()).unwrap());
    claim(&project, "claude:a", until);
    project
}

/// `project`, opened in an atm in memory, as a front end opens it
fn opened(project: &MemoryProject) -> crate::Project {
    MemoryRuntime::of(project.clone()).open("p1")
}

/// `T-1` claimed by `agent` until `until`, written as an agent's command does
fn claim(project: &MemoryProject, agent: &str, until: &str) {
    let claim = Claim::from_value(&json!({
        "task": "T-1", "agent": agent, "claimed_at": "2026-11-24T08:00:00Z",
        "lease_expires_at": until, "renewed_at": until,
    }));
    opened(project)
        .change(|work| {
            work.coordination.set_claim("T-1", &claim);
            Ok(())
        })
        .unwrap();
}

/// An `OnChange` counting its calls, and the count
fn counted() -> (OnChange, Arc<AtomicUsize>) {
    let count = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&count);
    (
        Arc::new(move || {
            seen.fetch_add(1, Ordering::SeqCst);
        }),
        count,
    )
}

#[test]
fn a_lease_renewed_tells_nothing_a_new_holder_or_a_task_changed_tells_once_each() {
    let project = project("2026-11-24T10:00:00Z");
    let (on_change, count) = counted();
    let watched = project.clone();
    let shown = on_shown_change(move || Some(opened(&watched)), on_change);
    // A renewal: the claims store rewritten, only the lease moved
    claim(&project, "claude:a", "2026-11-24T10:05:00Z");
    shown();
    assert_eq!(count.load(Ordering::SeqCst), 0);
    // Told twice of the same change: once
    claim(&project, "claude:b", "2026-11-24T10:05:00Z");
    shown();
    shown();
    assert_eq!(count.load(Ordering::SeqCst), 1);
    // The tasks changed
    opened(&project)
        .change(|work| {
            work.tasks()
                .push(Task::from_value(json!({"id": "T-2", "name": "Two"})).unwrap());
            Ok(())
        })
        .unwrap();
    shown();
    assert_eq!(count.load(Ordering::SeqCst), 2);
}

#[test]
fn a_project_that_appears_is_a_change() {
    let there = Arc::new(Mutex::new(None::<MemoryProject>));
    let (on_change, count) = counted();
    let seen = Arc::clone(&there);
    let shown = on_shown_change(move || seen.lock().unwrap().as_ref().map(opened), on_change);
    shown();
    assert_eq!(count.load(Ordering::SeqCst), 0, "still none");
    *there.lock().unwrap() = Some(project("2026-11-24T10:00:00Z"));
    shown();
    assert_eq!(count.load(Ordering::SeqCst), 1);
}
