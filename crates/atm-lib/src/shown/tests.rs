//! What the page shows of a project changing, on a project in memory: a lease renewed is no change, a new holder or a
//! changed task is one, told once; a project that appears is one too.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use atm_common::{Claim, Task};
use atm_db::MemoryStore;
use serde_json::{Map, json};

use super::*;
use crate::runtime::MemoryRuntime;

/// An atm whose project `p1` has one task, claimed by `claude:a` until `until`
fn project(until: &str) -> MemoryRuntime {
    let task = serde_json::from_value::<Task>(
        json!({"id": "T-1", "name": "One", "status": "in_progress"}),
    );
    let atm =
        MemoryRuntime::of(MemoryStore::new(vec![task.unwrap()], Vec::new(), &Map::new()).unwrap());
    claim(&atm, "claude:a", until);
    atm
}

/// `T-1` of `atm`'s `p1` claimed by `agent` until `until`, written as an agent's command does
fn claim(atm: &MemoryRuntime, agent: &str, until: &str) {
    let claim: Claim = serde_json::from_value(json!({
        "task": "T-1", "agent": agent, "claimed_at": "2026-11-24T08:00:00Z",
        "lease_expires_at": until, "renewed_at": until,
    }))
    .expect("a claim");
    atm.open("p1")
        .change(|work| {
            work.coordination
                .set_claim(&atm_common::TaskId::parse("T-1").unwrap(), &claim);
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
    let atm = project("2026-11-24T10:00:00Z");
    let (on_change, count) = counted();
    let watched = atm.clone();
    let shown = on_shown_change(move || Some(watched.open("p1")), on_change);
    // A renewal: the claims store rewritten, only the lease moved
    claim(&atm, "claude:a", "2026-11-24T10:05:00Z");
    shown();
    assert_eq!(count.load(Ordering::SeqCst), 0);
    // Told twice of the same change: once
    claim(&atm, "claude:b", "2026-11-24T10:05:00Z");
    shown();
    shown();
    assert_eq!(count.load(Ordering::SeqCst), 1);
    // The tasks changed
    atm.open("p1")
        .change(|work| {
            work.tasks()
                .push(serde_json::from_value::<Task>(json!({"id": "T-2", "name": "Two"})).unwrap());
            Ok(())
        })
        .unwrap();
    shown();
    assert_eq!(count.load(Ordering::SeqCst), 2);
}

#[test]
fn a_project_that_appears_is_a_change() {
    let there = Arc::new(Mutex::new(None::<MemoryRuntime>));
    let (on_change, count) = counted();
    let seen = Arc::clone(&there);
    let shown = on_shown_change(
        move || seen.lock().unwrap().as_ref().map(|atm| atm.open("p1")),
        on_change,
    );
    shown();
    assert_eq!(count.load(Ordering::SeqCst), 0, "still none");
    *there.lock().unwrap() = Some(project("2026-11-24T10:00:00Z"));
    shown();
    assert_eq!(count.load(Ordering::SeqCst), 1);
}
