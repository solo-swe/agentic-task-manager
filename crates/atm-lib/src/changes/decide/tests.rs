//! A person's decision on a task in review (ATM-967): the task's own without a code review waiting on it, the review's
//! with one, refused with several; and that a refusal writes nothing.

use atm_common::task::NoteText;

use super::{TaskDecision, decide_task};
use crate::project::Project;
use crate::review_requests::{CommentUpdate, NewComment, add_comment, update_comment};
use crate::reviews::test_support::{
    AGENT, HAKAN, as_actor, in_progress, new_review, project, review, round, task, tasks, tid,
    with_status,
};
use crate::reviews::{CommentId, Side};
use crate::reviews::{ReviewRef, Status, create};
use crate::state::StatusCommand;

fn note(text: &str) -> NoteText {
    NoteText::try_from(text).unwrap()
}

fn approve() -> StatusCommand {
    StatusCommand::Approve {
        note: Some(note("Good.")),
    }
}

fn request_changes() -> StatusCommand {
    StatusCommand::RequestChanges {
        reason: note("Fix it."),
    }
}

fn reject() -> StatusCommand {
    StatusCommand::Reject {
        reason: note("Not this way."),
    }
}

/// T-1 and T-2 in progress, the agent's; CR-1 of both waiting, by the agent; the person deciding
fn waiting() -> Project {
    let mut p = project(&tasks(&[in_progress("T-1"), in_progress("T-2")]), AGENT);
    create(
        &mut p,
        new_review(&["T-1", "T-2"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    as_actor(p, HAKAN)
}

fn cr(n: u32) -> ReviewRef {
    ReviewRef(format!("CR-{n}"))
}

/// Its status and decision
fn state(p: &Project, id: &str) -> (String, String) {
    let t = task(p, id);
    let text = |field: &str| t[field].as_str().unwrap_or_default().to_string();
    (text("status"), text("review_state"))
}

#[test]
fn without_a_code_review_the_decision_is_the_tasks_own() {
    for (change, after) in [
        (approve(), "approved"),
        (request_changes(), "changes_requested"),
        (reject(), "rejected"),
    ] {
        let mut p = project(&tasks(&[with_status("T-1", "in_review")]), HAKAN);
        let decided = decide_task(&mut p, &change, &tid("T-1"), None).unwrap();
        assert!(matches!(decided, TaskDecision::OnTask(_)), "{after}");
        assert_eq!(state(&p, "T-1"), ("in_review".into(), after.into()));
    }
}

#[test]
fn with_one_review_waiting_the_decision_is_the_reviews_and_reaches_every_task_it_names() {
    for (change, status, after) in [
        (approve(), Status::Approved, "approved"),
        (
            request_changes(),
            Status::ChangesRequested,
            "changes_requested",
        ),
        (reject(), Status::Closed, "rejected"),
    ] {
        let mut p = waiting();
        let TaskDecision::InReview(header) =
            decide_task(&mut p, &change, &tid("T-1"), None).unwrap()
        else {
            panic!("decided on the task, not in CR-1");
        };
        assert_eq!((header.reference, header.status), (cr(1), status));
        for id in ["T-1", "T-2"] {
            assert_eq!(state(&p, id), ("in_review".into(), after.into()), "{id}");
        }
    }
}

#[test]
fn the_note_or_reason_is_the_reviews_words() {
    let mut p = waiting();
    decide_task(&mut p, &request_changes(), &tid("T-1"), None).unwrap();
    let said = format!("{:?}", review(&p, "CR-1").chains);
    assert!(said.contains("Fix it."), "{said}");
    let mut p = waiting();
    decide_task(&mut p, &reject(), &tid("T-1"), None).unwrap();
    assert!(
        task(&p, "T-1")["notes"]
            .to_string()
            .contains("CR-1 closed: Not this way.")
    );
}

#[test]
fn a_review_sent_back_is_still_the_one_that_approves() {
    let mut p = waiting();
    decide_task(&mut p, &request_changes(), &tid("T-1"), None).unwrap();
    // Its reason is a comment, open until resolved
    update_comment(
        &p,
        &cr(1),
        &CommentId("c1".into()),
        CommentUpdate {
            body: None,
            resolved: Some(true),
        },
    )
    .unwrap();
    decide_task(&mut p, &approve(), &tid("T-1"), None).unwrap();
    assert_eq!(review(&p, "CR-1").header.status, Status::Approved);
    assert_eq!(state(&p, "T-1").1, "approved");
}

#[test]
fn the_reviews_rules_refuse_and_nothing_is_written() {
    // Its author can't decide it, this way or another (I23)
    let mut agent = as_actor(waiting(), AGENT);
    assert!(decide_task(&mut agent, &approve(), &tid("T-1"), None).is_err());
    assert_eq!(review(&agent, "CR-1").header.status, Status::Waiting);
    assert_eq!(state(&agent, "T-1").1, "waiting");
}

/// ATM-1135: an open comment keeps a task from being approved, and nothing is written
#[test]
fn an_open_comment_keeps_the_task_from_being_approved() {
    let mut p = waiting();
    add_comment(
        &p,
        &cr(1),
        NewComment {
            path: None,
            lines: None,
            side: Side::default(),
            quote: None,
            round: None,
            body: "Why?".into(),
        },
    )
    .unwrap();
    let refused = decide_task(&mut p, &approve(), &tid("T-1"), None).unwrap_err();
    assert!(
        refused.to_string().contains("comments are open: c1"),
        "{refused}"
    );
    assert_eq!(review(&p, "CR-1").header.status, Status::Waiting);
    assert_eq!(state(&p, "T-1").1, "waiting");
}

#[test]
fn several_reviews_waiting_are_refused_naming_them() {
    let mut p = waiting();
    // A person's second review links the task as it is
    create(
        &mut p,
        new_review(&["T-1"], Status::Waiting, Some(HAKAN)),
        &round(HAKAN),
    )
    .unwrap();
    let refused = decide_task(&mut p, &approve(), &tid("T-1"), None).unwrap_err();
    assert!(refused.to_string().contains("CR-1 and CR-2"), "{refused}");
    assert_eq!(state(&p, "T-1").1, "waiting");
}

#[test]
fn a_status_picked_is_for_the_tasks_own_decision() {
    let mut p = waiting();
    let refused = decide_task(&mut p, &approve(), &tid("T-1"), Some("in_review")).unwrap_err();
    assert!(refused.to_string().contains("--status"), "{refused}");
    assert_eq!(review(&p, "CR-1").header.status, Status::Waiting);
}

#[test]
fn a_draft_or_an_ended_review_doesnt_decide_and_the_task_does() {
    // A draft waits on no one: the task in review is decided on its own
    let mut p = project(&tasks(&[with_status("T-1", "in_review")]), HAKAN);
    create(
        &mut p,
        new_review(&["T-1"], Status::Draft, Some(HAKAN)),
        &round(HAKAN),
    )
    .unwrap();
    assert!(matches!(
        decide_task(&mut p, &approve(), &tid("T-1"), None).unwrap(),
        TaskDecision::OnTask(_)
    ));
    assert_eq!(review(&p, "CR-1").header.status, Status::Draft);
}

#[test]
fn any_other_command_or_a_task_not_in_review_goes_to_the_task() {
    let mut p = waiting();
    // Not in review: refused by the task's own table, the review untouched
    let mut fresh = project(&tasks(&[in_progress("T-1")]), HAKAN);
    assert!(decide_task(&mut fresh, &approve(), &tid("T-1"), None).is_err());
    // Another command: the task's
    let decided = decide_task(&mut p, &StatusCommand::Start, &tid("T-1"), None);
    assert!(decided.is_err(), "undecided in review: not started");
    assert_eq!(review(&p, "CR-1").header.status, Status::Waiting);
}
