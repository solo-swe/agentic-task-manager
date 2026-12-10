//! A task view as it is served: the facts that always apply, the ones left out when they don't, in their order.

use serde_json::json;

use crate::foreign::{ForeignTask, ForeignTaskState, ForeignTasks};

use super::*;
use crate::waiting::WaitParty;
use crate::work::Span;

/// Facts with only what always applies
fn least() -> DerivedFacts {
    DerivedFacts {
        kind: None,
        work: None,
        sprint: None,
        carried: 0,
        in_closed_sprint: false,
        resolution: None,
        required_by: Vec::new(),
        related_by: Vec::new(),
        duplicated_by: Vec::new(),
        ready: false,
        waiting_for: Vec::new(),
        problems: None,
        waiting_on: None,
        priority: "p2".into(),
        effective_review: "human".into(),
        effective_release: None,
        stage: None,
        archived: false,
        foreign: ForeignTasks::default(),
        waiting: None,
        needs_you: None,
        agent_work: true,
        review: None,
        review_statuses: CodeReviewStatuses::default(),
    }
}

#[test]
fn what_doesnt_apply_is_left_out_and_what_always_does_is_there() {
    let task = serde_json::from_value::<Task>(json!({"id": "T-1", "key": "ATM-1"})).unwrap();
    let view = TaskView {
        task,
        derived: least(),
    };
    assert_eq!(view.id(), Some("T-1"));
    assert_eq!(
        serde_json::to_string(&view).unwrap(),
        r#"{"task":{"id":"T-1","key":"ATM-1"},"derived":{"ready":false,"waiting_for":[],"priority":"p2","effective_review":"human","archived":false,"agent_work":true}}"#
    );
}

#[test]
fn every_fact_is_served_in_its_order() {
    let mut statuses = CodeReviewStatuses::default();
    statuses.insert("r1", "waiting");
    let mut foreign = ForeignTasks::default();
    let p = atm_common::ProjectUid::parse("p").unwrap();
    foreign.insert(
        atm_common::ForeignReference::of(&p, "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a01").unwrap(),
        ForeignTask {
            project: p,
            state: ForeignTaskState::Unregistered,
        },
    );
    let facts = DerivedFacts {
        kind: Some(Kind::Review),
        work: Some(Work {
            spans: vec![Span {
                from: atm_common::Instant::EPOCH,
                to: atm_common::Instant::from_unix_seconds(60),
                by: None,
            }],
            live: false,
        }),
        sprint: Some("S1".into()),
        carried: 2,
        in_closed_sprint: true,
        resolution: Some("done".into()),
        required_by: vec!["T-2".into()],
        related_by: vec!["T-3".into()],
        duplicated_by: vec!["T-4".into()],
        ready: false,
        waiting_for: vec!["T-5".into()],
        problems: Some(vec!["bad".into()]),
        waiting_on: Some("user".into()),
        priority: "p1".into(),
        effective_review: "agent".into(),
        effective_release: Some("1.0".into()),
        stage: Some("review"),
        archived: true,
        foreign,
        waiting: Some(WaitState {
            on: WaitParty::Reviewer,
            since: None,
            questions: Vec::new(),
        }),
        needs_you: Some(UserNeed::Review),
        agent_work: false,
        review: Some(ReviewLink {
            link: Box::new(atm_common::task::CodeReviewLink::new("r1", "CR-1")),
            status: Some("waiting"),
        }),
        review_statuses: statuses,
    };
    let served = json!(facts);
    let keys: Vec<&str> = served
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        [
            "kind",
            "work",
            "sprint",
            "carried",
            "in_closed_sprint",
            "resolution",
            "required_by",
            "related_by",
            "duplicated_by",
            "ready",
            "waiting_for",
            "problems",
            "waiting_on",
            "priority",
            "effective_review",
            "effective_release",
            "stage",
            "archived",
            "foreign",
            "waiting",
            "needs_you",
            "agent_work",
            "review",
            "review_statuses",
        ]
    );
    assert_eq!(
        (
            &served["kind"],
            &served["review"],
            &served["review_statuses"]
        ),
        (
            &json!("review"),
            &json!({"id": "r1", "ref": "CR-1", "status": "waiting"}),
            &json!({"r1": "waiting"})
        )
    );
}
