//! A review's tasks: what opening a review waiting on its reviewers does to each kind of task, linking and unlinking,
//! which tasks a review asks into review, and whose change a review is.

use atm_common::{Kind, ReviewState};
use serde_json::json;

use super::super::test_support::{
    AGENT, HAKAN, LATER, NOW, claim, in_progress, new_review, project, project_at, round, task,
    tasks, with_status,
};
use super::{Opening, agent_of_tasks, asked_into_review, link, openings};
use crate::project::Project;
use crate::reviews::{Status, create};
use crate::runtime::MemoryRuntime;

fn ids(list: &[&str]) -> Vec<atm_common::TaskId> {
    super::super::test_support::tids(list)
}

/// §3.5: the agent at work in a project's folder is the one whose claim names that folder as its worktree; a person's
/// claim there, or an agent's elsewhere, is none
#[test]
fn the_agent_at_work_is_the_one_whose_claim_is_in_this_folder() {
    let dir = atm_common::test_dir::TestDir::new();
    let task_dir = dir.path().join(atm_common::TASK_DIR);
    std::fs::create_dir_all(&task_dir).unwrap();
    std::fs::write(
        task_dir.join("tasks.json"),
        json!({"meta": {}, "tasks": [in_progress("T-1"), in_progress("T-2")]}).to_string(),
    )
    .unwrap();
    let here = dir.path().display().to_string();
    let held = |task: &str, agent: &str, worktree: &str| {
        let mut held = claim(task, agent, LATER);
        held["worktree"] = json!(worktree);
        held
    };
    let open = |claims: serde_json::Value| {
        std::fs::write(
            task_dir.join("claims-store.json"),
            json!({"claims": claims}).to_string(),
        )
        .unwrap();
        MemoryRuntime::default()
            .at_iso(NOW)
            .with_state_dir(dir.path())
            .runtime()
            .open_project(&atm_common::ProjectAddress::of_folder(dir.path()))
            .unwrap()
    };
    let p = open(json!({
        "T-1": held("T-1", "claude:elsewhere", "/some/other/copy"),
        "T-2": held("T-2", AGENT, &here)
    }));
    assert_eq!(
        super::agent_at_work(&p).map(|a| a.to_string()).as_deref(),
        Some(AGENT)
    );
    let p = open(json!({"T-1": held("T-1", HAKAN, &here)}));
    assert_eq!(super::agent_at_work(&p), None);
    // A project in memory has no folder to be at work in
    assert_eq!(super::agent_at_work(&project(&tasks(&[]), HAKAN)), None);
}

fn opening_of(p: &Project, id: &str) -> atm_common::Result<Opening> {
    openings(p, &ids(&[id])).map(|o| o[0])
}

/// A review never names an item of a collection without reviews (the inbox, ADR-019)
#[test]
fn a_review_of_a_collection_without_reviews_is_refused() {
    let meta = json!({"collection": "inbox"});
    let store = atm_db::MemoryStore::new(
        vec![serde_json::from_value(json!({"id": "T-1", "status": "created"})).unwrap()],
        Vec::new(),
        &serde_json::from_value(meta).unwrap(),
    )
    .unwrap();
    let p = MemoryRuntime::of(store)
        .open("p1")
        .with_actor(Some(HAKAN.into()));
    assert_eq!(
        opening_of(&p, "T-1").unwrap_err(),
        atm_common::Error::Refused("the inbox has no code reviews".into())
    );
}

#[test]
fn a_task_in_progress_goes_in_review_and_one_in_review_is_linked_as_it_is() {
    let p = project(
        &tasks(&[in_progress("T-1"), with_status("T-2", "in_review")]),
        AGENT,
    );
    assert_eq!(
        openings(&p, &ids(&["T-1", "T-2"])).unwrap(),
        [Opening::Review, Opening::Link]
    );
    assert_eq!(openings(&p, &[]).unwrap(), []);
}

#[test]
fn the_authors_own_lapsed_claim_takes_its_task_back() {
    // Run out, not yet dropped: still in progress
    let lapsing = json!({"T-1": claim("T-1", AGENT, "2026-05-01T07:00:00Z")});
    let p = project_at(
        &tasks(&[in_progress("T-1")]),
        &lapsing,
        AGENT,
        MemoryRuntime::default().at_iso(NOW),
    );
    assert_eq!(opening_of(&p, "T-1").unwrap(), Opening::TakeBack);
    // Dropped: to do, its lapse's note saying whose it was
    let lapsed = json!({"id": "T-1", "name": "T-1", "type": "feature", "status": "todo",
        "notes": [{"kind": "failure", "text": format!("lease expired ({AGENT})")}]});
    let p = project(&tasks(&[lapsed]), AGENT);
    assert_eq!(opening_of(&p, "T-1").unwrap(), Opening::TakeBack);
}

#[test]
fn each_task_that_cant_follow_the_review_says_what_to_do_instead() {
    let held = json!({"T-1": claim("T-1", "claude:2", LATER)});
    let p = project_at(
        &tasks(&[
            in_progress("T-1"),
            with_status("T-2", "todo"),
            with_status("T-3", "blocked"),
            with_status("T-4", "done"),
            with_status("T-5", "skipped"),
        ]),
        &held,
        AGENT,
        MemoryRuntime::default().at_iso(NOW),
    );
    // Another agent's claim informs, never refuses (ATM-1161): its task goes into review, taken over
    assert_eq!(opening_of(&p, "T-1").unwrap(), Opening::Review);
    for (id, says) in [
        (
            "T-2",
            "it is to do, and you didn't start it. Start it first (atm task state T-2 in_progress)",
        ),
        (
            "T-3",
            "it is blocked. Its question is answered first (atm task state T-3 todo --answer '…')",
        ),
        (
            "T-4",
            "it is done. Reopen it (atm task state T-4 todo) to review new work on it",
        ),
        (
            "T-5",
            "it is skipped. Reopen it (atm task state T-5 todo) to review new work on it",
        ),
    ] {
        let message = opening_of(&p, id).unwrap_err().to_string();
        assert!(
            message.starts_with(&format!("can't open a review of {id}: ")),
            "{message}"
        );
        assert!(message.contains(says), "{id}: {message}");
    }
    assert_eq!(
        opening_of(&p, "T-9").unwrap_err().to_string(),
        "no task T-9"
    );
}

#[test]
fn a_task_another_open_review_waits_on_gets_a_round_there_instead() {
    let mut p = project(&tasks(&[in_progress("T-1")]), AGENT);
    create(
        &mut p,
        new_review(&["T-1"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    assert_eq!(
        opening_of(&p, "T-1").unwrap_err().to_string(),
        "can't open a review of T-1: CR-1 already waits on it. Add a round to it instead (atm review round CR-1)"
    );
    // A draft or a live review waits on no one: linked beside it
    let mut p = project(&tasks(&[in_progress("T-1")]), AGENT);
    create(
        &mut p,
        new_review(&["T-1"], Status::Draft, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    let mut task_in_review = task(&p, "T-1");
    task_in_review["status"] = json!("in_review");
    let mut q = project(&tasks(&[task_in_review]), AGENT);
    create(
        &mut q,
        new_review(&[], Status::Draft, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    assert_eq!(opening_of(&q, "T-1").unwrap(), Opening::Link);
}

#[test]
fn links_are_added_once_and_removed_and_the_last_one_leaves_no_list() {
    let mut p = project(&tasks(&[in_progress("T-1"), in_progress("T-2")]), HAKAN);
    let header = create(
        &mut p,
        new_review(&[], Status::Draft, Some(HAKAN)),
        &round(HAKAN),
    )
    .unwrap();
    let entry = json!({"id": header.id.0, "ref": "CR-1"});
    link(&mut p, &header, &ids(&["T-1"]), true).unwrap();
    link(&mut p, &header, &ids(&["T-1"]), true).unwrap();
    assert_eq!(task(&p, "T-1")["code_reviews"], json!([entry]));
    assert_eq!(task(&p, "T-2").get("code_reviews"), None);
    link(&mut p, &header, &ids(&["T-1"]), false).unwrap();
    assert_eq!(task(&p, "T-1").get("code_reviews"), None);
    // Nothing to link: nothing changes
    link(&mut p, &header, &[], true).unwrap();
}

#[test]
fn a_task_in_progress_or_sent_back_goes_in_review_when_asked() {
    assert!(asked_into_review(Kind::Active, None));
    assert!(asked_into_review(
        Kind::Review,
        Some(ReviewState::ChangesRequested)
    ));
    for (kind, state) in [
        (Kind::Review, Some(ReviewState::Waiting)),
        (Kind::Review, Some(ReviewState::Approved)),
        (Kind::Review, None),
        (Kind::Todo, None),
        (Kind::Blocked, None),
        (Kind::Done, None),
    ] {
        assert!(!asked_into_review(kind, state), "{kind:?} {state:?}");
    }
}

#[test]
fn a_reviews_change_is_the_agents_that_started_its_first_task() {
    let p = project(
        &tasks(&[
            with_status("T-1", "in_progress"),
            json!({"id": "T-2", "name": "T-2", "type": "feature", "status": "in_progress", "started_by": HAKAN}),
            in_progress("T-3"),
        ]),
        HAKAN,
    );
    assert_eq!(
        agent_of_tasks(&p, &ids(&["T-1", "T-2", "T-3"])).unwrap(),
        AGENT
    );
    assert_eq!(
        agent_of_tasks(&p, &ids(&["T-1", "T-2"])),
        None,
        "a person's, or nobody's"
    );
    assert_eq!(agent_of_tasks(&p, &ids(&["T-9"])), None);
}
