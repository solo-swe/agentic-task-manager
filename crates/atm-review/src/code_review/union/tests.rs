use atm_common::review::{ChainId, CommentId};
use atm_common::{Actor, Instant, TaskHandle};

use super::super::test_support;
use super::super::{
    Anchor, Chain, ChainPlace, CodeReview, Comment, CommentContent, CommentKind, CommentState,
    CommitCodeVersion, CommitId, Markdown, Round, RoundContent, RoundNumber,
};

fn at(seconds: u32) -> Instant {
    Instant::parse(&format!("2026-12-31T10:00:{seconds:02}Z")).unwrap()
}

fn said(id: &str, author: &str, body: &str, seconds: u32) -> Comment {
    Comment {
        content: CommentContent {
            id: CommentId(id.into()),
            kind: CommentKind::Remark,
            author: Actor::from(author),
            body: Markdown::new(body),
            state: CommentState::Published,
        },
        at: at(seconds),
    }
}

fn chain(id: &str, first: Comment, replies: Vec<Comment>, round: u32) -> Chain {
    Chain {
        id: ChainId(id.into()),
        place: ChainPlace {
            anchor: Anchor::Review,
            made_in: RoundNumber::new(round).unwrap(),
            snippet: None,
        },
        first,
        replies,
        resolution: None,
    }
}

fn round(number: u32) -> Round {
    Round {
        content: RoundContent {
            number: RoundNumber::new(number).unwrap(),
            version: Box::new(CommitCodeVersion {
                commit: CommitId::new(atm_vcs::fake::id(&format!("r{number}"))),
            }),
            note: Markdown::new("round"),
            by: Actor::from("claude:a"),
        },
        at: at(number),
    }
}

fn review(rounds: u32, chains: Vec<Chain>) -> CodeReview {
    let mut review = CodeReview::new(
        test_support::identity("CR-1"),
        test_support::waiting_data(),
        vec![TaskHandle::parse("ATM-1").unwrap()],
        CommitId::new(atm_vcs::fake::id("base")),
    );
    for n in 1..=rounds {
        review.restore_round(round(n)).unwrap();
    }
    for c in chains {
        review.add_chain(c).unwrap();
    }
    review
}

fn ids(review: &CodeReview) -> Vec<(String, Vec<(String, String)>)> {
    review
        .chains()
        .iter()
        .map(|c| {
            let comments = c
                .comments()
                .map(|m| (m.content.id.0.clone(), m.content.body.as_str().to_owned()))
                .collect();
            (c.id.0.clone(), comments)
        })
        .collect()
}

fn owned(pairs: &[(&str, &[(&str, &str)])]) -> Vec<(String, Vec<(String, String)>)> {
    pairs
        .iter()
        .map(|(chain, comments)| {
            let comments = comments
                .iter()
                .map(|(id, body)| ((*id).to_owned(), (*body).to_owned()))
                .collect();
            ((*chain).to_owned(), comments)
        })
        .collect()
}

#[test]
fn a_chain_only_the_other_copy_has_should_be_added_under_ids_this_copy_hasnt() {
    let mut ours = review(
        1,
        vec![chain("t1", said("c1", "Hakan", "Ours.", 1), vec![], 1)],
    );
    let theirs = review(
        1,
        vec![chain("t1", said("c1", "Ada", "Theirs.", 2), vec![], 1)],
    );
    assert_eq!(ours.unite(&theirs), 1);
    assert_eq!(
        ids(&ours),
        owned(&[("t1", &[("c1", "Ours.")]), ("t2", &[("c2", "Theirs.")])])
    );
}

#[test]
fn a_reply_only_the_other_copy_has_should_join_its_chain_in_time_order_the_shared_ones_once() {
    let first = said("c1", "Hakan", "Why?", 1);
    let mut ours = review(
        1,
        vec![chain(
            "t1",
            first.clone(),
            vec![said("c2", "Bo", "Because.", 3)],
            1,
        )],
    );
    let theirs = review(
        1,
        vec![chain(
            "t1",
            first,
            vec![
                said("c2", "Ada", "Earlier.", 2),
                said("c3", "Bo", "Because.", 3),
            ],
            1,
        )],
    );
    assert_eq!(ours.unite(&theirs), 1);
    assert_eq!(
        ids(&ours),
        owned(&[(
            "t1",
            &[("c1", "Why?"), ("c3", "Earlier."), ("c2", "Because.")]
        )])
    );
}

#[test]
fn the_same_review_twice_should_gain_nothing() {
    let copy = review(
        1,
        vec![chain("t1", said("c1", "Hakan", "One.", 1), vec![], 1)],
    );
    let mut ours = copy.clone();
    assert_eq!(ours.unite(&copy), 0);
    assert_eq!(ours, copy);
}

#[test]
fn the_other_copys_later_rounds_should_be_added_and_a_chain_made_in_one_kept() {
    let mut ours = review(1, vec![]);
    let theirs = review(
        2,
        vec![chain("t1", said("c1", "Ada", "On round 2.", 5), vec![], 2)],
    );
    assert_eq!(ours.unite(&theirs), 2);
    assert_eq!(ours.rounds().len(), 2);
    assert_eq!(ids(&ours), owned(&[("t1", &[("c1", "On round 2.")])]));
}
