//! Which task a review's key means (ATM-630), on a mock history: as every command resolves it, unless another task
//! held it when the review was made, which `tasks.json` at the review's commit says.

use std::sync::{Arc, Mutex};

use atm_review::memory::MemoryStore as Reviews;
use atm_review::{Actor, NewReview, NewRound, Patch, ReviewHeader, ReviewStore, RoundKind, Status};
use atm_vcs::{MockVersionControl, Vcs};
use serde_json::{Value, json};

use super::task_of;
use crate::project::Project;
use crate::runtime::MemoryRuntime;

/// The task that keeps 12, and the one whose 12 a merge moved to 13 (its old key its alias now)
const KEPT: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8001";
const MOVED: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8002";
/// The commit a review's first round is of, and `tasks.json`'s blob there
const HEAD: &str = "2222222222222222222222222222222222222222";
const BLOB: &str = "3333333333333333333333333333333333333333";

fn object(id: &str) -> atm_common::ObjectId {
    atm_common::ObjectId::parse(id).unwrap()
}

fn task(id: &str, number: u64, aliases: &[&str]) -> Value {
    json!({"id": id, "number": number, "aliases": aliases, "name": id, "type": "feature", "status": "todo"})
}

/// The task data of a project keyed ATM, of the task keeping 12 and the one whose 12 moved
fn keyed() -> atm_db::MemoryStore {
    let meta = json!({"format": 2, "key": "ATM", "next_number": 14});
    let tasks = [task(KEPT, 12, &[]), task(MOVED, 13, &["ATM-12"])]
        .into_iter()
        .map(|t| serde_json::from_value::<atm_common::Task>(t.clone()).unwrap())
        .collect();
    atm_db::MemoryStore::new(tasks, Vec::new(), meta.as_object().unwrap()).unwrap()
}

/// [`keyed`], opened without version control
fn keyed_project() -> Project {
    MemoryRuntime::of(keyed()).open("p1")
}

/// [`keyed`], opened on version control `vcs`
fn keyed_on(vcs: Vcs) -> Project {
    MemoryRuntime::of(keyed()).with_vcs("p1", vcs).open("p1")
}

/// A history where `tasks.json` at [`HEAD`] gave 12 to `holder`
fn history(holder: &str) -> Vcs {
    let then = json!({"meta": {"format": 2, "key": "ATM"}, "tasks": [task(holder, 12, &[])]});
    let mut git = MockVersionControl::new();
    git.expect_blob_in().returning(|commit, path| {
        (commit.as_str() == HEAD && path == ".agentic-task-manager/tasks.json")
            .then(|| (1, object(BLOB)))
    });
    git.expect_blob_bytes().returning(move |blob| {
        Ok(if blob.as_str() == BLOB {
            then.to_string().into_bytes()
        } else {
            Vec::new()
        })
    });
    Vcs::new(Arc::new(git))
}

/// A review naming ATM-12, its first round `kind`, of `submodule` (none: of the project)
fn new_review(kind: RoundKind, submodule: Option<&str>) -> NewReview {
    NewReview {
        title: "T".into(),
        summary: String::new(),
        tasks: vec![atm_common::TaskHandle::parse("ATM-12").unwrap()],
        author: Some(Actor::from("claude:1")),
        reviewers: Vec::new(),
        baseline: None,
        status: Status::Waiting,
        first: NewRound {
            kind,
            submodule: submodule.map(str::to_owned),
            files: Vec::new(),
            patch: Patch::default(),
            by: Actor::from("claude:1"),
            note: None,
        },
    }
}

/// A store holding one review naming ATM-12, its first round `kind`
fn reviews(kind: RoundKind) -> (Arc<Mutex<Reviews>>, ReviewHeader) {
    let mut store = Reviews::new();
    let header = store.create_review(new_review(kind, None)).unwrap();
    (Arc::new(Mutex::new(store)), header)
}

fn range() -> RoundKind {
    RoundKind::Range {
        base: "1".repeat(40),
        head: HEAD.into(),
    }
}

#[test]
fn without_a_review_store_a_key_means_what_it_means_to_every_command() {
    let (_, header) = reviews(range());
    assert_eq!(
        task_of(
            &keyed_project(),
            None,
            &header,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        KEPT
    );
}

#[test]
fn an_ambiguous_key_means_the_task_that_held_it_when_the_review_was_made() {
    let (store, header) = reviews(range());
    let p = keyed_on(history(MOVED));
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &header,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        MOVED
    );
    let p = keyed_on(history(KEPT));
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &header,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        KEPT
    );
}

#[test]
fn a_working_rounds_base_is_its_commit_too() {
    let (store, header) = reviews(RoundKind::Working { base: HEAD.into() });
    let p = keyed_on(history(MOVED));
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &header,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        MOVED
    );
}

#[test]
fn with_no_history_to_read_the_key_means_what_it_means_now() {
    // Files reviewed whole have no commit, and a store in memory no file git added
    let (store, header) = reviews(RoundKind::Files);
    let p = keyed_on(history(MOVED));
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &header,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        KEPT
    );
    // No version control
    let (store, header) = reviews(range());
    assert_eq!(
        task_of(
            &keyed_project(),
            Some(&store),
            &header,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        KEPT
    );
    // History naming a task that is neither
    let p = keyed_on(history("0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8099"));
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &header,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        KEPT
    );
}

#[test]
fn a_key_no_other_task_answers_to_reads_no_history() {
    let (store, header) = reviews(range());
    // A mock with nothing expected: reading git would panic
    let p = keyed_on(Vcs::new(Arc::new(MockVersionControl::new())));
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &header,
            &atm_common::TaskHandle::parse("ATM-13").unwrap()
        )
        .unwrap(),
        MOVED
    );
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &header,
            &atm_common::TaskHandle::parse(MOVED).unwrap()
        )
        .unwrap(),
        MOVED,
        "a UUID names one task"
    );
    assert!(
        task_of(
            &p,
            Some(&store),
            &header,
            &atm_common::TaskHandle::parse("ATM-99").unwrap()
        )
        .is_err()
    );
}

/// A review store whose review's first round is `first` (its kind, and the submodule it is of), with no review for
/// none, and that says its review was added at the commit `added`
fn mock_reviews(
    first: Option<(RoundKind, Option<&str>)>,
    added: Option<&str>,
) -> atm_review::MockReviewStore {
    let held = first.map(|(kind, submodule)| {
        let mut memory = Reviews::new();
        let header = memory.create_review(new_review(kind, submodule)).unwrap();
        (memory, header.reference)
    });
    let mut store = atm_review::MockReviewStore::new();
    store.expect_review().returning(move |_| match &held {
        Some((memory, reference)) => memory.review(reference),
        None => Err(atm_common::Error::NotFound("no review".into())),
    });
    store.expect_added_in().return_const(added.map(object));
    store
}

/// A history whose tasks.json at [`HEAD`] gave 12 to `holder`
fn history_adding_review(holder: &str) -> Vcs {
    let then = json!({"meta": {"format": 2, "key": "ATM"}, "tasks": [task(holder, 12, &[])]});
    let mut git = MockVersionControl::new();
    git.expect_blob_in()
        .returning(|commit, _| (commit.as_str() == HEAD).then(|| (1, object(BLOB))));
    git.expect_blob_bytes()
        .returning(move |_| Ok(then.to_string().into_bytes()));
    Vcs::new(Arc::new(git))
}

#[test]
fn a_review_without_a_rounds_commit_is_read_at_the_commit_that_added_its_file() {
    let (_, header) = reviews(RoundKind::Files);
    let store = mock_reviews(Some((RoundKind::Files, None)), Some(HEAD));
    let p = keyed_on(history_adding_review(MOVED));
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &header,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        MOVED
    );
    // Never committed: the holder now
    let store = mock_reviews(None, None);
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &header,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        KEPT
    );
}

#[test]
fn a_picked_commits_round_is_read_at_the_commit_it_was_taken_on_and_a_submodules_round_not_at_all()
{
    let (_, header) = reviews(RoundKind::Files);
    // Kept as the change the commits make on their base (ADR-018 §7): the base is where its history is
    let commits = RoundKind::Commits {
        base: HEAD.into(),
        head: "2".repeat(40),
        commits: vec!["2".repeat(40)],
    };
    let p = keyed_on(history(MOVED));
    let store = mock_reviews(Some((commits.clone(), None)), None);
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &header,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        MOVED
    );
    // The submodule's commits have no tasks.json of the project's
    let store = mock_reviews(Some((commits, Some("lib"))), None);
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &header,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        KEPT
    );
}

#[test]
fn a_tasks_file_at_the_commit_that_isnt_task_data_tells_nothing() {
    let (store, header) = reviews(range());
    for bytes in [b"not json".to_vec(), br#"{"tasks": []}"#.to_vec()] {
        let mut git = MockVersionControl::new();
        git.expect_blob_in()
            .returning(|_, _| Some((1, object(BLOB))));
        git.expect_blob_bytes()
            .returning(move |_| Ok(bytes.clone()));
        let p = keyed_on(Vcs::new(Arc::new(git)));
        assert_eq!(
            task_of(
                &p,
                Some(&store),
                &header,
                &atm_common::TaskHandle::parse("ATM-12").unwrap()
            )
            .unwrap(),
            KEPT
        );
    }
}
