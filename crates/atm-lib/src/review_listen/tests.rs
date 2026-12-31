use serde_json::{Value, json};

use super::*;
use crate::reviews::test_support::model_of;
use crate::reviews::{Actor, CommentId, ReviewId};
use atm_common::Instant;
use atm_review::code_review::{
    Anchor, ChainPlace, CommentContent, CommentKind, CommentState, Markdown, RoundNumber, Snippet,
};
use atm_review::model::ChainId;
fn at(text: &str) -> Instant {
    Instant::parse(text).expect("a time")
}
fn comment(id: &str, author: &str, body: &str) -> Comment {
    Comment {
        content: CommentContent {
            id: CommentId(id.into()),
            kind: CommentKind::Remark,
            author: Actor::from(author),
            body: Markdown::new(body),
            state: CommentState::Published,
        },
        at: at("2026-11-17T10:00:00Z"),
    }
}
fn chain(path: Option<&str>, first: Comment, replies: Vec<Comment>) -> Chain {
    Chain {
        id: ChainId("t1".into()),
        place: ChainPlace {
            anchor: path.map_or(Anchor::Review, |p| {
                Anchor::Line(atm_vcs::LineOrigin {
                    commit: atm_common::ObjectId::parse(&"1".repeat(40)).unwrap(),
                    path: atm_common::ProjectPath::parse(p).unwrap(),
                    line: atm_vcs::LineNumber(3),
                })
            }),
            made_in: RoundNumber::FIRST,
            snippet: path.map(|_| Snippet::new("three\nfour")),
        },
        first,
        replies,
        resolution: None,
    }
}
fn review_header(status: Status, tasks: &[&str]) -> ReviewHeader {
    ReviewHeader {
        id: ReviewId("r".into()),
        reference: ReviewRef("CR-1".into()),
        number: 1,
        title: "T".into(),
        status,
        tasks: tasks
            .iter()
            .map(|t| atm_common::TaskHandle::parse(t).unwrap())
            .collect(),
        author: Some(Actor::from("claude:me")),
        worker: None,
        reviewers: Vec::new(),
        baseline: None,
        created: Instant::EPOCH,
        updated: Instant::EPOCH,
    }
}
fn review(status: Status, tasks: &[&str]) -> ReviewModel {
    model_of(&review_header(status, tasks))
}
fn files(list: &[&str]) -> Vec<String> {
    list.iter().map(|f| (*f).to_string()).collect()
}
fn work() -> Work {
    Work {
        held: Some(atm_common::TaskHandle::parse("ATM-1").unwrap()),
        tasks: vec![
            (
                atm_common::TaskHandle::parse("ATM-1").unwrap(),
                files(&["src/a.rs"]),
            ),
            (
                atm_common::TaskHandle::parse("ATM-2").unwrap(),
                files(&["docs/"]),
            ),
        ],
        others: vec![(
            atm_common::TaskHandle::parse("ATM-3").unwrap(),
            files(&["src/b.rs"]),
        )],
        uncommitted: files(&["src/c.rs", "src/b.rs"]),
    }
}
fn about(review: &ReviewModel, chain: &Chain) -> String {
    match about_my_work(
        &work(),
        &Actor::from("claude:me"),
        review,
        chain,
        &chain.first,
    ) {
        Ownership::No | Ownership::Never => NOT_MINE.into(),
        Ownership::About(task) => task.map_or_else(|| NO_TASK.into(), |t| t.to_string()),
    }
}
const NOT_MINE: &str = "not mine";
const NO_TASK: &str = "no task";
fn by_hakan(path: Option<&str>, body: &str) -> Chain {
    chain(path, comment("c1", "Hakan", body), Vec::new())
}
fn whole_review() -> Chain {
    by_hakan(None, "")
}
fn numbered(n: u32, status: Status, author: &str, tasks: &[&str], updated: &str) -> ReviewModel {
    let mut h = review_header(status, tasks);
    h.number = n;
    h.reference = ReviewRef(format!("CR-{n}"));
    h.author = Some(Actor::from(author));
    h.updated = at(updated);
    model_of(&h)
}

mod cursor;
mod heard;
mod inbox;
mod lease;
mod listener;
mod listening;
mod upstream;
mod work;
