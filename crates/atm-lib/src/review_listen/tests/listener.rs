//! Whether anyone listens to an open review (ATM-1157): its listener in each case (watching, away, elsewhere, a
//! person, no one; its worker before its author), the project's unlistened reviews, the line naming them to any agent
//! once each, `watch.orphaned`, and `atm status`'s list.

use std::path::PathBuf;
use std::time::Duration;

use atm_common::Instant;
use atm_db::WatchKey;
use serde_json::json;

use super::super::{
    ReviewListener, inbox, listener, orphan_line_for, reminder, unlistened, watch_state,
};
use crate::project::Project;
use crate::reviews::test_support::{
    AGENT, HAKAN, as_actor, claim, in_progress, model, new_live, new_review, project_at, round,
    tasks,
};
use crate::reviews::{Actor, ReviewRef, Status, close, create, create_live, store};
use crate::runtime::MemoryRuntime;

const NEXT: &str = "claude:2";
const LATER: &str = "2026-05-01T12:00:00Z";

fn refs(list: &[&str]) -> Vec<ReviewRef> {
    list.iter().map(|r| ReviewRef((*r).into())).collect()
}

/// T-1 in progress, the agent's, T-2 another agent's; `claims` held on them
fn project(claims: &serde_json::Value) -> Project {
    let mut theirs = in_progress("T-2");
    theirs["started_by"] = json!("claude:3");
    project_at(
        &tasks(&[in_progress("T-1"), theirs]),
        claims,
        AGENT,
        MemoryRuntime::default().at_iso("2026-05-01T08:00:00Z"),
    )
}

/// `who` has run atm on `p` here: its inbox read, as after each of its commands
fn known(p: &Project, who: &str) {
    inbox(p, &Actor::from(who), true).unwrap();
}

/// `who`'s watch running on `p`
fn watching(p: &Project, who: &str) {
    p.runtime().watch_store().renew_lease(
        &WatchKey {
            project: p.root().map(PathBuf::from),
            agent: Actor::from(who),
        },
        1,
        Instant::real_now() + Duration::from_secs(60),
    );
}

fn listener_of(p: &Project, reference: &str) -> ReviewListener {
    listener(p, model(p, reference).data())
}

#[test]
fn a_reviews_listener_is_its_worker_else_its_author_and_whether_their_watch_runs_as_known_here() {
    let mut p = project(&json!({}));
    create(
        &mut p,
        new_review(&["T-1"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    create(
        &mut p,
        new_review(&["T-2"], Status::Waiting, None),
        &round(HAKAN),
    )
    .unwrap();
    create(
        &mut p,
        new_review(&[], Status::Waiting, Some(HAKAN)),
        &round(HAKAN),
    )
    .unwrap();
    let agent = || Actor::from(AGENT);
    // Never seen here: on another clone, perhaps
    assert_eq!(listener_of(&p, "CR-1"), ReviewListener::Elsewhere(agent()));
    assert!(!listener_of(&p, "CR-1").unheard());
    known(&p, AGENT);
    assert_eq!(listener_of(&p, "CR-1"), ReviewListener::Away(agent()));
    watching(&p, AGENT);
    assert_eq!(listener_of(&p, "CR-1"), ReviewListener::Watching(agent()));
    assert_eq!(listener_of(&p, "CR-2"), ReviewListener::NoOne);
    assert_eq!(
        listener_of(&p, "CR-3"),
        ReviewListener::Person(Actor::from(HAKAN))
    );
    // Taken over: its worker answers it, not its author
    let taken = model(&p, "CR-1");
    let take = taken
        .data()
        .taken_by(&Actor::from(NEXT), taken.data().updated);
    atm_review::records::change_data(&mut *store(&p).unwrap(), &taken, |data| {
        data.worker = Some(take);
    })
    .unwrap();
    assert_eq!(
        listener_of(&p, "CR-1"),
        ReviewListener::Elsewhere(Actor::from(NEXT))
    );
    assert_eq!(ReviewListener::NoOne.actor(), None);
    assert_eq!(listener_of(&p, "CR-1").actor(), Some(&Actor::from(NEXT)));
}

/// The open reviews no one listens to, by number: no one answering, or an agent away; not a watching one, one
/// elsewhere, a person's, a live one or an ended one. `atm status` lists them too
#[test]
fn unlistened_reviews_are_the_open_ones_no_one_answers_or_whose_agent_is_away() {
    let mut p = project(&json!({}));
    create(
        &mut p,
        new_review(&["T-1"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    create(
        &mut p,
        new_review(&["T-2"], Status::Waiting, None),
        &round(HAKAN),
    )
    .unwrap();
    create(
        &mut p,
        new_review(&[], Status::Waiting, Some(NEXT)),
        &round(NEXT),
    )
    .unwrap();
    create(
        &mut p,
        new_review(&[], Status::Waiting, Some(HAKAN)),
        &round(HAKAN),
    )
    .unwrap();
    create(
        &mut p,
        new_review(&[], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    create_live(&mut p, new_live(AGENT)).unwrap();
    close(&mut p, &ReviewRef("CR-5".into()), "Not needed.", false).unwrap();
    known(&p, AGENT);
    let found: Vec<ReviewRef> = unlistened(&p)
        .unwrap()
        .into_iter()
        .map(|(review, _)| review.identity().reference.clone())
        .collect();
    assert_eq!(found, refs(&["CR-1", "CR-2"]));
    assert_eq!(
        crate::status::glance(&p).unwrap().unlistened,
        refs(&["CR-1", "CR-2"])
    );
    watching(&p, AGENT);
    assert_eq!(
        crate::status::glance(&p).unwrap().unlistened,
        refs(&["CR-2"])
    );
}

/// Q4: any agent is told of the project's unlistened reviews it may take, each once; not its own, not one whose task
/// another agent holds; `watch.orphaned` lists them whether or not its watch runs
#[test]
fn every_agent_is_told_once_of_the_reviews_no_one_listens_to_that_it_may_take() {
    let mut p = project(&json!({"T-2": claim("T-2", "claude:3", LATER)}));
    create(
        &mut p,
        new_review(&["T-1"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    known(&p, AGENT);
    // CR-2 of T-2, a draft by the agent holding T-2's claim (still in progress), away
    let mut theirs = as_actor(p, "claude:3");
    create(
        &mut theirs,
        new_review(&["T-2"], Status::Draft, Some("claude:3")),
        &round("claude:3"),
    )
    .unwrap();
    known(&theirs, "claude:3");
    let next = as_actor(theirs, NEXT);
    let me = Actor::from(NEXT);
    assert_eq!(watch_state(&next, &me).unwrap().orphaned, refs(&["CR-1"]));
    assert_eq!(
        reminder(&next, &me),
        ["CR-1 has no one listening: `atm review adopt CR-1` if its task is yours to take"]
    );
    assert_eq!(reminder(&next, &me), Vec::<String>::new(), "once");
    watching(&next, NEXT);
    assert_eq!(
        watch_state(&next, &me).unwrap().orphaned,
        refs(&["CR-1"]),
        "its watch running"
    );
    // Its own aren't orphans: the reminder to watch covers them
    let agent = as_actor(next, AGENT);
    assert_eq!(
        watch_state(&agent, &Actor::from(AGENT)).unwrap().orphaned,
        Vec::new()
    );
}

#[test]
fn the_orphan_line_names_only_what_it_has_not_named() {
    assert_eq!(orphan_line_for(&[], &[]), None);
    assert_eq!(orphan_line_for(&refs(&["CR-1"]), &refs(&["CR-1"])), None);
    let (line, named) =
        orphan_line_for(&refs(&["CR-1", "CR-2", "CR-3"]), &refs(&["CR-2"])).unwrap();
    assert_eq!(
        line,
        "CR-1, CR-3 have no one listening: `atm review adopt <review>` for one whose task is yours to take, or `atm \
         review adopt --orphaned` for all of them"
    );
    assert_eq!(named, refs(&["CR-1", "CR-3"]));
}
