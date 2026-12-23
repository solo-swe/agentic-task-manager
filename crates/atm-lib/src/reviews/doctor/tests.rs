//! `atm doctor`'s checks of the reviews: what a store can't read, numbers two reviews share, a decision that didn't
//! reach its task, a task stranded in review, and a task linked to a review the project doesn't have.

use std::sync::{Arc, Mutex};

use atm_common::ProjectRecord;
use atm_review::MockReviewStore;
use serde_json::{Value, json};

use super::super::test_support::{
    AGENT, HAKAN, in_progress, model_of, new_review, project, project_keeping, round, tasks,
    with_status,
};
use super::check;
use crate::project::Project;
use crate::reviews::{ReviewHeader, ReviewId, ReviewRef, Status, create};
use crate::runtime::MemoryRuntime;

fn document(p: &Project) -> ProjectRecord {
    p.store().record().unwrap().clone()
}

fn record(document: &Value) -> ProjectRecord {
    serde_json::from_value(document.clone()).expect("a record")
}

fn header(reference: &str, number: u32, status: Status, tasks: &[&str]) -> ReviewHeader {
    ReviewHeader {
        id: ReviewId(format!("id-{reference}")),
        reference: ReviewRef(reference.into()),
        number,
        title: "T".into(),
        status,
        tasks: tasks
            .iter()
            .map(|t| atm_common::TaskHandle::parse(t).unwrap())
            .collect(),
        author: None,
        worker: None,
        reviewers: Vec::new(),
        baseline: None,
        created: atm_common::Instant::EPOCH,
        updated: atm_common::Instant::EPOCH,
    }
}

/// A project of `tasks` whose review store says `problems` (or fails to) and lists `headers`
fn with_mock(
    tasks_list: &Value,
    problems: atm_common::Result<Vec<String>>,
    headers: &[ReviewHeader],
) -> Project {
    let mut reviews = MockReviewStore::new();
    reviews.expect_problems().return_once(move || problems);
    let listed: Vec<_> = headers.iter().map(model_of).collect();
    reviews.expect_list().returning(move |_| Ok(listed.clone()));
    project_keeping(tasks_list, HAKAN, Arc::new(Mutex::new(reviews)))
}

#[test]
fn a_project_with_no_reviews_or_whose_reviews_are_well_has_nothing_to_say() {
    let bare = project(&tasks(&[]), HAKAN);
    assert_eq!(check(&bare, &ProjectRecord::new()), (vec![], vec![]));
    let mut p = project(&tasks(&[in_progress("T-1")]), AGENT);
    create(
        &mut p,
        new_review(&["T-1"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    assert_eq!(check(&p, &document(&p)), (vec![], vec![]));
}

#[test]
fn what_a_store_cant_read_is_an_error_and_a_comment_line_it_doesnt_expect_a_warning() {
    let p = with_mock(
        &tasks(&[]),
        Ok(vec![
            "CR-1-ab: comments.md line 3: an indented line".into(),
            "CR-2-cd: has no review.md".into(),
        ]),
        &[],
    );
    assert_eq!(
        check(&p, &document(&p)),
        (
            vec!["review CR-2-cd: has no review.md".into()],
            vec!["review CR-1-ab: comments.md line 3: an indented line".into()]
        )
    );
    let unreadable = with_mock(
        &tasks(&[]),
        Err(atm_common::Error::failed("no folder")),
        &[],
    );
    assert_eq!(
        check(&unreadable, &document(&unreadable)).0,
        ["reviews: no folder"]
    );
}

#[test]
fn reviews_sharing_a_number_are_named_together() {
    let p = with_mock(
        &tasks(&[]),
        Ok(Vec::new()),
        &[
            header("CR-8.2", 8, Status::Closed, &[]),
            header("CR-8.1", 8, Status::Closed, &[]),
            header("CR-7", 7, Status::Closed, &[]),
        ],
    );
    assert_eq!(
        check(&p, &document(&p)).1,
        [
            "reviews CR-8.2 and CR-8.1 share the number 8 (made in two clones; both are kept, by those names)"
        ]
    );
}

/// T-1 and T-2 in review, waiting on CR-1, whose status is then set to `status` without their decision
fn decided_without_its_tasks(status: Status) -> Project {
    let mut p = project(&tasks(&[in_progress("T-1"), in_progress("T-2")]), AGENT);
    let header = create(
        &mut p,
        new_review(&["T-1", "T-2"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    crate::reviews::test_support::set_status(&p, &header.reference, status);
    p
}

#[test]
fn a_decision_that_didnt_reach_a_task_still_waiting_names_the_command_that_records_it() {
    let approved = decided_without_its_tasks(Status::Approved);
    assert_eq!(
        check(&approved, &document(&approved)).1,
        [
            "T-1: CR-1 is approved but the task still waits for its review: `atm task review approve T-1` records the decision",
            "T-2: CR-1 is approved but the task still waits for its review: `atm task review approve T-2` records the decision",
        ]
    );
    let sent_back = decided_without_its_tasks(Status::ChangesRequested);
    assert_eq!(
        check(&sent_back, &document(&sent_back)).1[0],
        "T-1: CR-1 is changes requested but the task still waits for its review: `atm task review request-changes T-1 \
         --reason '…'` records the decision"
    );
}

#[test]
fn a_review_naming_a_task_the_project_doesnt_have_is_warned_about() {
    // A project with task keys: a key it doesn't have names no task (an ID without keys names itself)
    let mut reviews = MockReviewStore::new();
    reviews.expect_problems().return_once(|| Ok(Vec::new()));
    let listed = vec![model_of(&header("CR-1", 1, Status::Approved, &["ATM-9"]))];
    reviews.expect_list().returning(move |_| Ok(listed.clone()));
    let meta = json!({"format": 2, "key": "ATM", "next_number": 1});
    let keyed =
        atm_db::MemoryStore::new(Vec::new(), Vec::new(), meta.as_object().unwrap()).unwrap();
    let p = MemoryRuntime::of(keyed)
        .with_reviews("p1", Arc::new(Mutex::new(reviews)))
        .open("p1");
    assert_eq!(
        check(&p, &document(&p)).1,
        ["review CR-1: it names ATM-9, which isn't one of the project's tasks"]
    );
}

#[test]
fn only_a_tasks_latest_review_counts() {
    // CR-2, the newest, is approved and the task has its decision; the older CR-1's isn't asked again
    let p = with_mock(
        &tasks(&[
            json!({"id": "T-1", "name": "a", "type": "feature", "status": "in_review", "review_state": "approved"}),
        ]),
        Ok(Vec::new()),
        &[
            header("CR-2", 2, Status::Approved, &["T-1"]),
            header("CR-1", 1, Status::ChangesRequested, &["T-1"]),
        ],
    );
    assert_eq!(check(&p, &document(&p)), (vec![], vec![]));
}

#[test]
fn a_task_in_review_with_no_review_waiting_on_it_is_stranded() {
    let p = project(
        &tasks(&[
            with_status("T-1", "in_review"),
            json!({"id": "T-2", "name": "b", "type": "feature", "status": "in_review", "review_state": "approved"}),
            with_status("T-3", "todo"),
        ]),
        HAKAN,
    );
    assert_eq!(
        check(&p, &document(&p)).1,
        [
            "T-1: in review with no code review waiting on it, so the dashboard can't decide it: `atm review create --task \
          T-1 …` opens one, or `atm task review approve|request-changes|reject T-1` decides it"
        ]
    );
}

/// A task file whose statuses can't be read, or a task whose ID names no task, says nothing of stranded tasks: the
/// task file's own checks name those
#[test]
fn a_task_file_whose_statuses_or_ids_cant_be_read_has_no_stranded_task() {
    let p = project(&tasks(&[]), HAKAN);
    let in_review = json!({"id": "T-1", "name": "a", "type": "feature", "status": "in_review"});
    let broken_vocabulary = json!({"meta": {"statuses": "none"}, "tasks": [in_review]});
    assert_eq!(check(&p, &record(&broken_vocabulary)), (vec![], vec![]));
    let unnamed = json!({"tasks": [{"id": "not a key", "name": "a", "type": "feature", "status": "in_review"}]});
    assert_eq!(check(&p, &record(&unnamed)), (vec![], vec![]));
}

#[test]
fn a_task_linked_to_a_review_the_project_doesnt_have_is_warned_about() {
    let p = project(
        &tasks(&[
            json!({"id": "T-1", "name": "a", "type": "feature", "status": "done",
            "code_reviews": [{"id": "gone", "ref": "CR-9"}, {"id": "unnamed"}]}),
        ]),
        HAKAN,
    );
    assert_eq!(
        check(&p, &document(&p)).1,
        [
            "T-1: its code review CR-9 isn't in the project (not merged here yet, or deleted)",
            "T-1: its code review unnamed isn't in the project (not merged here yet, or deleted)",
        ]
    );
}

/// A task with `status`, its last review ended at `to` with `outcome`
fn decided(id: &str, status: &str, to: &str, outcome: &str) -> Value {
    json!({"id": id, "name": id, "type": "feature", "status": status,
        "reviews": [{"from": "2026-01-01T00:00:00Z", "to": to, "outcome": outcome}]})
}

/// ATM-967: a review its tasks were all decided outside of is named, with the command that ends it as they were decided
#[test]
fn a_review_left_open_by_a_decision_made_outside_it_names_the_command_that_ends_it() {
    let after = "2026-02-01T00:00:00Z";
    for (list, status, said) in [
        (
            vec![decided("T-1", "done", after, "approved")],
            Status::Waiting,
            Some(
                "review CR-1: still waiting though T-1 was decided outside it (approved): \
                 `atm review submit CR-1 --approve` ends it",
            ),
        ),
        (
            vec![
                decided("T-1", "done", after, "approved"),
                decided("T-2", "todo", after, "rejected"),
            ],
            Status::Waiting,
            Some(
                "review CR-1: still waiting though T-1, T-2 were decided outside it (approved, rejected): \
                 `atm review close CR-1 --reason '…'` ends it",
            ),
        ),
        (
            vec![decided("T-1", "todo", after, "changes_requested")],
            Status::Waiting,
            Some(
                "review CR-1: still waiting though T-1 was decided outside it (changes requested): \
                 `atm review close CR-1 --reason '…'` ends it",
            ),
        ),
        // One task still in review, or at work: the review may still decide it
        (
            vec![
                decided("T-1", "done", after, "approved"),
                decided("T-2", "in_review", after, "approved"),
            ],
            Status::Waiting,
            None,
        ),
        (
            vec![decided("T-1", "in_progress", after, "changes_requested")],
            Status::Waiting,
            None,
        ),
        // Decided before the review opened: not by this one, nor outside it
        (
            vec![decided("T-1", "done", "1969-12-31T00:00:00Z", "approved")],
            Status::Waiting,
            None,
        ),
        // Never decided (done without a review)
        (vec![with_status("T-1", "done")], Status::Waiting, None),
        // A draft, or a review ended already, waits on no one; a live one covers no task
        (
            vec![decided("T-1", "done", after, "approved")],
            Status::Draft,
            None,
        ),
        (
            vec![decided("T-1", "done", after, "approved")],
            Status::Live,
            None,
        ),
        (
            vec![decided("T-1", "done", after, "approved")],
            Status::Closed,
            None,
        ),
    ] {
        let names: Vec<&str> = list.iter().map(|t| t["id"].as_str().unwrap()).collect();
        let p = with_mock(
            &tasks(&list),
            Ok(Vec::new()),
            &[header("CR-1", 1, status, &names)],
        );
        let warnings = check(&p, &document(&p)).1;
        let left: Vec<&String> = warnings
            .iter()
            .filter(|w| w.contains("decided outside"))
            .collect();
        assert_eq!(
            left.first().map(|w| w.as_str()),
            said,
            "{status:?} {list:?}"
        );
    }
}

#[test]
fn a_review_of_no_task_or_of_a_task_the_project_doesnt_have_isnt_left_open() {
    let p = with_mock(
        &tasks(&[]),
        Ok(Vec::new()),
        &[
            header("CR-1", 1, Status::Waiting, &[]),
            header("CR-2", 2, Status::Waiting, &["T-9"]),
        ],
    );
    assert!(
        !check(&p, &document(&p))
            .1
            .iter()
            .any(|w| w.contains("decided outside"))
    );
}
