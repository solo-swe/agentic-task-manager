//! The request bodies: each is its own JSON and takes nothing else, their defaults, and their texts checked.

use atm_common::Error;
use serde_json::json;

use super::{
    ChangeToReview, CommentUpdate, Decision, DecisionKind, MAX_TEXT, NewComment, NewPoke, NewReply,
    ReviewClosing, ReviewOpening, ReviewStart, ReviewTasks, checked_text, request_from,
};
use crate::reviews::{Side, Status};

#[test]
fn each_request_is_its_own_body_and_takes_nothing_else() {
    let comment: NewComment =
        request_from(json!({"path": "a.rs", "lines": [3, 4], "side": "old", "body": "Why?", "round": 2, "quote": "x"}))
            .unwrap();
    assert_eq!(
        comment,
        NewComment {
            path: Some("a.rs".into()),
            lines: Some((3, 4)),
            side: Side::Old,
            quote: Some("x".into()),
            round: Some(2),
            body: "Why?".into(),
        }
    );
    let decision: Decision = request_from(json!({"decision": "request_changes"})).unwrap();
    assert_eq!(decision.decision, DecisionKind::RequestChanges);
    let overriding: Decision = request_from(
        json!({"decision": "approve", "body": "ok", "override_rules": {"reason": "mine"}}),
    )
    .unwrap();
    assert_eq!(overriding.override_rules.unwrap().reason, "mine");
    let opening: ReviewOpening =
        request_from(json!({"title": "Look", "change": {"range": "main..HEAD"}})).unwrap();
    assert_eq!(opening.change.range.as_deref(), Some("main..HEAD"));
    let tasks: ReviewTasks = request_from(json!({"tasks": ["T-1"]})).unwrap();
    assert_eq!(tasks.tasks, ["T-1"]);
    let poke: NewPoke = request_from(json!({"body": "ping"})).unwrap();
    assert_eq!(poke.body.as_deref(), Some("ping"));
    // An unknown field (another author, an action), a missing one, a wrong kind: refused, naming why
    for (bad, what) in [
        (
            request_from::<NewReply, _>(json!({"body": "x", "author": "claude:x"})).err(),
            "an unknown field",
        ),
        (
            request_from::<NewReply, _>(json!({})).err(),
            "a missing one",
        ),
        (
            request_from::<Decision, _>(json!({"decision": "merge"})).err(),
            "an unknown decision",
        ),
        (
            // Files as they are are no longer reviewed (CR-471): a document is reviewed as the commit adding it
            request_from::<ReviewOpening, _>(
                json!({"title": "Look", "change": {"files": ["a.rs"]}}),
            )
            .err(),
            "files to review",
        ),
        (
            request_from::<ReviewTasks, _>(json!({"tasks": "T-1"})).err(),
            "not a list",
        ),
        (
            request_from::<NewPoke, _>(json!({"body": 3})).err(),
            "not a text",
        ),
    ] {
        let error = bad.unwrap_or_else(|| panic!("{what} taken"));
        assert!(matches!(error, Error::Invalid(_)), "{what}");
        assert!(
            error.to_string().starts_with("not this request: "),
            "{what}: {error}"
        );
    }
}

#[test]
fn the_page_bodies_take_their_defaults() {
    let opening: ReviewOpening = request_from(json!({"title": "T"})).unwrap();
    assert_eq!(
        opening,
        ReviewOpening {
            title: "T".into(),
            summary: String::new(),
            tasks: vec![],
            reviewers: vec![],
            start: ReviewStart::Open,
            change: ChangeToReview::default(),
        }
    );
    for (start, wanted) in [
        ("open", ReviewStart::Open),
        ("draft", ReviewStart::Draft),
        ("live", ReviewStart::Live),
    ] {
        let opening: ReviewOpening = request_from(json!({"title": "T", "start": start})).unwrap();
        assert_eq!(opening.start, wanted);
    }
    let comment: NewComment = request_from(json!({"body": "b"})).unwrap();
    assert_eq!(
        (comment.path, comment.lines, comment.side, comment.round),
        (None, None, Side::New, None)
    );
    assert_eq!(
        request_from::<CommentUpdate, _>(json!({})).unwrap(),
        CommentUpdate::default()
    );
    assert_eq!(
        request_from::<NewPoke, _>(json!({})).unwrap(),
        NewPoke::default()
    );
    let closing: ReviewClosing = request_from(json!({"status": "closed", "reason": "r"})).unwrap();
    assert_eq!(
        (closing.status, closing.reject_tasks),
        (Status::Closed, false)
    );
    for bad in [
        json!({"title": "T", "start": "closed"}),
        json!({"title": "T", "change": {"range": "a..b", "extra": 1}}),
    ] {
        assert!(matches!(
            request_from::<ReviewOpening, _>(bad),
            Err(Error::Invalid(_))
        ));
    }
}

#[test]
fn texts_are_checked_as_the_cli_checks_them() {
    assert_eq!(checked_text("the reply", "ok").unwrap(), "ok");
    for empty in ["", "  ", "\n\t"] {
        assert_eq!(
            checked_text("the title", empty).unwrap_err(),
            Error::Invalid("the title is empty".into())
        );
    }
    let at_limit = "x".repeat(MAX_TEXT);
    assert_eq!(checked_text("the reply", &at_limit).unwrap(), at_limit);
    assert_eq!(
        checked_text("the reply", &"x".repeat(MAX_TEXT + 1)).unwrap_err(),
        Error::TooLarge("the reply is longer than 100000 characters".into())
    );
    // Characters, not bytes
    assert!(checked_text("the reply", &"é".repeat(MAX_TEXT)).is_ok());
}
