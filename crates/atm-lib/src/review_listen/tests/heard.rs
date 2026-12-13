//! What a listener tells: a comment heard, a decision.

use super::*;

#[test]
fn a_decision_is_told_by_the_review_its_task_and_the_status_it_has_now() {
    let mut header = review(Status::ChangesRequested, &["ATM-1"]).header;
    header.updated = at("2026-11-18T10:00:00Z");
    let atm1 = atm_common::TaskHandle::parse("ATM-1").unwrap();
    let heard = HeardDecision::of(&header, Some(&atm1));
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
    header.status = Status::Approved;
    let untasked = ReviewEvent::Decision(HeardDecision::of(&header, None));
    assert_eq!(untasked.line(), "CR-1: approved");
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
fn every_comment_comes_with_the_one_it_answers_depth_first() {
    let deep = comment("c3", "a", "", Vec::new());
    let c = chain(
        None,
        vec![
            comment("c1", "a", "", vec![comment("c2", "b", "", vec![deep])]),
            comment("c4", "a", "", Vec::new()),
        ],
    );
    let pairs: Vec<(&str, Option<&str>)> = with_parents(&c)
        .into_iter()
        .map(|(c, p)| (c.id.0.as_str(), p.map(|p| p.id.0.as_str())))
        .collect();
    assert_eq!(
        pairs,
        [
            ("c1", None),
            ("c2", Some("c1")),
            ("c3", Some("c2")),
            ("c4", None)
        ]
    );
    assert_eq!(with_parents(&chain(None, Vec::new())).len(), 0);
}

#[test]
fn a_comment_heard_names_its_review_chain_place_and_text() {
    let r = review(Status::Waiting, &["ATM-1"]);
    let atm1 = atm_common::TaskHandle::parse("ATM-1").unwrap();
    let parent = comment("c1", "claude:me", "Done", Vec::new());
    let reply = comment("c2", "Hakan", "Why?", Vec::new());
    let c = chain(Some("src/a.rs"), Vec::new());
    let heard = |chain: &Chain, comment: &Comment, parent, task| {
        HeardComment::of(&r.header, chain, comment, parent, task)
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
    let mut poke = comment("c3", "Hakan", "Where are we?", Vec::new());
    poke.poke = true;
    let poked = heard(&whole_review(), &poke, None, Some(&atm1));
    assert_eq!(poked.kind, CommentKind::Poke);
    assert_eq!(json!(poked.kind), "poke");
    let whole = chain(None, Vec::new());
    let v = json!(heard(&whole, &reply, None, None));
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
    let said = comment("c2", "Hakan", "Why\nthis?", Vec::new());
    let heard =
        |path, task| HeardComment::of(&r.header, &chain(path, Vec::new()), &said, None, task);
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
