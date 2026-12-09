//! Where a project's reviews are kept: the review store it was given, shared by every reader and writer, else its
//! task folder, which a project given no folder doesn't have.

use std::sync::{Arc, Mutex};

use atm_review::memory::MemoryStore as Reviews;

use super::{
    Actor, NewReview, NewRound, Patch, ReviewFilter, ReviewStore, RoundKind, Status,
    awaited_reviews, folder, store,
};
use crate::project::{GivenReviews, Project};

mod folders;

fn tasks() -> atm_db::MemoryStore {
    let task =
        serde_json::json!({"id": "T-1", "name": "a", "type": "feature", "status": "in_review"});
    atm_db::MemoryStore::new(
        vec![atm_common::Task::from_value(task.clone()).unwrap()],
        Vec::new(),
        &serde_json::Map::new(),
    )
    .unwrap()
}

fn review_of(tasks: &[&str], status: Status) -> NewReview {
    NewReview {
        title: "T".into(),
        summary: String::new(),
        tasks: tasks.iter().map(|t| (*t).to_owned()).collect(),
        author: Some(Actor::from("claude:a")),
        reviewers: Vec::new(),
        status,
        first: NewRound {
            kind: RoundKind::Files,
            submodule: None,
            files: Vec::new(),
            patch: Patch::default(),
            by: Actor::from("claude:a"),
        },
    }
}

#[test]
fn a_project_given_a_review_store_keeps_its_reviews_there_for_every_reader() {
    let given: GivenReviews = Arc::new(Mutex::new(Reviews::new()));
    let project = Project::new(Box::new(tasks())).with_reviews(Arc::clone(&given));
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
    assert_eq!(
        given.list_reviews(&ReviewFilter::default()).unwrap().len(),
        1
    );
}

#[test]
fn a_project_given_no_store_and_no_folder_keeps_reviews_nowhere() {
    let project = Project::new(Box::new(tasks()));
    assert_eq!(
        store(&project).err().unwrap().to_string(),
        "this project has no folder to keep reviews in"
    );
    assert_eq!(awaited_reviews(&project, "T-1").unwrap(), None);
    // A store given is no folder: what reads the folder itself still has none
    let given = project.with_reviews(Arc::new(Mutex::new(Reviews::new())));
    assert!(folder(&given).is_err());
}

#[test]
fn the_reviews_a_task_waits_on_are_those_waiting_live_or_sent_back_that_name_it() {
    let given: GivenReviews = Arc::new(Mutex::new(Reviews::new()));
    let project = Project::new(Box::new(tasks())).with_reviews(Arc::clone(&given));
    assert_eq!(awaited_reviews(&project, "T-1").unwrap(), Some(Vec::new()));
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
        awaited_reviews(&project, "T-1").unwrap(),
        Some(vec!["CR-3".into(), "CR-2".into(), "CR-1".into()])
    );
}
