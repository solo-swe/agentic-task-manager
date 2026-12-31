use atm_common::review::{ChainId, CommentId};
use atm_common::{Actor, Instant, TaskHandle};

use super::merge_copies;
use crate::code_review::test_support;
use crate::code_review::{
    Anchor, Chain, ChainPlace, CodeReview, Comment, CommentContent, CommentKind, CommentState,
    CommitCodeVersion, CommitId, Markdown, Resolution, ReviewModel, Round, RoundContent,
    RoundNumber,
};
use crate::model::Status;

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

fn chain(id: &str, first: Comment) -> Chain {
    Chain {
        id: ChainId(id.into()),
        place: ChainPlace {
            anchor: Anchor::Review,
            made_in: RoundNumber::FIRST,
            snippet: None,
        },
        first,
        replies: Vec::new(),
        resolution: None,
    }
}

fn base() -> CodeReview {
    let mut review = CodeReview::new(
        test_support::identity("CR-1"),
        test_support::waiting_data(),
        vec![TaskHandle::parse("ATM-1").unwrap()],
        CommitId::new(atm_vcs::fake::id("base")),
    );
    review
        .restore_round(Round {
            content: RoundContent {
                number: RoundNumber::FIRST,
                version: Box::new(CommitCodeVersion {
                    commit: CommitId::new(atm_vcs::fake::id("r1")),
                }),
                note: Markdown::new("round"),
                by: Actor::from("claude:a"),
            },
            at: at(1),
        })
        .unwrap();
    review
        .add_chain(chain("t1", said("c1", "Hakan", "Why?", 2)))
        .unwrap();
    review
}

fn commented(
    mut review: CodeReview,
    id: &str,
    chain_id: &str,
    body: &str,
    seconds: u32,
) -> CodeReview {
    review
        .add_chain(chain(chain_id, said(id, "Ada", body, seconds)))
        .unwrap();
    review.data.updated = at(seconds);
    review
}

fn merged(base: Option<&CodeReview>, ours: &CodeReview, theirs: &CodeReview) -> CodeReview {
    let model = |review: &CodeReview| ReviewModel::Code(review.clone());
    let base = base.map(model);
    match merge_copies(base.as_ref(), &model(ours), &model(theirs)).unwrap() {
        ReviewModel::Code(review) => review,
        ReviewModel::Live(_) => panic!("a code review"),
    }
}

fn bodies(review: &CodeReview) -> Vec<String> {
    review
        .chains()
        .iter()
        .flat_map(Chain::comments)
        .map(|c| c.content.body.as_str().to_owned())
        .collect()
}

#[test]
fn a_review_closed_on_one_side_should_stay_closed_when_the_other_only_commented_later() {
    let mut ours = base();
    ours.data.status = Status::Closed;
    ours.data.updated = at(5);
    let theirs = commented(base(), "c2", "t2", "Later.", 9);
    let review = merged(Some(&base()), &ours, &theirs);
    assert_eq!(review.data.status, Status::Closed);
    assert_eq!(bodies(&review), ["Why?", "Later."]);
}

#[test]
fn a_chain_reopened_on_one_side_should_stay_open_when_the_other_changed_nothing() {
    let mut resolved = base();
    resolved
        .chain_mut(&ChainId("t1".into()))
        .unwrap()
        .resolution = Some(Resolution {
        by: Actor::from("Hakan"),
        at: at(3),
    });
    let ours = base();
    let review = merged(Some(&resolved), &ours, &resolved);
    assert_eq!(review.chains()[0].resolution, None);
}

#[test]
fn a_comment_edited_on_one_side_should_be_one_comment_with_the_new_words() {
    let mut theirs = base();
    theirs
        .chain_mut(&ChainId("t1".into()))
        .unwrap()
        .first
        .content
        .body = Markdown::new("Why, really?");
    let ours = commented(base(), "c2", "t2", "Ours.", 6);
    let review = merged(Some(&base()), &ours, &theirs);
    assert_eq!(bodies(&review), ["Why, really?", "Ours."]);
}

#[test]
fn with_no_base_the_later_copys_status_and_resolutions_should_win_and_both_copies_comments_stay() {
    let older = commented(base(), "c2", "t2", "Older.", 4);
    let mut later = base();
    later.data.status = Status::Closed;
    later.chain_mut(&ChainId("t1".into())).unwrap().resolution = Some(Resolution {
        by: Actor::from("Hakan"),
        at: at(8),
    });
    later.data.updated = at(9);
    for (ours, theirs) in [(&older, &later), (&later, &older)] {
        let review = merged(None, ours, theirs);
        assert_eq!(review.data.status, Status::Closed);
        assert!(review.chains()[0].resolution.is_some(), "t1 resolved");
        let mut said = bodies(&review);
        said.sort();
        assert_eq!(said, ["Older.", "Why?"]);
    }
}

#[test]
fn with_no_base_and_both_copies_updated_at_once_theirs_should_win() {
    let ours = base();
    let mut theirs = base();
    theirs.data.status = Status::Closed;
    theirs.chain_mut(&ChainId("t1".into())).unwrap().resolution = Some(Resolution {
        by: Actor::from("Hakan"),
        at: at(1),
    });
    let review = merged(None, &ours, &theirs);
    assert_eq!(review.data.status, Status::Closed);
    assert!(review.chains()[0].resolution.is_some(), "t1 resolved");
}
