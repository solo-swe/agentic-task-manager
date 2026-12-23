//! ATM-1156 (docs/review-ownership-design.md §2.2): `atm review adopt`, and `--orphaned`. The taker answers the review
//! from then on, a note on its tasks says so, the one it was taken from is told (at once while it listens), and the
//! taker's watch starts the review where theirs was.

use std::path::PathBuf;

use atm_common::Instant;
use atm_db::WatchKey;
use serde_json::json;

use super::super::test_support::{
    AGENT, HAKAN, LATER, NOW, as_actor, claim, in_progress, new_live, new_review, notes,
    project_at, remark_in, review, round, tasks,
};
use super::super::{close, create, create_live, store};
use super::{Adoption, adopt, adopt_orphaned};
use crate::project::Project;
use crate::review_listen::{ReviewEvent, ReviewListener, inbox};
use crate::reviews::{Actor, ReviewRef, Status};
use crate::runtime::MemoryRuntime;

const NEXT: &str = "claude:2";
const OTHER: &str = "claude:3";

fn cr(n: u32) -> ReviewRef {
    ReviewRef(format!("CR-{n}"))
}

/// T-1 and T-2 in progress, the agent's, T-3 another agent's, the claims `claims`; CR-1 of T-1 waiting, by the agent
fn opened_with(claims: &serde_json::Value) -> Project {
    let mut theirs = in_progress("T-3");
    theirs["started_by"] = json!(OTHER);
    let list = tasks(&[in_progress("T-1"), in_progress("T-2"), theirs]);
    let mut p = project_at(&list, claims, AGENT, MemoryRuntime::default().at_iso(NOW));
    create(
        &mut p,
        new_review(&["T-1"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    // As after each of its commands, the agent's inbox read: it is known here
    assert_eq!(told(&p, AGENT), Vec::new());
    p
}

fn opened() -> Project {
    opened_with(&json!({}))
}

/// `who`'s watch running on `project`
fn listening(project: &Project, who: &str) {
    project.runtime().watch_store().renew_lease(
        &key(project, who),
        1,
        Instant::real_now() + std::time::Duration::from_secs(60),
    );
}

fn key(project: &Project, who: &str) -> WatchKey {
    WatchKey {
        project: project.root().map(PathBuf::from),
        agent: Actor::from(who),
    }
}

/// What `who`'s inbox tells now, read
fn told(project: &Project, who: &str) -> Vec<ReviewEvent> {
    inbox(project, &Actor::from(who), true).unwrap()
}

#[test]
fn a_person_adopts_a_review_from_an_agent_away_and_its_task_notes_it() {
    let mut hakan = as_actor(opened(), HAKAN);
    let adopted = adopt(&mut hakan, &cr(1)).unwrap();
    assert_eq!(
        adopted,
        Adoption {
            review: cr(1),
            from: ReviewListener::Away(Actor::from(AGENT)),
        }
    );
    let take = review(&hakan, "CR-1").header.worker.expect("taken");
    assert_eq!(
        (take.by, take.from, take.at),
        (
            Actor::from(HAKAN),
            Some(Actor::from(AGENT)),
            Instant::parse(NOW).unwrap()
        )
    );
    assert!(notes(&hakan, "T-1").contains(&"CR-1 taken over by Hakan from claude:1".to_owned()));
    // Again: it is theirs already
    let again = adopt(&mut hakan, &cr(1)).unwrap_err();
    assert_eq!(again.to_string(), "CR-1 is yours already");
}

/// Q2: a worker that still listens doesn't stop the take; it is said, and it is told at once
#[test]
fn adopting_from_a_worker_that_listens_is_allowed_said_and_told() {
    let agent = opened();
    // The agent has read everything so far
    assert_eq!(told(&agent, AGENT), Vec::new());
    listening(&agent, AGENT);
    let mut next = as_actor(agent, NEXT);
    let adopted = adopt(&mut next, &cr(1)).unwrap();
    assert_eq!(adopted.from, ReviewListener::Watching(Actor::from(AGENT)));
    let events = told(&next, AGENT);
    assert_eq!(
        events.iter().map(ReviewEvent::line).collect::<Vec<_>>(),
        ["CR-1 (T-1): taken over by claude:2"]
    );
    // Told once
    assert_eq!(told(&next, AGENT), Vec::new());
    // The taker isn't told of its own take
    assert_eq!(told(&next, NEXT), Vec::new());
}

/// The taker's watch starts the review where the old worker's was: what came since the old worker last read is told
#[test]
fn the_read_position_carries_over_so_the_taker_hears_what_came_since() {
    let agent = opened();
    // The agent's inbox reads from here, and the next session's
    assert_eq!(told(&agent, AGENT), Vec::new());
    assert_eq!(told(&agent, NEXT), Vec::new());
    remark_in(
        &mut *store(&agent).unwrap(),
        &cr(1),
        "Read this one.",
        HAKAN,
    );
    // The agent reads the first comment, then the second comes while it doesn't
    assert_eq!(told(&agent, AGENT).len(), 1);
    remark_in(&mut *store(&agent).unwrap(), &cr(1), "Not read yet.", HAKAN);
    let mut next = as_actor(agent, NEXT);
    adopt(&mut next, &cr(1)).unwrap();
    let bodies: Vec<String> = told(&next, NEXT)
        .into_iter()
        .filter_map(|e| match e {
            ReviewEvent::Comment(c) => Some(c.body),
            _ => None,
        })
        .collect();
    assert_eq!(bodies, ["Not read yet."]);
}

#[test]
fn a_live_or_ended_review_is_never_adopted() {
    let mut p = opened();
    create_live(&mut p, new_live(AGENT)).unwrap();
    let mut hakan = as_actor(p, HAKAN);
    let live = adopt(&mut hakan, &cr(2)).unwrap_err();
    assert!(live.to_string().contains("CR-2 is a live review"), "{live}");
    close(&mut hakan, &cr(1), "Not needed.", false).unwrap();
    let ended = adopt(&mut hakan, &cr(1)).unwrap_err();
    assert_eq!(
        ended.to_string(),
        "CR-1 is closed: an ended review has nothing left to answer"
    );
    assert!(adopt(&mut hakan, &cr(9)).is_err());
    assert_eq!(review(&hakan, "CR-1").header.worker, None);
}

/// `--orphaned`: the open reviews no one listens to whose tasks no one else holds, oldest first; none is no error
#[test]
fn orphaned_takes_the_reviews_no_one_listens_to_whose_tasks_are_free() {
    // T-3 held by another agent's live claim
    let mut p = opened_with(&json!({"T-3": claim("T-3", OTHER, LATER)}));
    // CR-2 of T-2, its author listening; CR-3 of T-3, held (a draft: its task stays in progress, claimed); CR-4 of no
    // task, its author away
    create(
        &mut p,
        new_review(&["T-2"], Status::Waiting, Some(OTHER)),
        &round(OTHER),
    )
    .unwrap();
    create(
        &mut p,
        new_review(&["T-3"], Status::Draft, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    create(
        &mut p,
        new_review(&[], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    listening(&p, OTHER);
    let mut next = as_actor(p, NEXT);
    let taken: Vec<ReviewRef> = adopt_orphaned(&mut next)
        .unwrap()
        .into_iter()
        .map(|a| a.review)
        .collect();
    assert_eq!(taken, [cr(1), cr(4)]);
    assert_eq!(adopt_orphaned(&mut next).unwrap(), Vec::new());
    assert_eq!(review(&next, "CR-2").header.worker, None);
    assert_eq!(review(&next, "CR-3").header.worker, None);
}
