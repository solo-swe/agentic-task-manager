use super::{WaitReason, WaitingReview, needs, waiting_for, waiting_on};
use crate::model::{
    Actor, Anchor, Chain, ChainId, Comment, CommentId, Review, ReviewHeader, ReviewId, ReviewRef,
    Status,
};

fn header(status: Status, author: Option<&str>, reviewers: &[&str]) -> ReviewHeader {
    ReviewHeader {
        id: ReviewId("r".into()),
        reference: ReviewRef("CR-1".into()),
        number: 1,
        title: "T".into(),
        status,
        tasks: Vec::new(),
        author: author.map(Actor::from),
        worker: None,
        reviewers: reviewers.iter().map(|r| Actor::from(*r)).collect(),
        baseline: None,
        created: at("2026-11-17T10:00:00Z"),
        updated: at("2026-11-17T10:00:00Z"),
    }
}

/// A time as the tests write it
fn at(text: &str) -> atm_common::Instant {
    atm_common::Instant::parse(text).expect("a time")
}

/// A review of `header` with one chain: a top-level comment by `top` at minute 0, and replies by `replies` at the
/// minutes after
fn talked(header: ReviewHeader, top: &str, replies: &[&str]) -> Review {
    let comment = |id: usize, by: &str| Comment {
        id: CommentId(format!("c{id}")),
        author: Actor::from(by),
        at: at(&format!("2026-11-18T10:{id:02}:00Z")),
        body: "x".into(),
        resolved: None,
        poke: false,
        replies: Vec::new(),
    };
    let mut first = comment(0, top);
    first.resolved = Some(false);
    first.replies = replies
        .iter()
        .enumerate()
        .map(|(i, by)| comment(i + 1, by))
        .collect();
    Review {
        header,
        summary: String::new(),
        chains: vec![Chain {
            id: ChainId("t1".into()),
            anchor: Anchor::default(),
            comments: vec![first],
        }],
        rounds: Vec::new(),
    }
}

/// ATM-606: what a review waits on the user for: its decision or round, or an answer they haven't answered yet
#[test]
fn a_review_waits_on_you_for_its_decision_or_for_an_answer_since_you_last_wrote() {
    let ana = Actor::from("Ana");
    let agent = Some("claude:a");
    let (review, answered) = (Some(WaitReason::Review), Some(WaitReason::Answered));
    for (case, talk, expected) in [
        // Its decision is yours: whatever was written
        (
            "open, you its reviewer",
            talked(header(Status::Waiting, agent, &["Ana"]), "Ana", &[]),
            review,
        ),
        // Sent back, the agent answered you after your comment
        (
            "sent back, answered",
            talked(
                header(Status::ChangesRequested, agent, &["Ana"]),
                "Ana",
                &["claude:a"],
            ),
            answered,
        ),
        // ...and you answered back: nothing new
        (
            "sent back, you wrote last",
            talked(
                header(Status::ChangesRequested, agent, &["Ana"]),
                "Ana",
                &["claude:a", "Ana"],
            ),
            None,
        ),
        // Someone else's review: you never wrote in it and aren't named
        (
            "not yours",
            talked(
                header(Status::ChangesRequested, agent, &["Bo"]),
                "Bo",
                &["claude:a"],
            ),
            None,
        ),
        // A draft waits on no one, even one naming you
        (
            "a draft naming you",
            talked(header(Status::Draft, agent, &["Ana"]), "claude:a", &[]),
            None,
        ),
        // A live review you wrote in, answered by its agent: its decision is yours anyway
        (
            "live, answered",
            talked(header(Status::Live, agent, &["Ana"]), "Ana", &["claude:a"]),
            review,
        ),
        // Your own review: the comments of others on it
        (
            "your own, commented on",
            talked(header(Status::Waiting, Some("Ana"), &["Bo"]), "Bo", &[]),
            answered,
        ),
        // Decided: nothing waits, answered or not
        (
            "approved",
            talked(
                header(Status::Approved, agent, &["Ana"]),
                "Ana",
                &["claude:a"],
            ),
            None,
        ),
        (
            "closed",
            talked(
                header(Status::Closed, agent, &["Ana"]),
                "Ana",
                &["claude:a"],
            ),
            None,
        ),
    ] {
        assert_eq!(waiting_for(&talk, &ana), expected, "{case}");
    }
}

#[test]
fn a_review_needs_its_reviewers_while_open_and_its_author_once_sent_back() {
    let ana = Actor::from("Ana");
    for (status, author, reviewers, expected) in [
        (Status::Waiting, Some("claude:a"), &["Ana"][..], true),
        (Status::Waiting, Some("claude:a"), &["Bo"][..], false),
        // No reviewers named: anyone but the author
        (Status::Waiting, Some("claude:a"), &[][..], true),
        (Status::Waiting, Some("Ana"), &[][..], false),
        (Status::Waiting, None, &[][..], true),
        (Status::Live, Some("claude:a"), &["Ana"][..], true),
        (Status::Live, Some("Ana"), &["Bo"][..], false),
        (Status::ChangesRequested, Some("Ana"), &["Bo"][..], true),
        (
            Status::ChangesRequested,
            Some("claude:a"),
            &["Ana"][..],
            false,
        ),
        (Status::Draft, Some("claude:a"), &["Ana"][..], false),
        (Status::Approved, Some("Ana"), &["Ana"][..], false),
        (Status::Closed, None, &[][..], false),
    ] {
        assert_eq!(
            needs(&header(status, author, reviewers), &ana),
            expected,
            "{status:?} {author:?} {reviewers:?}"
        );
    }
}

/// Of many reviews, those waiting on you, the longest waiting first, each with why; none of none
#[test]
fn the_reviews_waiting_on_you_come_longest_waiting_first() {
    let ana = Actor::from("Ana");
    assert_eq!(waiting_on(Vec::new(), &ana), Vec::new());
    let updated = |mut h: ReviewHeader, time: &str, reference: &str| {
        h.updated = at(time);
        h.reference = ReviewRef(reference.into());
        h
    };
    let newer = updated(
        header(Status::Waiting, Some("claude:a"), &["Ana"]),
        "2026-11-20T10:00:00Z",
        "CR-2",
    );
    let older = updated(
        header(Status::Waiting, Some("Ana"), &["Bo"]),
        "2026-11-19T10:00:00Z",
        "CR-1",
    );
    let not_yours = updated(
        header(Status::Waiting, Some("claude:a"), &["Bo"]),
        "2026-11-18T10:00:00Z",
        "CR-3",
    );
    let reviews = vec![
        talked(newer.clone(), "claude:a", &[]),
        talked(not_yours, "claude:a", &[]),
        talked(older.clone(), "Bo", &[]),
    ];
    assert_eq!(
        waiting_on(reviews, &ana),
        [
            WaitingReview {
                header: older,
                reason: WaitReason::Answered
            },
            WaitingReview {
                header: newer,
                reason: WaitReason::Review
            },
        ]
    );
}

#[test]
fn a_reason_is_served_as_a_word() {
    let served = |r: WaitReason| serde_json::to_value(r).unwrap();
    assert_eq!(served(WaitReason::Review), "review");
    assert_eq!(served(WaitReason::Answered), "answered");
}
