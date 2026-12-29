use atm_lib::lifecycle::{Event, Outcome, can, check};
use atm_lib::reviews::{ReviewStore, Status, Verdict};
use atm_lib::state::{Command, StatusCommand};

use crate::fixtures::{
    dir, drop_task, lapse, open_review, project, project_of, reopen, round, task, tid,
};

fn sent_back_then_lapsed(root: &std::path::Path) -> atm_lib::reviews::ReviewHeader {
    let mut agent = project(root, "claude:1");
    let header = open_review(&mut agent, &["T-1"]);
    let mut hakan = reopen(root, "Hakan");
    atm_lib::reviews::submit(
        &mut hakan,
        &header.reference,
        Verdict::RequestChanges,
        Some("Fix it."),
        None,
    )
    .unwrap();
    let mut agent = reopen(root, "claude:1");
    atm_lib::changes::change_task_status(&mut agent, &StatusCommand::Start, &tid("T-1"), None)
        .unwrap();
    lapse(&mut agent, "T-1");
    assert_eq!(task(&agent, "T-1")["status"], "todo");
    header
}

#[test]
fn a_round_takes_the_authors_lapsed_task_back_before_it_goes_in_review() {
    let dir = dir();
    let header = sent_back_then_lapsed(&dir.0);
    let agent = reopen(&dir.0, "claude:1");
    let review = review_of(&agent, &header.reference);
    let outcome = check(&agent, &review, &Event::Round, &"claude:1".into()).unwrap();
    assert_eq!(outcome.take_back, [tid("T-1")]);
    assert_eq!(task(&agent, "T-1")["status"], "todo");
    let mut agent = reopen(&dir.0, "claude:1");
    atm_lib::reviews::add_round(&mut agent, &header.reference, &round()).unwrap();
    let t = task(&reopen(&dir.0, "claude:1"), "T-1");
    assert_eq!(
        (t["status"].as_str(), t["review_state"].as_str()),
        (Some("in_review"), Some("waiting"))
    );
    assert!(
        t["notes"]
            .to_string()
            .contains("round 2 (its claim had lapsed: taken back for this round)"),
        "{}",
        t["notes"]
    );
    assert_eq!(
        review_of(&agent, &header.reference).data().status,
        Status::Waiting
    );
}

#[test]
fn opening_a_review_takes_back_a_task_its_real_lapse_sent_to_to_do() {
    let dir = dir();
    let tasks =
        serde_json::json!([{ "id": "T-1", "name": "One", "type": "feature", "status": "todo" }]);
    let mut agent = project_of(&dir.0, "claude:1", &tasks, &serde_json::json!({}));
    atm_lib::changes::change_task_status(&mut agent, &StatusCommand::Start, &tid("T-1"), None)
        .unwrap();
    lapse(&mut agent, "T-1");
    assert!(task(&agent, "T-1").get("started_by").is_none());
    crate::fixtures::waiting(&mut agent, &["T-1"]).unwrap();
    assert_eq!(
        task(&reopen(&dir.0, "claude:1"), "T-1")["status"],
        "in_review"
    );
    let dir = crate::fixtures::dir();
    let mut other = project_of(&dir.0, "claude:2", &tasks, &serde_json::json!({}));
    atm_lib::changes::change_task_status(&mut other, &StatusCommand::Start, &tid("T-1"), None)
        .unwrap();
    lapse(&mut other, "T-1");
    let mut agent = reopen(&dir.0, "claude:1");
    assert!(crate::fixtures::waiting(&mut agent, &["T-1"]).is_err());
}

#[test]
fn a_round_takes_back_only_the_authors_own_task() {
    let dir = dir();
    let header = sent_back_then_lapsed(&dir.0);
    let other = reopen(&dir.0, "claude:2");
    let review = review_of(&other, &header.reference);
    let mut by_other = round();
    by_other.by = "claude:2".into();
    assert!(check(&other, &review, &Event::Round, &by_other.by).is_err());
    assert_eq!(task(&other, "T-1")["status"], "todo");
}

#[test]
fn tasks_added_to_a_waiting_review_are_checked_first_and_a_refusal_writes_nothing() {
    let dir = dir();
    let tasks = serde_json::json!([
        { "id": "T-1", "name": "One", "type": "feature", "status": "in_progress", "started_by": "claude:1" },
        { "id": "T-2", "name": "Two", "type": "feature", "status": "in_progress", "started_by": "claude:1" },
        { "id": "T-3", "name": "Three", "type": "feature", "status": "blocked" },
    ]);
    let mut agent = project_of(&dir.0, "claude:1", &tasks, &serde_json::json!({}));
    let header = open_review(&mut agent, &["T-1"]);
    let refused = atm_lib::reviews::set_tasks(
        &mut agent,
        &header.reference,
        &[
            atm_common::TaskHandle::parse("T-2").unwrap(),
            atm_common::TaskHandle::parse("T-3").unwrap(),
        ],
        &[],
    )
    .unwrap_err();
    assert!(refused.to_string().contains("it is blocked"), "{refused}");
    let agent = reopen(&dir.0, "claude:1");
    assert_eq!(
        atm_review::wire::header(&review_of(&agent, &header.reference)).tasks,
        ["T-1"].map(|t| atm_common::TaskHandle::parse(t).unwrap())
    );
    assert_eq!(task(&agent, "T-2")["status"], "in_progress");
    assert!(task(&agent, "T-2").get("code_reviews").is_none());
    let mut agent = reopen(&dir.0, "claude:1");
    atm_lib::reviews::set_tasks(
        &mut agent,
        &header.reference,
        &[atm_common::TaskHandle::parse("T-2").unwrap()],
        &[],
    )
    .unwrap();
    let t = task(&reopen(&dir.0, "claude:1"), "T-2");
    assert_eq!(t["status"], "in_review");
}

#[test]
fn an_approval_that_cant_reach_its_task_writes_nothing() {
    let dir = dir();
    let tasks = serde_json::json!([
        { "id": "T-1", "name": "One", "type": "feature", "status": "blocked" },
    ]);
    let project = project_of(&dir.0, "claude:1", &tasks, &serde_json::json!({}));
    let note = "approved in CR-1".try_into().unwrap();
    let moves = atm_lib::lifecycle::standing_approval(&note);
    assert!(atm_lib::lifecycle::check_standing_approval(&project, &tid("T-1"), &moves).is_err());
    assert_eq!(task(&project, "T-1")["status"], "blocked");
}

fn review_of(
    project: &atm_lib::Project,
    reference: &atm_lib::reviews::ReviewRef,
) -> atm_review::code_review::ReviewModel {
    atm_lib::reviews::store(project)
        .unwrap()
        .review(reference)
        .unwrap()
}

#[test]
fn check_says_what_a_decision_does_to_the_review_and_its_tasks_and_writes_nothing() {
    let dir = dir();
    let mut project = project(&dir.0, "claude:1");
    let header = open_review(&mut project, &["T-1"]);
    let hakan = reopen(&dir.0, "Hakan");
    let review = review_of(&hakan, &header.reference);
    let approve = Event::Submit {
        verdict: Verdict::Approve,
        overriding: None,
        also_open: &[],
    };
    let outcome = check(&hakan, &review, &approve, &"Hakan".into()).unwrap();
    assert_eq!(
        outcome,
        Outcome {
            review: Some(Status::Approved),
            tasks: vec![(tid("T-1"), Command::Approve)],
            named: vec![tid("T-1")],
            take_back: vec![],
            reopened: vec![],
        }
    );
    assert_eq!(
        review_of(&hakan, &header.reference).data().status,
        Status::Waiting
    );
    assert_eq!(task(&hakan, "T-1")["review_state"], "waiting");
    let refused = check(&project, &review, &approve, &"claude:1".into()).unwrap_err();
    assert!(
        refused.to_string().contains("is decided by its reviewers"),
        "{refused}"
    );
}

#[test]
fn can_answers_each_action_the_page_offers_with_why_not() {
    let dir = dir();
    let mut project = project(&dir.0, "claude:1");
    let header = open_review(&mut project, &["T-1"]);
    let hakan = reopen(&dir.0, "Hakan");
    let answers = can(&hakan, &header.reference, &"Hakan".into(), &[]).unwrap();
    for action in ["approve", "request_changes", "comment", "close"] {
        assert!(answers[action].is_ok(), "{action}: {:?}", answers[action]);
    }
    assert!(
        answers["round"]
            .as_ref()
            .unwrap_err()
            .to_string()
            .contains("author adds its rounds")
    );
    assert!(
        answers["reopen"]
            .as_ref()
            .unwrap_err()
            .to_string()
            .contains("can't be reopened")
    );
    let drafted = can(
        &hakan,
        &header.reference,
        &"Hakan".into(),
        &["d1 (your draft)".to_string()],
    )
    .unwrap();
    assert!(
        drafted["approve"]
            .as_ref()
            .unwrap_err()
            .to_string()
            .contains("comments are open: d1 (your draft)")
    );
    assert!(drafted["request_changes"].is_ok());
    atm_lib::review_requests::add_comment(
        &hakan,
        &header.reference,
        atm_lib::review_requests::NewComment {
            path: None,
            lines: None,
            side: atm_lib::reviews::Side::default(),
            quote: None,
            round: None,
            body: "Why?".into(),
        },
    )
    .unwrap();
    let with_comment = can(&hakan, &header.reference, &"Hakan".into(), &[]).unwrap();
    assert!(
        with_comment["approve"]
            .as_ref()
            .unwrap_err()
            .to_string()
            .contains("comments are open")
    );
    assert!(with_comment["request_changes"].is_ok());
    let agent = can(&project, &header.reference, &"claude:1".into(), &[]).unwrap();
    assert!(
        agent["reopen"]
            .as_ref()
            .unwrap_err()
            .to_string()
            .contains("reopened by a person")
    );
}

#[test]
fn closing_moves_no_task_unless_it_rejects_them_and_then_reaches_each_first() {
    let dir = dir();
    let mut project = project(&dir.0, "claude:1");
    let header = open_review(&mut project, &["T-1"]);
    drop_task(&mut project, "T-1");
    let hakan = reopen(&dir.0, "Hakan");
    let review = review_of(&hakan, &header.reference);
    let refused = check(
        &hakan,
        &review,
        &Event::Close { reject: true },
        &"Hakan".into(),
    )
    .unwrap_err();
    assert!(refused.to_string().contains("T-1"), "{refused}");
    let mut closing = reopen(&dir.0, "Hakan");
    assert!(atm_lib::reviews::close(&mut closing, &header.reference, "no", true).is_err());
    assert_eq!(
        review_of(&hakan, &header.reference).data().status,
        Status::Waiting
    );
    let outcome = check(
        &hakan,
        &review,
        &Event::Close { reject: false },
        &"Hakan".into(),
    )
    .unwrap();
    assert_eq!(
        (outcome.review, outcome.tasks.len()),
        (Some(Status::Closed), 0)
    );
    atm_lib::reviews::close(&mut closing, &header.reference, "", false).unwrap();
    assert_eq!(
        review_of(&hakan, &header.reference).data().status,
        Status::Closed
    );
}
