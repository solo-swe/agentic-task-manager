use atm_common::review::{ChainId, CommentId, ReviewRef, Status};
use atm_common::{Actor, Instant};
use atm_vcs::fake::id;

use super::{WaitReason, WaitingReview, needs, waiting_for, waiting_on};
use crate::code_review::test_support::{identity, waiting_data};
use crate::code_review::{
    Anchor, Chain, ChainPlace, Comment, CommentContent, CommentKind, CommentState, CommitId,
    LiveReview, Markdown, ReviewData, ReviewModel, RoundNumber,
};

fn data(status: Status, author: Option<&str>, reviewers: &[&str]) -> ReviewData {
    ReviewData {
        status,
        author: author.map(Actor::named),
        reviewers: reviewers.iter().copied().map(Actor::named).collect(),
        ..waiting_data()
    }
}

/// A time as the tests write it
fn at(text: &str) -> Instant {
    Instant::parse(text).expect("a time")
}

/// A review of `data`, referred to as CR-1, with one chain: a published comment by `top` at minute 0, and replies by
/// `replies` at the minutes after
fn talked(data: ReviewData, top: &str, replies: &[&str]) -> ReviewModel {
    let comment = |n: usize, by: &str| Comment {
        content: CommentContent {
            id: CommentId(format!("c{n}")),
            kind: CommentKind::Remark,
            author: Actor::named(by),
            body: Markdown::new("x"),
            state: CommentState::Published,
        },
        at: at(&format!("2026-11-18T10:{n:02}:00Z")),
    };
    ReviewModel::Live(LiveReview {
        identity: identity("CR-1"),
        data,
        baseline: CommitId::new(id("base")),
        chains: vec![Chain {
            id: ChainId("t1".into()),
            place: ChainPlace {
                anchor: Anchor::Review,
                made_in: RoundNumber::FIRST,
                snippet: None,
            },
            first: comment(0, top),
            replies: replies
                .iter()
                .enumerate()
                .map(|(i, by)| comment(i + 1, by))
                .collect(),
            resolution: None,
        }],
    })
}

/// ATM-606: what a review waits on the user for: its decision or round, or an answer they haven't answered yet
#[test]
fn a_review_waits_on_you_for_its_decision_or_for_an_answer_since_you_last_wrote() {
    let ana = Actor::named("Ana");
    let agent = Some("claude:a");
    let (review, answered) = (Some(WaitReason::Review), Some(WaitReason::Answered));
    for (case, talk, expected) in [
        // Its decision is yours: whatever was written
        (
            "open, you its reviewer",
            talked(data(Status::Waiting, agent, &["Ana"]), "Ana", &[]),
            review,
        ),
        // Sent back, the agent answered you after your comment
        (
            "sent back, answered",
            talked(
                data(Status::ChangesRequested, agent, &["Ana"]),
                "Ana",
                &["claude:a"],
            ),
            answered,
        ),
        // ...and you answered back: nothing new
        (
            "sent back, you wrote last",
            talked(
                data(Status::ChangesRequested, agent, &["Ana"]),
                "Ana",
                &["claude:a", "Ana"],
            ),
            None,
        ),
        // Someone else's review: you never wrote in it and aren't named
        (
            "not yours",
            talked(
                data(Status::ChangesRequested, agent, &["Bo"]),
                "Bo",
                &["claude:a"],
            ),
            None,
        ),
        // A draft waits on no one, even one naming you
        (
            "a draft naming you",
            talked(data(Status::Draft, agent, &["Ana"]), "claude:a", &[]),
            None,
        ),
        // A live review you wrote in, answered by its agent: its decision is yours anyway
        (
            "live, answered",
            talked(data(Status::Live, agent, &["Ana"]), "Ana", &["claude:a"]),
            review,
        ),
        // Your own review: the comments of others on it
        (
            "your own, commented on",
            talked(data(Status::Waiting, Some("Ana"), &["Bo"]), "Bo", &[]),
            answered,
        ),
        // Decided: nothing waits, answered or not
        (
            "approved",
            talked(
                data(Status::Approved, agent, &["Ana"]),
                "Ana",
                &["claude:a"],
            ),
            None,
        ),
        (
            "closed",
            talked(data(Status::Closed, agent, &["Ana"]), "Ana", &["claude:a"]),
            None,
        ),
    ] {
        assert_eq!(waiting_for(&talk, &ana), expected, "{case}");
    }
}

/// A draft is its author's alone: someone else's draft answers no one
#[test]
fn a_draft_reply_is_no_answer() {
    let ana = Actor::named("Ana");
    let mut talk = talked(
        data(Status::ChangesRequested, Some("claude:a"), &["Ana"]),
        "Ana",
        &["claude:a"],
    );
    let ReviewModel::Live(live) = &mut talk else {
        unreachable!("talked makes a live review")
    };
    live.chains[0].replies[0].content.state = CommentState::Draft;
    assert_eq!(waiting_for(&talk, &ana), None);
}

#[test]
fn a_review_needs_its_reviewers_while_open_and_its_author_once_sent_back() {
    let ana = Actor::named("Ana");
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
            needs(&data(status, author, reviewers), &ana),
            expected,
            "{status:?} {author:?} {reviewers:?}"
        );
    }
}

/// Of many reviews, those waiting on you, the longest waiting first, each with why; none of none
#[test]
fn the_reviews_waiting_on_you_come_longest_waiting_first() {
    let ana = Actor::named("Ana");
    assert_eq!(waiting_on(Vec::new(), &ana), Vec::new());
    let updated = |mut d: ReviewData, time: &str, reference: &str, top: &str| {
        d.updated = at(time);
        let mut review = talked(d, top, &[]);
        review.refer_to_as(ReviewRef(reference.into()));
        review
    };
    let newer = updated(
        data(Status::Waiting, Some("claude:a"), &["Ana"]),
        "2026-11-20T10:00:00Z",
        "CR-2",
        "claude:a",
    );
    let older = updated(
        data(Status::Waiting, Some("Ana"), &["Bo"]),
        "2026-11-19T10:00:00Z",
        "CR-1",
        "Bo",
    );
    let not_yours = updated(
        data(Status::Waiting, Some("claude:a"), &["Bo"]),
        "2026-11-18T10:00:00Z",
        "CR-3",
        "claude:a",
    );
    let expected = vec![
        WaitingReview {
            review: older.clone(),
            reason: WaitReason::Answered,
        },
        WaitingReview {
            review: newer.clone(),
            reason: WaitReason::Review,
        },
    ];
    assert_eq!(expected[0].review.identity().reference.0, "CR-1");
    assert_eq!(waiting_on(vec![newer, not_yours, older], &ana), expected);
}

#[test]
fn a_reason_is_served_as_a_word() {
    let served = |r: WaitReason| serde_json::to_value(r).unwrap();
    assert_eq!(served(WaitReason::Review), "review");
    assert_eq!(served(WaitReason::Answered), "answered");
}
