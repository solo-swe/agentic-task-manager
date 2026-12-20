use serde_json::{Value, json};

use super::*;
use crate::reviews::{Actor, Anchor, CommentId, ReviewId};
use atm_common::Instant;
use atm_review::model::ChainId;
/// A time as the tests write it
fn at(text: &str) -> Instant {
    Instant::parse(text).expect("a time")
}
fn comment(id: &str, author: &str, body: &str, replies: Vec<Comment>) -> Comment {
    Comment {
        id: CommentId(id.into()),
        author: Actor::from(author),
        at: at("2026-11-17T10:00:00Z"),
        body: body.into(),
        resolved: None,
        poke: false,
        replies,
    }
}
fn chain(path: Option<&str>, comments: Vec<Comment>) -> Chain {
    Chain {
        id: ChainId("t1".into()),
        anchor: Anchor {
            round: Some(1),
            path: path.map(String::from),
            lines: path.map(|_| (3, 4)),
            ..Anchor::default()
        },
        comments,
    }
}
fn review(status: Status, tasks: &[&str]) -> Review {
    Review {
        header: ReviewHeader {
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
        },
        summary: String::new(),
        chains: Vec::new(),
        rounds: Vec::new(),
    }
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
fn about(review: &Review, chain: &Chain) -> String {
    let c = &chain.comments[0];
    match about_my_work(&work(), &Actor::from("claude:me"), review, chain, c) {
        Ownership::No => NOT_MINE.into(),
        Ownership::About(task) => task.map_or_else(|| NO_TASK.into(), |t| t.to_string()),
    }
}
const NOT_MINE: &str = "not mine";
const NO_TASK: &str = "no task";
fn by_hakan(path: Option<&str>, body: &str) -> Chain {
    chain(path, vec![comment("c1", "Hakan", body, Vec::new())])
}
fn whole_review() -> Chain {
    chain(None, Vec::new())
}
fn header(n: u32, status: Status, author: &str, tasks: &[&str], updated: &str) -> ReviewHeader {
    let mut h = review(status, tasks).header;
    h.number = n;
    h.reference = ReviewRef(format!("CR-{n}"));
    h.author = Some(Actor::from(author));
    h.updated = at(updated);
    h
}

mod cursor;
mod heard;
mod inbox;
mod lease;
mod listener;
mod listening;
mod upstream;
mod work;
