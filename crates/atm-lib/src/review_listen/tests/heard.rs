//! What a listener tells: a comment heard, a decision.

use super::*;

#[test]
fn a_decision_is_told_by_the_review_its_task_and_the_status_it_has_now() {
    let mut decided_review = review(Status::ChangesRequested, &["ATM-1"]);
    decided_review.data_mut().updated = at("2026-11-18T10:00:00Z");
    let atm1 = atm_common::TaskHandle::parse("ATM-1").unwrap();
    let heard = HeardDecision::of(&decided_review, Some(&atm1));
    // Served in this order
    assert_eq!(
        json!(ReviewEvent::Decision(heard.clone())).to_string(),
        json!({
            "review": "CR-1",
            "task": "ATM-1",
            "decision": "changes_requested",
            "at": "2026-11-18T10:00:00Z",
            "title": "T",
        })
        .to_string()
    );
    // In words: for people, and in the line every command says
    let event = ReviewEvent::Decision(heard);
    assert_eq!(event.line(), "CR-1 (ATM-1): changes requested");
    assert_eq!(event.headline(), "CR-1 changes requested");
    decided_review.data_mut().status = Status::Approved;
    let untasked = ReviewEvent::Decision(HeardDecision::of(&decided_review, None));
    assert_eq!(untasked.line(), "CR-1: approved");
}

/// A take is told by the review, the first task it covers, who took it and when
#[test]
fn a_takeover_is_told_by_the_review_its_first_task_and_its_taker() {
    let mut taken = review(Status::Waiting, &["ATM-2", "ATM-1"]);
    let take = taken
        .data()
        .taken_by(&Actor::from("claude:next"), at("2026-11-18T10:00:00Z"));
    taken.data_mut().worker = Some(take.clone());
    let event = ReviewEvent::Takeover(HeardTakeover::of(&taken, &take));
    assert_eq!(event.line(), "CR-1 (ATM-2): taken over by claude:next");
    assert_eq!(event.headline(), "CR-1 taken over by claude:next");
}

#[test]
fn a_decision_is_approved_changes_requested_or_closed() {
    for (status, expected) in [
        (Status::Draft, false),
        (Status::Waiting, false),
        (Status::Live, false),
        (Status::ChangesRequested, true),
        (Status::Approved, true),
        (Status::Closed, true),
    ] {
        assert_eq!(decided(status), expected, "{status:?}");
    }
}

#[test]
fn a_comment_heard_names_its_review_chain_place_and_text() {
    let r = review(Status::Waiting, &["ATM-1"]);
    let atm1 = atm_common::TaskHandle::parse("ATM-1").unwrap();
    let parent = comment("c1", "claude:me", "Done");
    let reply = comment("c2", "Hakan", "Why?");
    let c = chain(Some("src/a.rs"), parent.clone(), vec![reply.clone()]);
    let heard = |chain: &Chain, comment: &Comment, parent, task| {
        HeardComment::of(r.identity(), chain, comment, parent, task)
    };
    let on_lines = heard(&c, &reply, Some(&parent), Some(&atm1));
    // Served in this order
    assert_eq!(
        json!(ReviewEvent::Comment(on_lines.clone())).to_string(),
        json!({
            "review": "CR-1", "task": "ATM-1", "chain": "t1", "comment": "c2", "kind": "comment",
            "reply_to": "c1", "author": "Hakan", "at": "2026-11-17T10:00:00Z", "path": "src/a.rs",
            "lines": [3, 4], "body": "Why?"
        })
        .to_string()
    );
    // ATM-611: a poke is heard as one
    let mut poke = comment("c3", "Hakan", "Where are we?");
    poke.content.kind = CommentKind::Poke;
    let poked = heard(&whole_review(), &poke, None, Some(&atm1));
    assert_eq!(poked.kind, super::super::CommentKind::Poke);
    assert_eq!(json!(poked.kind), "poke");
    let v = json!(heard(&whole_review(), &reply, None, None));
    assert_eq!(
        (
            v["path"].clone(),
            v["lines"].clone(),
            v["reply_to"].clone(),
            v["task"].clone()
        ),
        (Value::Null, Value::Null, Value::Null, Value::Null)
    );
}

#[test]
fn a_comment_heard_says_in_words_where_it_was_made_on_one_line() {
    let r = review(Status::Waiting, &["ATM-1"]);
    let atm1 = atm_common::TaskHandle::parse("ATM-1").unwrap();
    let said = comment("c2", "Hakan", "Why\nthis?");
    let heard = |path, task| {
        HeardComment::of(
            r.identity(),
            &chain(path, said.clone(), Vec::new()),
            &said,
            None,
            task,
        )
    };
    // On a file's lines (the fixture's chains are on 3-4), and a task the watch knows of
    let on_lines = heard(Some("src/a.rs"), Some(&atm1));
    assert_eq!(on_lines.place(), " on src/a.rs:3-4");
    assert_eq!(
        on_lines.line(),
        "CR-1 c2 (ATM-1) on src/a.rs:3-4, Hakan: Why this?"
    );
    let event = ReviewEvent::Comment(on_lines);
    assert_eq!(
        event.line(),
        "CR-1 c2 (ATM-1) on src/a.rs:3-4, Hakan: Why this?"
    );
    assert_eq!(event.headline(), "CR-1 comment by Hakan");
    // A whole file
    let mut on_file = heard(Some("src/a.rs"), None);
    on_file.lines = None;
    assert_eq!(on_file.line(), "CR-1 c2 on src/a.rs, Hakan: Why this?");
    // The review as a whole
    assert_eq!(heard(None, None).line(), "CR-1 c2, Hakan: Why this?");
}
