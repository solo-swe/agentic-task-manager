use serde_json::json;

use super::{Event, StatusCommand, check, check_open, check_standing_approval, standing_approval};
use crate::Project;
use crate::reviews::test_support::{
    AGENT, HAKAN, LATER, NOW, claim, in_progress, model, new_review, project, project_at, round,
    tasks, tid, with_status,
};
use crate::reviews::{Actor, Status, Verdict, create};
use crate::runtime::MemoryRuntime;
use atm_common::task::NoteText;
use atm_review::code_review::ReviewModel;

fn note() -> NoteText {
    NoteText::try_from("approved in CR-1".to_owned()).unwrap()
}

#[test]
fn an_approval_reaches_a_task_in_progress_the_project_has_and_one_in_to_do_for_a_person() {
    let list = tasks(&[in_progress("T-1"), with_status("T-2", "todo")]);
    let p = project(&list, HAKAN);
    let moves: Vec<StatusCommand> = standing_approval(&note()).to_vec();
    check_standing_approval(&p, &tid("T-1"), &moves).unwrap();
    assert_eq!(
        check_standing_approval(&p, &tid("T-9"), &moves)
            .unwrap_err()
            .to_string(),
        "no task T-9"
    );
    check_standing_approval(&p, &tid("T-2"), &moves).unwrap();
    let agent = project(&list, AGENT);
    let refused = check_standing_approval(&agent, &tid("T-2"), &moves).unwrap_err();
    assert!(
        refused
            .to_string()
            .starts_with("the review's approval can't reach T-2: "),
        "{refused}"
    );
}

#[test]
fn a_decision_on_a_review_naming_a_task_the_project_hasnt_is_refused() {
    let approve = Event::Submit {
        verdict: Verdict::Approve,
        overriding: None,
        also_open: &[],
    };
    let mut p = project(&tasks(&[in_progress("T-1")]), AGENT);
    create(
        &mut p,
        new_review(&["T-1"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    let mut named_gone = model(&p, "CR-1");
    let ReviewModel::Code(code) = &mut named_gone else {
        panic!("CR-1 is a code review")
    };
    code.covers = vec![atm_common::TaskHandle::parse("T-9").unwrap()];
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
    if let ReviewModel::Code(code) = &mut named_gone {
        code.covers = vec![atm_common::TaskHandle::parse("ATM-9").unwrap()];
    }
    let refused = check(&keyed, &named_gone, &approve, &Actor::from(HAKAN)).unwrap_err();
    assert!(
        refused
            .to_string()
            .starts_with("CR-1's decision can't reach its tasks, so it isn't recorded: "),
        "{refused}"
    );
}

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
    let mut p = project(&tasks(&[in_progress("T-1")]), AGENT);
    create(
        &mut p,
        new_review(&["T-1"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    p.decide_with_archive(Project::every_task_and_the_archive, |record, _| {
        record.tasks_mut()[0] = serde_json::from_value(waiting.clone()).unwrap();
        Ok(())
    })
    .unwrap();
    let refused = check(&p, &model(&p, "CR-1"), &Event::Round, &Actor::from(AGENT)).unwrap_err();
    assert!(
        refused
            .to_string()
            .starts_with("CR-1's round can't reach T-1, so it isn't added: "),
        "{refused}"
    );
    p.decide_with_archive(Project::every_task_and_the_archive, |record, _| {
        record.tasks_mut().clear();
        Ok(())
    })
    .unwrap();
    assert!(check(&p, &model(&p, "CR-1"), &Event::Round, &Actor::from(AGENT)).is_ok());
}

#[test]
fn a_reopening_tries_each_task_back_in_review_and_leaves_one_in_progress_or_gone() {
    let done = json!({"id": "T-1", "name": "T-1", "type": "feature", "status": "done", "dependencies": ["T-0"]});
    let mut p = project(&tasks(&[done, in_progress("T-2")]), HAKAN);
    create(
        &mut p,
        new_review(&["T-1", "T-2"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    let mut approved = model(&p, "CR-1");
    approved.data_mut().status = Status::Approved;
    let refused = check(&p, &approved, &Event::Reopen, &Actor::from(HAKAN)).unwrap_err();
    assert!(
        refused
            .to_string()
            .starts_with("CR-1's reopening can't reach T-1, so it isn't recorded: "),
        "{refused}"
    );
    p.decide_with_archive(Project::every_task_and_the_archive, |record, _| {
        record.tasks_mut().remove(0);
        Ok(())
    })
    .unwrap();
    let outcome = check(&p, &approved, &Event::Reopen, &Actor::from(HAKAN)).unwrap();
    assert_eq!(outcome.reopened, []);
}

#[test]
fn a_round_on_a_closed_review_whose_task_was_skipped_is_refused() {
    let mut p = project(
        &tasks(&[with_status("T-1", "skipped"), in_progress("T-2")]),
        HAKAN,
    );
    create(
        &mut p,
        new_review(&["T-1", "T-2"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    let mut closed = model(&p, "CR-1");
    closed.data_mut().status = Status::Closed;
    assert_eq!(
        check(&p, &closed, &Event::Round, &Actor::from(AGENT))
            .unwrap_err()
            .to_string(),
        "CR-1 is closed and its task T-1 was skipped: a person reopens it (atm review reopen)"
    );
    p.decide_with_archive(Project::every_task_and_the_archive, |record, _| {
        record.tasks_mut()[0] = serde_json::from_value(in_progress("T-1")).unwrap();
        Ok(())
    })
    .unwrap();
    let outcome = check(&p, &closed, &Event::Round, &Actor::from(AGENT)).unwrap();
    assert_eq!(outcome.reopened, []);
}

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
