use atm_common::task::NoteText;

use super::super::super::test_support::{AGENT, HAKAN, as_actor, notes, review, round, task};
use super::super::{add_round, close, reopen, skip_tasks, submit};
use super::{cr1, opened};
use crate::changes::change_task_status;
use crate::project::Project;
use crate::reviews::{Status, Verdict};
use crate::state::{SkipResolution, StatusCommand};

fn note(text: &str) -> NoteText {
    NoteText::try_from(text).unwrap()
}

fn standing(p: &Project, id: &str) -> (String, String) {
    let t = task(p, id);
    let text = |field: &str| t[field].as_str().unwrap_or_default().to_string();
    (text("status"), text("review_state"))
}

fn of(status: &str, state: &str) -> (String, String) {
    (status.to_string(), state.to_string())
}

fn skip(reason: &str) -> StatusCommand {
    StatusCommand::Skip {
        resolution: SkipResolution::WontDo,
        reason: Some(note(reason)),
    }
}

fn done() -> StatusCommand {
    StatusCommand::Done {
        note: None,
        commit: None,
    }
}

fn said(p: &Project) -> Vec<(String, bool)> {
    review(p, "CR-1")
        .comments()
        .map(|c| (c.body.clone(), c.resolved == Some(true)))
        .collect()
}

#[test]
fn a_person_reopens_an_approved_review_its_task_done_back_in_review_with_the_reason() {
    let mut hakan = as_actor(opened(), HAKAN);
    submit(&mut hakan, &cr1(), Verdict::Approve, None, None).unwrap();
    change_task_status(
        &mut hakan,
        &done(),
        &crate::reviews::test_support::tid("T-1"),
        None,
    )
    .unwrap();
    assert_eq!(standing(&hakan, "T-1").0, "done");
    reopen(&mut hakan, &cr1(), "Missed a case.").unwrap();
    assert_eq!(review(&hakan, "CR-1").header.status, Status::Waiting);
    assert_eq!(standing(&hakan, "T-1"), of("in_review", "waiting"));
    assert!(
        notes(&hakan, "T-1").contains(&"CR-1 reopened: Missed a case.".to_string()),
        "{:?}",
        notes(&hakan, "T-1")
    );
    assert!(said(&hakan).contains(&("**Reopened**: Missed a case.".to_string(), true)));
}

#[test]
fn a_closed_review_reopens_with_its_task_as_its_close_left_it() {
    let mut hakan = as_actor(opened(), HAKAN);
    close(&mut hakan, &cr1(), "Not now.", false).unwrap();
    reopen(&mut hakan, &cr1(), "Now.").unwrap();
    assert_eq!(review(&hakan, "CR-1").header.status, Status::Waiting);
    assert_eq!(standing(&hakan, "T-1"), of("in_review", "waiting"));
    let mut hakan = as_actor(opened(), HAKAN);
    close(&mut hakan, &cr1(), "Wrong way.", true).unwrap();
    reopen(&mut hakan, &cr1(), "It was right.").unwrap();
    assert_eq!(standing(&hakan, "T-1"), of("in_review", "waiting"));
}

#[test]
fn reopening_is_a_persons_with_a_reason_on_an_ended_review_and_a_refusal_writes_nothing() {
    let mut hakan = as_actor(opened(), HAKAN);
    let waiting = reopen(&mut hakan, &cr1(), "Why not.").unwrap_err();
    assert!(
        waiting.to_string().contains("can't be reopened"),
        "{waiting}"
    );
    submit(&mut hakan, &cr1(), Verdict::Approve, None, None).unwrap();
    let bare = reopen(&mut hakan, &cr1(), " ").unwrap_err();
    assert!(bare.to_string().contains("reason"), "{bare}");
    let long = reopen(&mut hakan, &cr1(), &"why ".repeat(5_000)).unwrap_err();
    assert!(long.to_string().contains("20000"), "{long}");
    assert_eq!(review(&hakan, "CR-1").header.status, Status::Approved);
    let mut agent = as_actor(hakan, AGENT);
    let by_agent = reopen(&mut agent, &cr1(), "Again.").unwrap_err();
    assert!(
        by_agent.to_string().contains("reopened by a person"),
        "{by_agent}"
    );
    assert_eq!(review(&agent, "CR-1").header.status, Status::Approved);
    assert_eq!(standing(&agent, "T-1"), of("in_review", "approved"));
}

#[test]
fn the_authors_round_on_an_approved_review_asks_for_it_again() {
    let mut hakan = as_actor(opened(), HAKAN);
    submit(&mut hakan, &cr1(), Verdict::Approve, None, None).unwrap();
    let mut agent = as_actor(hakan, AGENT);
    add_round(&mut agent, &cr1(), &round(AGENT)).unwrap();
    assert_eq!(review(&agent, "CR-1").header.status, Status::Waiting);
    assert_eq!(standing(&agent, "T-1"), of("in_review", "waiting"));
}

#[test]
fn a_persons_skip_of_a_task_in_review_closes_its_review_with_the_reason() {
    let mut hakan = as_actor(opened(), HAKAN);
    let t1 = crate::reviews::test_support::tid("T-1");
    change_task_status(&mut hakan, &skip("Not needed."), &t1, None).unwrap();
    assert_eq!(standing(&hakan, "T-1").0, "skipped");
    assert_eq!(review(&hakan, "CR-1").header.status, Status::Closed);
    assert_eq!(
        said(&hakan),
        [(
            "Its task T-1 was skipped: closed with it (Not needed.).".to_string(),
            true
        )]
    );
}

#[test]
fn a_person_skips_a_reviews_tasks_and_it_closes_with_them() {
    let mut hakan = as_actor(opened(), HAKAN);
    skip_tasks(&mut hakan, &cr1(), "Not needed.").unwrap();
    assert_eq!(standing(&hakan, "T-1").0, "skipped");
    assert_eq!(review(&hakan, "CR-1").header.status, Status::Closed);
    assert_eq!(
        said(&hakan),
        [(
            "Its task T-1 was skipped: closed with it (Not needed.).".to_string(),
            true
        )]
    );
}

#[test]
fn skipping_a_reviews_tasks_is_a_persons_on_an_open_review_with_one_in_review() {
    let mut agent = as_actor(opened(), AGENT);
    let by_agent = skip_tasks(&mut agent, &cr1(), "Not needed.").unwrap_err();
    assert!(
        by_agent.to_string().contains("skipped by a person"),
        "{by_agent}"
    );
    assert_eq!(standing(&agent, "T-1").0, "in_review");
    let mut hakan = as_actor(agent, HAKAN);
    submit(&mut hakan, &cr1(), Verdict::Approve, None, None).unwrap();
    let ended = skip_tasks(&mut hakan, &cr1(), "Not needed.").unwrap_err();
    assert!(ended.to_string().contains("approved"), "{ended}");
    assert_eq!(standing(&hakan, "T-1"), of("in_review", "approved"));
    let mut hakan = as_actor(opened(), HAKAN);
    submit(
        &mut hakan,
        &cr1(),
        Verdict::RequestChanges,
        Some("Fix it."),
        None,
    )
    .unwrap();
    let mut agent = as_actor(hakan, AGENT);
    let t1 = crate::reviews::test_support::tid("T-1");
    change_task_status(&mut agent, &StatusCommand::Start, &t1, None).unwrap();
    let mut hakan = as_actor(agent, HAKAN);
    let none = skip_tasks(&mut hakan, &cr1(), "Not needed.").unwrap_err();
    assert_eq!(none.to_string(), "CR-1 has no task in review to skip");
    assert_eq!(
        review(&hakan, "CR-1").header.status,
        Status::ChangesRequested
    );
    let mut hakan = as_actor(opened(), HAKAN);
    assert!(skip_tasks(&mut hakan, &cr1(), " ").is_err());
    assert_eq!(standing(&hakan, "T-1").0, "in_review");
    assert_eq!(review(&hakan, "CR-1").header.status, Status::Waiting);
}

#[test]
fn a_persons_done_of_a_task_taken_back_approves_its_review_with_a_note() {
    let mut hakan = as_actor(opened(), HAKAN);
    submit(
        &mut hakan,
        &cr1(),
        Verdict::RequestChanges,
        Some("Fix it."),
        None,
    )
    .unwrap();
    let t1 = crate::reviews::test_support::tid("T-1");
    let mut agent = as_actor(hakan, AGENT);
    change_task_status(&mut agent, &StatusCommand::Start, &t1, None).unwrap();
    let release = StatusCommand::Release { handoff: None };
    change_task_status(&mut agent, &release, &t1, None).unwrap();
    let mut hakan = as_actor(agent, HAKAN);
    change_task_status(&mut hakan, &StatusCommand::Start, &t1, None).unwrap();
    change_task_status(&mut hakan, &done(), &t1, None).unwrap();
    assert_eq!(standing(&hakan, "T-1").0, "done");
    assert_eq!(review(&hakan, "CR-1").header.status, Status::Approved);
    assert!(said(&hakan).contains(&(
        "Its task T-1 was done outside the review: approved with it.".to_string(),
        true
    )));
}

#[test]
fn an_agents_move_ends_no_review_and_a_move_with_none_waiting_writes_none() {
    let mut hakan = as_actor(opened(), HAKAN);
    submit(
        &mut hakan,
        &cr1(),
        Verdict::RequestChanges,
        Some("Fix it."),
        None,
    )
    .unwrap();
    let t1 = crate::reviews::test_support::tid("T-1");
    let mut agent = as_actor(hakan, AGENT);
    change_task_status(&mut agent, &StatusCommand::Start, &t1, None).unwrap();
    change_task_status(&mut agent, &skip("Not needed."), &t1, None).unwrap();
    assert_eq!(standing(&agent, "T-1").0, "skipped");
    assert_eq!(
        review(&agent, "CR-1").header.status,
        Status::ChangesRequested
    );
    let mut hakan = as_actor(opened(), HAKAN);
    let t2 = crate::reviews::test_support::tid("T-2");
    change_task_status(&mut hakan, &skip("Later."), &t2, None).unwrap();
    assert_eq!(review(&hakan, "CR-1").header.status, Status::Waiting);
    assert_eq!(said(&hakan).len(), 0);
    let mut hakan = as_actor(opened(), HAKAN);
    let block = StatusCommand::Block {
        on: crate::state::blocked_on(Some("user")).unwrap(),
        cause: crate::state::BlockCause::new(Vec::new(), Some(note("Which way?"))).unwrap(),
    };
    change_task_status(&mut hakan, &block, &t1, None).unwrap();
    assert_eq!(standing(&hakan, "T-1").0, "blocked");
    assert_eq!(review(&hakan, "CR-1").header.status, Status::Waiting);
}
