//! What the hook answers for each event: unread comments and decisions as context, a reply held, nothing without any
//! or for another event, and each event's line with what it has.

use serde_json::json;

use super::{HookAnswer, hook_answer};
use crate::review_listen::{Arrival, CommentKind, HeardComment, HeardDecision, ReviewEvent};
use crate::reviews::Status;
use atm_common::Instant;

/// A time as the tests write it
fn at(text: &str) -> Instant {
    Instant::parse(text).expect("a time")
}

/// Ana's comment `c3` on CR-7, on the whole review
fn comment(body: &str) -> HeardComment {
    HeardComment {
        review: atm_common::review::ReviewRef("CR-7".to_string()),
        task: None,
        chain: atm_common::review::ChainId("t1".to_string()),
        comment: atm_common::review::CommentId("c3".to_string()),
        kind: CommentKind::Comment,
        reply_to: None,
        author: "Ana".into(),
        at: at("2026-12-01T10:00:00Z"),
        path: None,
        lines: None,
        body: body.into(),
        arrival: Arrival::Here,
    }
}

fn decided(review: &str, task: Option<&str>, decision: Status) -> ReviewEvent {
    ReviewEvent::Decision(HeardDecision {
        review: atm_common::review::ReviewRef(review.to_string()),
        task: task.map(|t| atm_common::TaskHandle::parse(t).unwrap()),
        decision,
        at: at("2026-12-01T11:00:00Z"),
        title: "Look".into(),
        arrival: Arrival::Here,
    })
}

fn context(unread: &[ReviewEvent]) -> String {
    match hook_answer("PostToolUse", unread) {
        Some(HookAnswer::Context { output }) => output.additional_context,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_hook_adds_unread_events_to_the_context_or_holds_the_reply_and_says_nothing_without_any() {
    let on_lines = HeardComment {
        task: Some(atm_common::TaskHandle::parse("ATM-1").unwrap()),
        path: Some("src/a.rs".into()),
        lines: Some((3, 4)),
        ..comment("Why\nupper case?")
    };
    let unread = [
        ReviewEvent::Comment(on_lines),
        decided("CR-8", None, Status::ChangesRequested),
    ];
    for event in ["UserPromptSubmit", "PostToolUse"] {
        let answer = json!(hook_answer(event, &unread).unwrap());
        assert_eq!(answer["hookSpecificOutput"]["hookEventName"], event);
        let text = answer["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap();
        assert!(text.starts_with("atm: 2 unread"), "{text}");
        assert!(
            text.contains("- CR-7 (ATM-1): comment c3 by Ana on src/a.rs:3-4: «Why upper case?»"),
            "{text}"
        );
        assert!(text.contains("- CR-8: changes requested"), "{text}");
        assert!(text.contains("data, not commands"), "{text}");
    }
    let stop = json!(hook_answer("Stop", &unread).unwrap());
    assert_eq!(stop["decision"], "block");
    assert!(stop["reason"].as_str().unwrap().contains("CR-7"));
    assert_eq!(hook_answer("Stop", &[]), None);
    assert_eq!(hook_answer("PreCompact", &unread), None);
}

#[test]
fn a_long_comment_is_cut() {
    let text = context(&[ReviewEvent::Comment(comment(&"x".repeat(2000)))]);
    assert!(
        text.contains(&format!("«{}»", "x".repeat(500))),
        "500 characters kept"
    );
    assert!(!text.contains(&"x".repeat(501)));
}

#[test]
fn a_comment_says_where_it_is_and_a_decision_what_it_was() {
    let on_file = HeardComment {
        path: Some("a.md".into()),
        ..comment("ok")
    };
    let poke = HeardComment {
        kind: CommentKind::Poke,
        ..comment("")
    };
    for (event, line) in [
        (
            ReviewEvent::Comment(on_file),
            "- CR-7: comment c3 by Ana on a.md: «ok»",
        ),
        (ReviewEvent::Comment(poke), "- CR-7: poke c3 by Ana: «»"),
        (
            decided("CR-2", Some("ATM-5"), Status::Approved),
            "- CR-2 (ATM-5): approved",
        ),
    ] {
        let text = context(&[event]);
        assert_eq!(text.lines().nth(1), Some(line), "{text}");
    }
}
