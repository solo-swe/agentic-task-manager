//! What a review's events do to its tasks, checked on a copy, on the in-memory stores: the tasks a review can't reach,
//! a live approval the task table refuses, and the author's own task whose claim ran out, still in progress.

use serde_json::json;

use super::{Event, StatusCommand, check, check_live_approval, check_open, live_approval};
use crate::reviews::test_support::{
    AGENT, HAKAN, LATER, NOW, claim, in_progress, new_review, project, project_at, review, tasks,
    tid, with_status,
};
use crate::reviews::{Actor, Status, Verdict, create};
use crate::runtime::MemoryRuntime;
use atm_common::task::NoteText;

fn note() -> NoteText {
    NoteText::try_from("approved in the live review CR-1".to_owned()).unwrap()
}

/// A task in progress the project has; one in to do too for a person (ATM-1112: an approval that still counts, its
/// claim given back), never for an agent
#[test]
fn an_approval_reaches_a_task_in_progress_the_project_has_and_one_in_to_do_for_a_person() {
    let list = tasks(&[in_progress("T-1"), with_status("T-2", "todo")]);
    let p = project(&list, HAKAN);
    let moves: Vec<StatusCommand> = live_approval(&note()).to_vec();
    check_live_approval(&p, &tid("T-1"), &moves).unwrap();
    assert_eq!(
        check_live_approval(&p, &tid("T-9"), &moves)
            .unwrap_err()
            .to_string(),
        "no task T-9"
    );
    check_live_approval(&p, &tid("T-2"), &moves).unwrap();
    let agent = project(&list, AGENT);
    let refused = check_live_approval(&agent, &tid("T-2"), &moves).unwrap_err();
    assert!(
        refused
            .to_string()
            .starts_with("the live review's approval can't reach T-2: "),
        "{refused}"
    );
}

/// ATM-594: a decision is never recorded without reaching every task its review names: in a project with task keys, a
/// key it doesn't have names none; without keys, an ID it hasn't is no task
#[test]
fn a_decision_on_a_review_naming_a_task_the_project_hasnt_is_refused() {
    let approve = Event::Submit {
        verdict: Verdict::Approve,
        overriding: None,
        also_open: &[],
    };
    let mut p = project(&tasks(&[in_progress("T-1")]), AGENT);
    create(&mut p, new_review(&["T-1"], Status::Waiting, Some(AGENT))).unwrap();
    let mut named_gone = review(&p, "CR-1");
    named_gone.header.tasks = vec![atm_common::TaskHandle::parse("T-9").unwrap()];
    assert_eq!(
        check(&p, &named_gone, &approve, &Actor::from(HAKAN))
            .unwrap_err()
            .to_string(),
        "no task T-9"
    );
    let meta = json!({"format": 2, "key": "ATM", "next_number": 1});
    let keyed =
        atm_db::MemoryStore::new(Vec::new(), Vec::new(), meta.as_object().unwrap()).unwrap();
    let keyed = MemoryRuntime::of(keyed).open("p1");
    named_gone.header.tasks = vec![atm_common::TaskHandle::parse("ATM-9").unwrap()];
    let refused = check(&keyed, &named_gone, &approve, &Actor::from(HAKAN)).unwrap_err();
    assert!(
        refused
            .to_string()
            .starts_with("CR-1's decision can't reach its tasks, so it isn't recorded: "),
        "{refused}"
    );
}

/// The author's own task its lapse sent back, waiting on tasks not done (another project's, unlisted, and one the
/// project hasn't): it can't start again, so a review can't open on it, nor a round take it back
#[test]
fn a_lapsed_task_that_cant_start_again_stops_the_opening_and_the_round() {
    let waiting = json!({"id": "T-1", "name": "T-1", "type": "feature", "status": "todo", "started_by": AGENT,
        "dependencies": ["b-id:0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a01", "T-0"]});
    let p = project(&tasks(std::slice::from_ref(&waiting)), AGENT);
    let refused = check_open(&p, Status::Waiting, &[tid("T-1")]).unwrap_err();
    assert!(
        refused
            .to_string()
            .starts_with("T-1 can't go in review, so the review isn't opened: "),
        "{refused}"
    );
    // A review opened while it was in progress: its round can't take it back
    let mut p = project(&tasks(&[in_progress("T-1")]), AGENT);
    create(&mut p, new_review(&["T-1"], Status::Waiting, Some(AGENT))).unwrap();
    p.change(|work| {
        work.tasks()[0] = serde_json::from_value(waiting.clone()).unwrap();
        Ok(())
    })
    .unwrap();
    let refused = check(&p, &review(&p, "CR-1"), &Event::Round, &Actor::from(AGENT)).unwrap_err();
    assert!(
        refused
            .to_string()
            .starts_with("CR-1's round can't reach T-1, so it isn't added: "),
        "{refused}"
    );
    // The task gone from the project since: the round has nothing of it to move
    p.change(|work| {
        work.tasks().clear();
        Ok(())
    })
    .unwrap();
    assert!(check(&p, &review(&p, "CR-1"), &Event::Round, &Actor::from(AGENT)).is_ok());
}

/// The author's own task whose claim ran out, not yet dropped: still in progress, it goes straight in review, and is
/// one to take back
#[test]
fn the_authors_task_whose_claim_ran_out_still_in_progress_goes_straight_in_review() {
    let claims = json!({"T-1": claim("T-1", AGENT, NOW)});
    let runtime = MemoryRuntime::default().at_iso(LATER);
    let p = project_at(&tasks(&[in_progress("T-1")]), &claims, AGENT, runtime);
    assert_eq!(
        check_open(&p, Status::Waiting, &[tid("T-1")]).unwrap(),
        [tid("T-1")]
    );
}
