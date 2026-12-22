//! A review in the model as the rules read it: its rounds, a published comment with its chain, and its open chains'
//! first comments (CR-520, ATM-1080).

use atm_common::review::{ChainId, CommentId, ReviewId, ReviewRef};
use atm_common::{Actor, Instant};
use atm_vcs::fake::id;

use super::super::test_support::{identity, waiting_data};
use super::super::{
    Anchor, Chain, ChainPlace, CommentContent, CommentKind, CommentState, CommitId, LiveReview,
    Markdown, Resolution, RoundNumber,
};
use super::*;

const AT: &str = "2026-12-22T10:00:00Z";

fn comment(id: &str, kind: CommentKind, state: CommentState) -> Comment {
    Comment {
        content: CommentContent {
            id: CommentId(id.to_owned()),
            kind,
            author: Actor::named("Hakan Serce"),
            body: Markdown::new(id),
            state,
        },
        at: Instant::parse(AT).unwrap(),
    }
}

/// Chain `id` on the whole review, begun by `first`, with `replies`
fn chain(id: &str, first: Comment, replies: Vec<Comment>) -> Chain {
    Chain {
        id: ChainId(id.to_owned()),
        place: ChainPlace {
            anchor: Anchor::Review,
            made_in: RoundNumber::FIRST,
            snippet: None,
        },
        first,
        replies,
        resolution: None,
    }
}

fn published(id: &str) -> Comment {
    comment(id, CommentKind::Remark, CommentState::Published)
}

fn live(chains: Vec<Chain>) -> ReviewModel {
    ReviewModel::Live(LiveReview {
        identity: identity("CR-7"),
        data: waiting_data(),
        baseline: CommitId::new(id("base")),
        chains,
    })
}

#[test]
fn an_identity_numbered_is_referred_to_by_its_number_until_its_store_says_otherwise() {
    let mut review = live(Vec::new());
    let numbered = ReviewIdentity::numbered(ReviewId("r9".into()), 9);
    assert_eq!(numbered.reference, ReviewRef("CR-9".into()));
    review.refer_to_as(ReviewRef("CR-7.1".into()));
    assert_eq!(review.identity().reference, ReviewRef("CR-7.1".into()));
}

#[test]
fn a_live_review_has_no_rounds_and_covers_no_task() {
    let review = live(Vec::new());
    assert!(matches!(review.rounds(), []));
    assert!(matches!(review.covers(), []));
}

/// A first comment or a reply is found with the chain it is in; a draft is its author's alone, and no comment is none
#[test]
fn a_published_comment_is_found_with_its_chain_and_a_draft_never() {
    let review = live(vec![
        chain("k1", published("c1"), vec![published("c2")]),
        chain(
            "k2",
            comment("c3", CommentKind::Remark, CommentState::Draft),
            Vec::new(),
        ),
    ]);
    let found = |c: &str| {
        review
            .published_comment(&CommentId(c.into()))
            .map(|(chain, comment)| (chain.id.0.clone(), comment.content.id.0.clone()))
    };
    assert_eq!(found("c1"), Some(("k1".into(), "c1".into())));
    assert_eq!(found("c2"), Some(("k1".into(), "c2".into())));
    assert_eq!(found("c3"), None);
    assert_eq!(found("c9"), None);
}

/// Open: a published remark's chain with no resolution. A resolved chain, a poke and a draft's chain aren't
#[test]
fn the_open_comments_are_the_first_of_each_unresolved_published_remark_chain() {
    let mut resolved = chain("k2", published("c2"), Vec::new());
    resolved.resolution = Some(Resolution {
        by: Actor::named("Hakan Serce"),
        at: Instant::parse(AT).unwrap(),
    });
    let review = live(vec![
        chain("k1", published("c1"), vec![published("c1r")]),
        resolved,
        chain(
            "k3",
            comment("c3", CommentKind::Poke, CommentState::Published),
            Vec::new(),
        ),
        chain(
            "k4",
            comment("c4", CommentKind::Remark, CommentState::Draft),
            Vec::new(),
        ),
    ]);
    let open: Vec<&str> = review
        .open_comments()
        .map(|c| c.content.id.0.as_str())
        .collect();
    assert_eq!(open, ["c1"]);
}

/// The next IDs follow the highest the review's chains hold, a reply's too; a review with none starts at 1
#[test]
fn the_next_chain_and_comment_ids_follow_the_highest_the_review_holds() {
    let empty = live(Vec::new());
    assert_eq!(empty.next_chain_id(), ChainId("t1".into()));
    assert_eq!(empty.next_comment_id(), CommentId("c1".into()));
    let review = live(vec![
        chain("t1", published("c1"), vec![published("c7")]),
        chain("t3-2", published("c2"), Vec::new()),
    ]);
    assert_eq!(review.next_chain_id(), ChainId("t4".into()));
    assert_eq!(review.next_comment_id(), CommentId("c8".into()));
}

/// A review the opener numbers before its store does: number 0, referred to by its ID's number
#[test]
fn an_identity_to_number_has_its_id_and_no_number_yet() {
    let id = ReviewId("r9".into());
    let identity = ReviewIdentity::to_number(id.clone());
    assert_eq!(identity.id, id);
    assert_eq!(identity.number, 0);
}
