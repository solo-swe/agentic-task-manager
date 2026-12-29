use std::sync::Arc;

use atm_common::{Error, ObjectId};
use atm_vcs::{Diff, MockVersionControl, Rev, Vcs};
use serde_json::Map;

use super::{
    ChangeToReview, Decision, DecisionKind, NewPoke, ReviewAnswer, ReviewClosing, ReviewOpening,
    ReviewStart, RulesOverride, close_review, first_round, open_review, poke_review,
    submit_decision,
};
use crate::project::Project;
use crate::reviews::{Actor, Increment, ReviewRef, Status};
use crate::runtime::MemoryRuntime;

const BASE: &str = "1111111111111111111111111111111111111111";
const HEAD: &str = "2222222222222222222222222222222222222222";

fn repository() -> MockVersionControl {
    let mut git = MockVersionControl::new();
    git.expect_in_repository().return_const(true);
    git.expect_shown_folder().return_const(None);
    git.expect_data_folder().return_const(None);
    git.expect_file_changes()
        .returning(|_, _, _| Ok(Vec::new()));
    git.expect_submodules_at().returning(|_| Ok(Vec::new()));
    git.expect_keep()
        .returning(|_, commit| atm_common::ObjectId::parse(commit.as_str()));
    git.expect_resolve()
        .returning(|rev: &Rev| match rev.as_str() {
            "main" => atm_common::ObjectId::parse(BASE).ok(),
            "HEAD" | "feature" => atm_common::ObjectId::parse(HEAD).ok(),
            _ => None,
        });
    let diff = |patch: &str| Diff {
        patch: patch.into(),
        files: Vec::new(),
    };
    git.expect_diff_range()
        .returning(move |base, head, _| Ok(diff(&format!("range {base}..{head}"))));
    git.expect_diff_working()
        .returning(move |base, _| Ok(diff(&format!("working {base}"))));
    git
}

fn project_with(git: MockVersionControl, actor: &str) -> Project {
    let store = atm_db::MemoryStore::new(Vec::new(), Vec::new(), &Map::new()).unwrap();
    MemoryRuntime::of(store)
        .with_vcs("p1", Vcs::new(Arc::new(git)))
        .open("p1")
        .with_actor(Some(actor.into()))
}

fn project() -> Project {
    project_with(repository(), "Hakan")
}

fn by() -> Actor {
    Actor::from("Hakan")
}

fn round_of(change: &ChangeToReview) -> atm_common::Result<String> {
    first_round(&project(), change, &by()).map(|(round, _)| shown(&round))
}

fn shown(round: &Increment) -> String {
    if let Some(commit) = round.version.commit() {
        return format!("commit {}", commit.object());
    }
    let change = round
        .version
        .as_any()
        .downcast_ref::<atm_review::code_review::DiffCodeVersion>()
        .expect("a round is a commit or a change");
    let base = change.base.as_ref().map(|b| b.object().to_string());
    format!("{} on {}", change.patch.0, base.unwrap_or_default())
}

#[test]
fn a_range_is_reviewed_between_its_commits_its_head_head_when_left_out() {
    let range = |r: &str| ChangeToReview {
        range: Some(r.into()),
        ..ChangeToReview::default()
    };
    let at_head = format!("commit {HEAD}");
    assert_eq!(round_of(&range("main..feature")).unwrap(), at_head);
    let (_, baseline) = first_round(&project(), &range("main..feature"), &by()).unwrap();
    assert_eq!(baseline.as_ref().map(ObjectId::as_str), Some(BASE));
    assert_eq!(round_of(&range("main..")).unwrap(), at_head);
    assert_eq!(
        round_of(&range("main")).unwrap_err().to_string(),
        "a range is BASE..HEAD, not main"
    );
    assert_eq!(
        round_of(&range("nope..HEAD")).unwrap_err().to_string(),
        "nope isn't a commit here"
    );
}

#[test]
fn the_uncommitted_changes_are_reviewed_against_their_base_else_head() {
    let working = |base: Option<&str>| ChangeToReview {
        uncommitted: true,
        base: base.map(String::from),
        ..ChangeToReview::default()
    };
    assert_eq!(
        round_of(&working(None)).unwrap(),
        format!("working {HEAD} on {HEAD}")
    );
    assert_eq!(
        round_of(&working(Some("main"))).unwrap(),
        format!("working {BASE} on {BASE}")
    );
}

#[test]
fn a_range_comes_before_the_working_copy() {
    let both = ChangeToReview {
        range: Some("main..HEAD".into()),
        uncommitted: true,
        base: None,
    };
    assert_eq!(round_of(&both).unwrap(), format!("commit {HEAD}"));
}

#[test]
fn nothing_to_review_or_no_repository_is_refused() {
    assert_eq!(
        round_of(&ChangeToReview::default())
            .unwrap_err()
            .to_string(),
        "say what to review: a range or the uncommitted changes"
    );
    let mut outside = MockVersionControl::new();
    outside.expect_in_repository().return_const(false);
    let change = ChangeToReview {
        uncommitted: true,
        ..ChangeToReview::default()
    };
    assert_eq!(
        first_round(&project_with(outside, "Hakan"), &change, &by())
            .unwrap_err()
            .to_string(),
        "reviews are of changes in git: this project isn't in a git repository"
    );
}

#[test]
fn a_new_reviews_title_is_checked_once_its_change_is_read() {
    let opening = |title: &str, start, change| ReviewOpening {
        title: title.into(),
        summary: String::new(),
        tasks: vec![],
        reviewers: vec![],
        start,
        change,
    };
    let working = ChangeToReview {
        uncommitted: true,
        ..ChangeToReview::default()
    };
    assert_eq!(
        open_review(&mut project(), opening(" ", ReviewStart::Open, working))
            .unwrap_err()
            .to_string(),
        "the title is empty"
    );
    let range = ChangeToReview {
        range: Some("not a range".into()),
        ..ChangeToReview::default()
    };
    assert_eq!(
        open_review(
            &mut project(),
            opening("", ReviewStart::Live, range.clone())
        )
        .unwrap_err()
        .to_string(),
        "the title is empty"
    );
    assert_eq!(
        open_review(&mut project(), opening("T", ReviewStart::Draft, range))
            .unwrap_err()
            .to_string(),
        "a range is BASE..HEAD, not not a range"
    );
}

#[test]
fn a_reviews_answer_is_its_header_with_the_review_as_its_page_shows_it_now_and_none_when_unreadable()
 {
    let mut project = project();
    let opened = open_review(
        &mut project,
        ReviewOpening {
            title: "Look".into(),
            summary: String::new(),
            tasks: vec![],
            reviewers: vec![],
            start: ReviewStart::Open,
            change: ChangeToReview {
                range: Some("main..HEAD".into()),
                ..ChangeToReview::default()
            },
        },
    )
    .unwrap();
    let answer = ReviewAnswer::of(&project, opened.clone());
    let change = answer.change.expect("the review just opened");
    assert_eq!(change.review, opened);
    assert!(change.chain.is_none(), "a change to the review as a whole");
    assert!(change.can.contains_key("approve"));
    let gone = atm_common::review::ReviewHeader {
        reference: ReviewRef("CR-9".into()),
        ..opened
    };
    assert!(
        ReviewAnswer::of(&project, gone).change.is_none(),
        "unreadable: the page reads it"
    );
}

#[test]
fn an_agent_never_pokes_and_a_pokes_message_is_checked() {
    let review = ReviewRef("CR-1".into());
    let poke = |body: &str| NewPoke {
        body: Some(body.into()),
    };
    assert_eq!(
        poke_review(
            &project_with(repository(), "claude:a"),
            &review,
            &poke("hi")
        )
        .unwrap_err()
        .to_string(),
        "a person pokes a review: an agent answers a poke (atm review reply), never makes one"
    );
    assert!(matches!(
        poke_review(&project(), &review, &poke(&"x".repeat(super::MAX_TEXT + 1))),
        Err(Error::TooLarge(_))
    ));
}

#[test]
fn a_page_closes_a_review_and_changes_nothing_else_of_it() {
    for status in [
        Status::Waiting,
        Status::Approved,
        Status::Draft,
        Status::Live,
    ] {
        let closing = ReviewClosing {
            status,
            reason: "why".into(),
            reject_tasks: false,
            skip_tasks: false,
        };
        assert_eq!(
            close_review(&mut project(), &ReviewRef("CR-1".into()), &closing)
                .unwrap_err()
                .to_string(),
            "a review is changed here only to closed",
            "{status:?}"
        );
    }
    let closing = ReviewClosing {
        status: Status::Closed,
        reason: " ".into(),
        reject_tasks: true,
        skip_tasks: false,
    };
    assert_eq!(
        close_review(&mut project(), &ReviewRef("CR-1".into()), &closing)
            .unwrap_err()
            .to_string(),
        "the reason is empty"
    );
    let both = ReviewClosing {
        status: Status::Closed,
        reason: "why".into(),
        reject_tasks: true,
        skip_tasks: true,
    };
    assert_eq!(
        close_review(&mut project(), &ReviewRef("CR-1".into()), &both)
            .unwrap_err()
            .to_string(),
        "a review's tasks are rejected or skipped, not both"
    );
}

#[test]
fn a_decision_checks_its_texts_before_it_is_made() {
    let decide = |decision: DecisionKind, body: Option<&str>, reason: Option<&str>| {
        submit_decision(
            &mut project(),
            &ReviewRef("CR-1".into()),
            &Decision {
                decision,
                body: body.map(String::from),
                override_rules: reason.map(|r| RulesOverride { reason: r.into() }),
            },
        )
        .unwrap_err()
        .to_string()
    };
    assert_eq!(
        decide(DecisionKind::Approve, Some(" "), None),
        "the comment is empty"
    );
    assert_eq!(
        decide(DecisionKind::Approve, None, Some("")),
        "the reason for the override is empty"
    );
    assert_eq!(
        decide(
            DecisionKind::RequestChanges,
            Some(&"x".repeat(super::MAX_TEXT + 1)),
            None
        ),
        "the comment is longer than 100000 characters"
    );
}

mod operations;
