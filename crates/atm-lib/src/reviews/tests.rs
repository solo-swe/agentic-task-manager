//! Where a project's reviews are kept: its review store, shared by every reader and writer; a project in memory has one
//! of its own unless it was given one.

use std::sync::{Arc, Mutex};

use atm_review::memory::MemoryStore as Reviews;

use super::{
    Actor, NewReview, NewRound, Patch, ReviewFilter, ReviewStore, RoundKind, Status,
    awaited_reviews, store,
};
use crate::reviews::ReviewRef;
use crate::reviews::test_support::tid;
use crate::runtime::MemoryRuntime;

mod folders;
mod listing;

fn tasks() -> atm_db::MemoryStore {
    let task =
        serde_json::json!({"id": "T-1", "name": "a", "type": "feature", "status": "in_review"});
    atm_db::MemoryStore::new(
        vec![serde_json::from_value::<atm_common::Task>(task.clone()).unwrap()],
        Vec::new(),
        &serde_json::Map::new(),
    )
    .unwrap()
}

fn review_of(tasks: &[&str], status: Status) -> NewReview {
    NewReview {
        title: "T".into(),
        summary: String::new(),
        tasks: tasks
            .iter()
            .map(|t| atm_common::TaskHandle::parse(t).unwrap())
            .collect(),
        author: Some(Actor::from("claude:a")),
        reviewers: Vec::new(),
        baseline: None,
        status,
        first: NewRound {
            kind: RoundKind::Files,
            submodule: None,
            files: Vec::new(),
            patch: Patch::default(),
            by: Actor::from("claude:a"),
            note: None,
        },
    }
}

#[test]
fn a_project_with_a_review_store_keeps_its_reviews_there_for_every_reader() {
    let own: Arc<Mutex<dyn ReviewStore + Send>> = Arc::new(Mutex::new(Reviews::new()));
    let project = MemoryRuntime::of(tasks())
        .with_reviews("p1", Arc::clone(&own))
        .open("p1");
    let header = store(&project)
        .unwrap()
        .create_review(review_of(&["T-1"], Status::Waiting))
        .unwrap();
    // Another read, and the store itself, see it
    assert_eq!(
        store(&project)
            .unwrap()
            .get_review(&header.reference)
            .unwrap()
            .header
            .id,
        header.id
    );
    assert_eq!(own.list_reviews(&ReviewFilter::default()).unwrap().len(), 1);
}

/// ATM-929: a project in memory given no review store has one of its own, empty at first, shared by every open of it
/// and by no other project
#[test]
fn a_project_in_memory_keeps_its_reviews_in_a_store_of_its_own() {
    let atm = MemoryRuntime::of(tasks()).listing("default", "p2", tasks());
    let project = atm.open("p1");
    assert_eq!(
        awaited_reviews(&project, &tid("T-1")).unwrap(),
        Vec::<ReviewRef>::new()
    );
    let header = store(&project)
        .unwrap()
        .create_review(review_of(&["T-1"], Status::Waiting))
        .unwrap();
    let again = atm.open("p1");
    assert_eq!(
        store(&again)
            .unwrap()
            .get_review(&header.reference)
            .unwrap()
            .header
            .id,
        header.id
    );
    assert_eq!(
        store(&atm.open("p2"))
            .unwrap()
            .list_reviews(&ReviewFilter::default())
            .unwrap()
            .len(),
        0
    );
}

#[test]
fn the_reviews_a_task_waits_on_are_those_waiting_live_or_sent_back_that_name_it() {
    let project = MemoryRuntime::of(tasks()).open("p1");
    assert_eq!(
        awaited_reviews(&project, &tid("T-1")).unwrap(),
        Vec::<ReviewRef>::new()
    );
    let mut reviews = store(&project).unwrap();
    for status in [
        Status::Waiting,
        Status::Live,
        Status::ChangesRequested,
        Status::Draft,
        Status::Approved,
        Status::Closed,
    ] {
        reviews.create_review(review_of(&["T-1"], status)).unwrap();
    }
    reviews
        .create_review(review_of(&["T-9"], Status::Waiting))
        .unwrap();
    assert_eq!(
        awaited_reviews(&project, &tid("T-1")).unwrap(),
        ["CR-3", "CR-2", "CR-1"].map(|r| ReviewRef(r.to_string()))
    );
}
