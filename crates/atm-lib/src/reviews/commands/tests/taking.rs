use super::super::super::test_support::{AGENT, HAKAN, as_actor, notes, review, round, tid};
use super::super::{add_round, submit};
use super::{cr1, opened};
use crate::changes::change_task_status;
use crate::project::Project;
use crate::reviews::take_reviews;
use crate::reviews::{Actor, ReviewRef, Status, Verdict};
use crate::state::StatusCommand;

const NEXT: &str = "claude:2";

fn sent_back_and_let_go() -> Project {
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
    change_task_status(&mut agent, &StatusCommand::Start, &tid("T-1"), None).unwrap();
    let release = StatusCommand::Release { handoff: None };
    change_task_status(&mut agent, &release, &tid("T-1"), None).unwrap();
    agent
}

#[test]
fn another_agents_start_takes_the_open_review_and_only_it_adds_the_round() {
    let agent = sent_back_and_let_go();
    assert_eq!(review(&agent, "CR-1").header.worker, None);
    let mut next = as_actor(agent, NEXT);
    change_task_status(&mut next, &StatusCommand::Start, &tid("T-1"), None).unwrap();
    let header = review(&next, "CR-1").header;
    let take = header.worker.clone().expect("taken");
    assert_eq!(
        (header.author, take.by, take.from),
        (
            Some(Actor::from(AGENT)),
            Actor::from(NEXT),
            Some(Actor::from(AGENT))
        )
    );
    assert!(
        notes(&next, "T-1")
            .iter()
            .any(|n| n == "CR-1 taken over by claude:2 from claude:1"),
        "{:?}",
        notes(&next, "T-1")
    );
    let mut old = as_actor(next, AGENT);
    let refused = add_round(&mut old, &cr1(), &round(AGENT)).unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("only CR-1's worker adds its rounds"),
        "{refused}"
    );
    let mut next = as_actor(old, NEXT);
    add_round(&mut next, &cr1(), &round(NEXT)).unwrap();
    assert_eq!(review(&next, "CR-1").header.status, Status::Waiting);
}

#[test]
fn a_persons_start_takes_no_review_and_an_ended_review_is_never_taken() {
    let mut hakan = as_actor(sent_back_and_let_go(), HAKAN);
    change_task_status(&mut hakan, &StatusCommand::Start, &tid("T-1"), None).unwrap();
    assert_eq!(review(&hakan, "CR-1").header.worker, None);
    assert_eq!(taken(&mut hakan, "T-1"), none());
    let mut hakan = as_actor(opened(), HAKAN);
    super::super::close(&mut hakan, &cr1(), "Not needed.", false).unwrap();
    let mut next = as_actor(hakan, NEXT);
    assert_eq!(taken(&mut next, "T-1"), none());
    assert_eq!(review(&next, "CR-1").header.worker, None);
}

#[test]
fn a_take_names_the_reviews_it_took_and_none_already_its_own() {
    let mut next = as_actor(opened(), NEXT);
    assert_eq!(taken(&mut next, "T-1"), vec![cr1()]);
    assert_eq!(taken(&mut next, "T-1"), none());
    assert_eq!(taken(&mut next, "T-2"), none());
}

fn taken(project: &mut Project, task: &str) -> Vec<ReviewRef> {
    take_reviews(project, &tid(task))
        .unwrap()
        .into_iter()
        .map(|a| a.review)
        .collect()
}

fn none() -> Vec<ReviewRef> {
    Vec::new()
}
