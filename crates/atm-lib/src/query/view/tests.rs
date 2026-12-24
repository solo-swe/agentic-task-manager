//! A task view as it is served: the facts that always apply, the ones left out when they don't, in their order.

use serde_json::json;

use crate::foreign::{ForeignTask, ForeignTaskState, ForeignTasks};

use super::*;
use crate::waiting::{CodeReviewStanding, WaitParty};
use crate::work::Span;
use atm_common::review::{ReviewId, ReviewRef, Status};
use atm_common::task::CodeReviewLink;

fn id(text: &str) -> atm_common::TaskId {
    atm_common::TaskId::parse(text).unwrap()
}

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
        linked: Vec::new(),
        made_into: None,
        ready: false,
        waiting_for: Vec::new(),
        problems: None,
        waiting_on: None,
        priority: atm_common::PriorityId::parse("p2").unwrap(),
        effective_review: atm_common::ReviewMode::Blocker,
        effective_release: None,
        stage: None,
        commit_location: None,
        archived: false,
        from_worktree: None,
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
    assert_eq!(view.id(), Some(&id("T-1")));
    assert_eq!(
        serde_json::to_string(&view).unwrap(),
        r#"{"task":{"id":"T-1","key":"ATM-1"},"derived":{"ready":false,"waiting_for":[],"priority":"p2","effective_review":"blocker","archived":false,"agent_work":true}}"#
    );
}

/// Another project's task, its project not registered here
fn one_foreign() -> ForeignTasks {
    let mut foreign = ForeignTasks::default();
    let p = atm_common::ProjectUid::parse("p").unwrap();
    foreign.insert(
        atm_common::ForeignReference::of(&p, &id("0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a01")).unwrap(),
        ForeignTask {
            project: p,
            state: ForeignTaskState::Unregistered,
        },
    );
    foreign
}

/// A commit in the base branch, on no branch of its own
fn merged_commit() -> crate::commit_location::CommitLocation {
    crate::commit_location::CommitLocation {
        commit: atm_common::CommitSha::parse("abc1234").unwrap(),
        branch: None,
        base: atm_common::BranchName::main(),
        in_base: true,
        release: None,
    }
}

/// Facts with every one there, its code review `r1` waiting
fn every_fact() -> DerivedFacts {
    let (r1, waiting) = (
        ReviewId("r1".into()),
        CodeReviewStanding::Review(Status::Waiting),
    );
    let mut statuses = CodeReviewStatuses::default();
    statuses.insert(&r1, waiting);
    DerivedFacts {
        kind: Some(Kind::Review),
        work: Some(Work {
            spans: vec![Span {
                from: atm_common::Instant::EPOCH,
                to: atm_common::Instant::from_unix_seconds(60),
                by: None,
            }],
            live: false,
        }),
        sprint: Some(atm_common::SprintId::parse("S1").unwrap()),
        carried: 2,
        in_closed_sprint: true,
        resolution: Some(atm_common::TaskResolution::Done),
        required_by: vec![id("T-2")],
        related_by: vec![id("T-3")],
        duplicated_by: vec![id("T-4")],
        linked: vec![TaskLink {
            id: id("T-2"),
            key: None,
            name: "two".into(),
            status: None,
            kind: None,
            archived: false,
        }],
        made_into: Some(vec![atm_common::inbox::TaskState::missing(
            &atm_common::TaskHandle::Id(id("T-6")),
        )]),
        ready: false,
        waiting_for: vec![atm_common::TaskReference::Task(id("T-5"))],
        problems: Some(vec!["bad".into()]),
        waiting_on: Some(atm_common::BlockedOn::User),
        priority: atm_common::PriorityId::parse("p1").unwrap(),
        effective_review: atm_common::ReviewMode::Async,
        effective_release: Some(atm_common::ReleaseId::parse("1.0").unwrap()),
        stage: Some("review"),
        commit_location: Some(merged_commit()),
        archived: true,
        from_worktree: Some("agent-2".into()),
        foreign: one_foreign(),
        waiting: Some(WaitState {
            on: WaitParty::Reviewer,
            since: None,
            questions: Vec::new(),
        }),
        needs_you: Some(UserNeed::Review),
        agent_work: false,
        review: Some(ReviewLink {
            link: Box::new(CodeReviewLink::new(&r1, &ReviewRef("CR-1".into()))),
            status: Some(waiting),
        }),
        review_statuses: statuses,
    }
}

#[test]
fn every_fact_is_served_in_its_order() {
    let served = json!(every_fact());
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
            "linked",
            "made_into",
            "ready",
            "waiting_for",
            "problems",
            "waiting_on",
            "priority",
            "effective_review",
            "effective_release",
            "stage",
            "commit_location",
            "archived",
            "from_worktree",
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
