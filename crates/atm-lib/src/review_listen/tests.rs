use serde_json::{Value, json};

use super::*;
use crate::reviews::test_support::model_of;
use crate::reviews::{Actor, CommentId, ReviewId};
use atm_common::Instant;
use atm_review::code_review::{
    Anchor, ChainPlace, CommentContent, CommentKind, CommentState, Markdown, RoundNumber, Snippet,
};
use atm_review::model::ChainId;
/// A time as the tests write it
fn at(text: &str) -> Instant {
    Instant::parse(text).expect("a time")
}
/// `author`'s published remark `id`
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
/// Chain `t1`, begun by `first`, with `replies`: on lines 3-4 of `path`, or on the whole review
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
/// The header CR-1 has, the agent's, of `tasks`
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
/// CR-1, the agent's, of `tasks`, with no chain
fn review(status: Status, tasks: &[&str]) -> ReviewModel {
    model_of(&review_header(status, tasks))
}
fn files(list: &[&str]) -> Vec<String> {
    list.iter().map(|f| (*f).to_string()).collect()
}
/// The agent held ATM-1 (src/a.rs, now) and finished ATM-2 (docs/); ATM-3, another's, names src/b.rs; src/c.rs
/// and src/b.rs are changed in its working copy.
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
/// Whether the chain's first comment is the agent's, in words: `not mine`, `no task` (the agent's, about none of
/// its tasks), or the task's key.
fn about(review: &ReviewModel, chain: &Chain) -> String {
    match about_my_work(
        &work(),
        &Actor::from("claude:me"),
        review,
        chain,
        &chain.first,
    ) {
        Ownership::No => NOT_MINE.into(),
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
/// CR-`n`, `author`'s, of `tasks`, last changed at `updated`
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
