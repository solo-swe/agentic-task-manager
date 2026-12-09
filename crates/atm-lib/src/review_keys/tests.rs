//! Which task a review's key means (ATM-630), on a mock history: as every command resolves it, unless another task
//! held it when the review was made, which `tasks.json` at the review's commit says.

use std::sync::{Arc, Mutex};

use atm_review::memory::MemoryStore as Reviews;
use atm_review::{Actor, NewReview, NewRound, Patch, ReviewHeader, ReviewStore, RoundKind, Status};
use atm_vcs::{MockVersionControl, Vcs};
use serde_json::{Value, json};

use super::task_of;
use crate::project::Project;

/// The task that keeps 12, and the one whose 12 a merge moved to 13 (its old key its alias now)
const KEPT: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8001";
const MOVED: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8002";
/// The commit a review's first round is of, and `tasks.json`'s blob there
const HEAD: &str = "2222222222222222222222222222222222222222";
const BLOB: &str = "3333333333333333333333333333333333333333";

fn task(id: &str, number: u64, aliases: &[&str]) -> Value {
    json!({"id": id, "number": number, "aliases": aliases, "name": id, "type": "feature", "status": "todo"})
}

fn keyed_project() -> Project {
    let meta = json!({"format": 2, "key": "ATM", "next_number": 14});
    let tasks = [task(KEPT, 12, &[]), task(MOVED, 13, &["ATM-12"])]
        .into_iter()
        .map(|t| t.as_object().unwrap().clone())
        .collect();
    Project::new(Box::new(
        atm_db::MemoryStore::new(tasks, Vec::new(), meta.as_object().unwrap()).unwrap(),
    ))
}

/// A history where `tasks.json` at [`HEAD`] gave 12 to `holder`
fn history(holder: &str) -> Vcs {
    let then = json!({"meta": {"format": 2, "key": "ATM"}, "tasks": [task(holder, 12, &[])]});
    let mut git = MockVersionControl::new();
    git.expect_blob_in().returning(|commit, path| {
        (commit.as_str() == HEAD && path == ".agentic-task-manager/tasks.json")
            .then(|| (1, BLOB.to_owned()))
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

/// A store holding one review naming ATM-12, its first round `kind`
fn reviews(kind: RoundKind) -> (Arc<Mutex<Reviews>>, ReviewHeader) {
    let mut store = Reviews::new();
    let header = store
        .create_review(NewReview {
            title: "T".into(),
            summary: String::new(),
            tasks: vec!["ATM-12".into()],
            author: Some(Actor::from("claude:1")),
            reviewers: Vec::new(),
            status: Status::Waiting,
            first: NewRound {
                kind,
                submodule: None,
                files: Vec::new(),
                patch: Patch::default(),
                by: Actor::from("claude:1"),
            },
        })
        .unwrap();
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
        task_of(&keyed_project(), None, &header, "ATM-12").unwrap(),
        KEPT
    );
}

#[test]
fn an_ambiguous_key_means_the_task_that_held_it_when_the_review_was_made() {
    let (store, header) = reviews(range());
    let p = keyed_project().with_vcs(history(MOVED));
    assert_eq!(task_of(&p, Some(&store), &header, "ATM-12").unwrap(), MOVED);
    let p = keyed_project().with_vcs(history(KEPT));
    assert_eq!(task_of(&p, Some(&store), &header, "ATM-12").unwrap(), KEPT);
}

#[test]
fn a_working_rounds_base_is_its_commit_too() {
    let (store, header) = reviews(RoundKind::Working { base: HEAD.into() });
    let p = keyed_project().with_vcs(history(MOVED));
    assert_eq!(task_of(&p, Some(&store), &header, "ATM-12").unwrap(), MOVED);
}

#[test]
fn with_no_history_to_read_the_key_means_what_it_means_now() {
    // Files reviewed whole have no commit, and a store in memory no file git added
    let (store, header) = reviews(RoundKind::Files);
    let p = keyed_project().with_vcs(history(MOVED));
    assert_eq!(task_of(&p, Some(&store), &header, "ATM-12").unwrap(), KEPT);
    // No version control
    let (store, header) = reviews(range());
    assert_eq!(
        task_of(&keyed_project(), Some(&store), &header, "ATM-12").unwrap(),
        KEPT
    );
    // History naming a task that is neither
    let p = keyed_project().with_vcs(history("0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8099"));
    assert_eq!(task_of(&p, Some(&store), &header, "ATM-12").unwrap(), KEPT);
}

#[test]
fn a_key_no_other_task_answers_to_reads_no_history() {
    let (store, header) = reviews(range());
    // A mock with nothing expected: reading git would panic
    let p = keyed_project().with_vcs(Vcs::new(Arc::new(MockVersionControl::new())));
    assert_eq!(task_of(&p, Some(&store), &header, "ATM-13").unwrap(), MOVED);
    assert_eq!(
        task_of(&p, Some(&store), &header, MOVED).unwrap(),
        MOVED,
        "a UUID names one task"
    );
    assert!(task_of(&p, Some(&store), &header, "ATM-99").is_err());
}
