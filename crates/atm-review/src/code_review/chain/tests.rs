//! ADR-018 §3, §4.1 and §11.1: a review's chains, drafts among them, and the approval rule they decide, each case a
//! row. Hakan reads and approves; Ana is another reviewer; the agent wrote the work.

use atm_common::review::{ChainId, CommentId};
use atm_common::{Actor, Instant, TaskHandle};
use atm_vcs::fake::{FakeRepository, id};

use super::super::{CodeReview, CommitId};
use super::*;

fn hakan() -> Actor {
    Actor::named("Hakan Serce")
}

fn ana() -> Actor {
    Actor::named("Ana")
}

fn at() -> Instant {
    Instant::parse("2026-12-19T10:00:00Z").unwrap()
}

fn comment(id: &str, author: &Actor, state: CommentState) -> Comment {
    Comment {
        content: CommentContent {
            id: CommentId(id.to_owned()),
            kind: CommentKind::Remark,
            author: author.clone(),
            body: Markdown::new(id),
            state,
        },
        at: at(),
    }
}

/// Chain `id`, begun by `author`'s comment in `state`, open or resolved
fn chain(id: &str, author: &Actor, state: CommentState, resolved: bool) -> Chain {
    Chain {
        id: ChainId(id.to_owned()),
        place: ChainPlace {
            anchor: Anchor::Review,
            made_in: RoundNumber::FIRST,
            snippet: None,
        },
        first: comment(&format!("{id}c"), author, state),
        replies: Vec::new(),
        resolution: resolved.then(|| Resolution {
            by: hakan(),
            at: at(),
        }),
    }
}

/// CR-7 with one round, and `chains`
fn review(chains: Vec<Chain>) -> CodeReview {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("f.rs", Some(b"base"))]);
    repo.commit_on_head("a", "a", &[("f.rs", Some(b"a"))]);
    let mut review = CodeReview::new(
        super::super::test_support::identity("CR-7"),
        super::super::test_support::waiting_data(),
        vec![TaskHandle::parse("ATM-1130").unwrap()],
        CommitId::new(id("base")),
    );
    review
        .add_round(
            CommitId::new(id("a")),
            Markdown::new("a"),
            (Actor::named("claude:7"), at()),
            &*repo.handle(),
        )
        .unwrap();
    for chain in chains {
        review.add_chain(chain).unwrap();
    }
    review
}

#[test]
fn approval_is_refused_while_a_chain_its_reader_can_see_is_open() {
    use CommentState::{Draft, Published};
    let with_draft_reply = || {
        let mut resolved = chain("t1", &ana(), Published, true);
        resolved.replies.push(comment("r1", &hakan(), Draft));
        resolved
    };
    let cases: Vec<(&str, Vec<Chain>, Option<&str>)> = vec![
        ("no chains", vec![], None),
        (
            "all resolved",
            vec![
                chain("t1", &ana(), Published, true),
                chain("t2", &hakan(), Published, true),
            ],
            None,
        ),
        (
            "one open, published",
            vec![chain("t1", &ana(), Published, false)],
            Some("t1"),
        ),
        (
            "one open, begun by the reader's own draft",
            vec![chain("t1", &hakan(), Draft, false)],
            Some("t1"),
        ),
        (
            "one open, begun by another person's draft, which the reader can't see",
            vec![chain("t1", &ana(), Draft, false)],
            None,
        ),
        (
            "a resolved chain with a draft reply",
            vec![with_draft_reply()],
            None,
        ),
        (
            "every open chain the reader sees, named",
            vec![
                chain("t1", &ana(), Published, false),
                chain("t2", &ana(), Published, true),
                chain("t3", &hakan(), Draft, false),
                chain("t4", &ana(), Draft, false),
            ],
            Some("t1, t3"),
        ),
    ];
    for (case, chains, open) in cases {
        let got = review(chains).approval(&hakan());
        match open {
            None => got.unwrap_or_else(|e| panic!("{case}: {e}")),
            Some(open) => assert_eq!(
                got.unwrap_err().to_string(),
                format!("CR-7 can't be approved while comments are open: {open}"),
                "{case}"
            ),
        }
    }
}

#[test]
fn a_draft_published_is_counted_for_everyone() {
    let mut review = review(vec![chain("t1", &ana(), CommentState::Draft, false)]);
    review.approval(&hakan()).unwrap();
    review
        .chain_mut(&ChainId("t1".into()))
        .unwrap()
        .publish(&CommentId("t1c".into()), &ana())
        .unwrap();
    let refused = review.approval(&hakan()).unwrap_err();
    assert!(refused.to_string().ends_with("open: t1"), "{refused}");
}

#[test]
fn a_draft_is_shown_to_its_author_only_and_a_published_chain_to_everyone() {
    let draft = chain("t1", &ana(), CommentState::Draft, false);
    assert!(draft.visible_to(&ana()));
    assert!(!draft.visible_to(&hakan()));
    let published = chain("t2", &ana(), CommentState::Published, false);
    assert!(published.visible_to(&ana()));
    assert!(published.visible_to(&hakan()));
}

#[test]
fn a_chains_comments_are_its_first_then_its_replies_oldest_first() {
    let mut thread = chain("t1", &ana(), CommentState::Published, false);
    thread
        .replies
        .push(comment("r1", &hakan(), CommentState::Published));
    thread
        .replies
        .push(comment("r2", &ana(), CommentState::Draft));
    let ids: Vec<&str> = thread.comments().map(|c| c.content.id.0.as_str()).collect();
    assert_eq!(ids, ["t1c", "r1", "r2"]);
}

/// What everyone sees of a chain: its first comment answering none, each published reply answering it; nothing of a
/// chain begun by a draft
#[test]
fn a_chains_published_comments_each_answer_its_first_and_a_drafts_chain_has_none() {
    let mut thread = chain("t1", &ana(), CommentState::Published, false);
    thread
        .replies
        .push(comment("r1", &hakan(), CommentState::Published));
    thread
        .replies
        .push(comment("r2", &ana(), CommentState::Draft));
    thread
        .replies
        .push(comment("r3", &ana(), CommentState::Published));
    let pairs: Vec<(&str, Option<&str>)> = thread
        .published()
        .into_iter()
        .map(|(c, answered)| {
            (
                c.content.id.0.as_str(),
                answered.map(|a| a.content.id.0.as_str()),
            )
        })
        .collect();
    assert_eq!(
        pairs,
        [("t1c", None), ("r1", Some("t1c")), ("r3", Some("t1c"))]
    );
    let draft = chain("t2", &ana(), CommentState::Draft, false);
    assert_eq!(draft.published(), []);
}

#[test]
fn only_its_author_publishes_a_draft_and_publishing_a_published_comment_changes_nothing() {
    let mut thread = chain("t1", &ana(), CommentState::Draft, false);
    thread
        .replies
        .push(comment("r1", &hakan(), CommentState::Draft));
    let refused = thread
        .publish(&CommentId("t1c".into()), &hakan())
        .unwrap_err();
    assert!(
        refused.to_string().contains("only they can publish it"),
        "{refused}"
    );
    assert_eq!(thread.first.content.state, CommentState::Draft);
    // A reply's draft, by its author
    thread.publish(&CommentId("r1".into()), &hakan()).unwrap();
    assert_eq!(thread.replies[0].content.state, CommentState::Published);
    // Published already: anyone asking changes nothing
    thread.publish(&CommentId("r1".into()), &ana()).unwrap();
    assert_eq!(thread.replies[0].content.state, CommentState::Published);
    let missing = thread.publish(&CommentId("c9".into()), &ana()).unwrap_err();
    assert!(
        missing.to_string().contains("t1 has no comment c9"),
        "{missing}"
    );
}

#[test]
fn a_chain_of_an_id_the_review_has_or_made_in_a_round_it_hasnt_is_refused() {
    let mut review = review(vec![chain("t1", &ana(), CommentState::Published, false)]);
    let again = review
        .add_chain(chain("t1", &hakan(), CommentState::Published, false))
        .unwrap_err();
    assert!(
        again.to_string().contains("has a chain t1 already"),
        "{again}"
    );
    let mut later = chain("t2", &ana(), CommentState::Published, false);
    later.place.made_in = RoundNumber::FIRST.next();
    let refused = review.add_chain(later).unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("made in round 2, which it hasn't"),
        "{refused}"
    );
    assert_eq!(review.chains().len(), 1, "nothing added");
    let missing = review.chain_mut(&ChainId("t9".into())).unwrap_err();
    assert!(
        missing.to_string().contains("CR-7 has no chain t9"),
        "{missing}"
    );
}
