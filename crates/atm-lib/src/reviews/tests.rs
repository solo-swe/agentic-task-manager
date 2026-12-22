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

/// CR-520 c15: `atm db migrate` has the project's review store convert what an older atm kept, in its history, and
/// says what it did with each; a project without history has none of an older atm's to convert, its store not asked
#[test]
fn an_older_atms_reviews_are_converted_by_the_projects_store_in_its_history() {
    use super::{ReviewConversion, convert_older};
    let done = vec![
        ReviewConversion::Converted("CR-1-abcd".into()),
        ReviewConversion::Refused {
            review: "CR-2-beef".into(),
            reason: "its diff is missing".into(),
        },
    ];
    let mut reviews = atm_review::MockReviewStore::new();
    let answer = done.clone();
    reviews
        .expect_convert_older()
        .times(1)
        .returning(move |_| Ok(answer.clone()));
    let project = MemoryRuntime::of(tasks())
        .with_reviews("p1", Arc::new(Mutex::new(reviews)))
        .with_vcs("p1", atm_vcs::fake::FakeRepository::default().handle())
        .open("p1");
    assert_eq!(convert_older(&project).unwrap(), done);

    let mut untouched = atm_review::MockReviewStore::new();
    untouched.expect_convert_older().never();
    let without_history = MemoryRuntime::of(tasks())
        .with_reviews("p1", Arc::new(Mutex::new(untouched)))
        .open("p1");
    assert_eq!(convert_older(&without_history).unwrap(), []);
}

/// A store that can't list its reviews fails the migration, said why
#[test]
fn a_store_that_cant_list_its_reviews_fails_the_conversion() {
    let mut reviews = atm_review::MockReviewStore::new();
    reviews
        .expect_convert_older()
        .returning(|_| Err(atm_common::Error::failed("reviews/ can't be read")));
    let project = MemoryRuntime::of(tasks())
        .with_reviews("p1", Arc::new(Mutex::new(reviews)))
        .with_vcs("p1", atm_vcs::fake::FakeRepository::default().handle())
        .open("p1");
    assert_eq!(
        super::convert_older(&project).unwrap_err().to_string(),
        "reviews/ can't be read"
    );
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
            .review(&header.reference)
            .unwrap()
            .identity()
            .id,
        header.id
    );
    assert_eq!(own.list_reviews(&ReviewFilter::default()).unwrap().len(), 1);
}

/// ADR-018 §7: a commit round's files aren't kept. A review is served with them derived from its commit in the
/// project's version control, and with none without version control.
#[test]
fn a_review_is_served_with_its_commit_rounds_files_from_version_control() {
    let mut repo = atm_vcs::fake::FakeRepository::default();
    let base = repo.commit_on_head("base", "base", &[("a.md", Some(b"1\n"))]);
    let one = repo.commit_on_head("one", "one", &[("b.md", Some(b"2\n"))]);
    let mut memory = Reviews::new();
    let mut new = review_of(&["T-1"], Status::Waiting);
    new.baseline = Some(base);
    new.first.kind = RoundKind::Commit {
        commit: one.to_string(),
        version: std::num::NonZeroU32::MIN,
    };
    let reference = memory.create_review(new).unwrap().reference;
    let store: Arc<Mutex<dyn ReviewStore + Send>> = Arc::new(Mutex::new(memory));
    let files = |project: &crate::project::Project| -> Vec<String> {
        super::read(project, &reference).unwrap().rounds[0]
            .files
            .iter()
            .map(|f| f.path.clone())
            .collect()
    };
    let with_git = MemoryRuntime::of(tasks())
        .with_reviews("p1", Arc::clone(&store))
        .with_vcs("p1", repo.handle())
        .open("p1");
    assert_eq!(files(&with_git), ["b.md"]);
    let without = MemoryRuntime::of(tasks())
        .with_reviews("p1", store)
        .open("p1");
    assert_eq!(files(&without), Vec::<String>::new());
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
            .review(&header.reference)
            .unwrap()
            .identity()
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
