use super::{Reviews, Verdict, decides, is_author};
use crate::code_review::{CodeReview, Increment, LiveReview, Markdown};
use crate::memory::MemoryStore;
use crate::model::{
    Actor, Anchor, Chain, CommentId, FileChange, FileStatus, Patch, ReviewRef, Status,
};
use crate::records::new_live_review;
use crate::rules;
use crate::store::{ReviewFilter, ReviewStore};
use crate::test_support::{commit_round, opened, served, stored_round};
use atm_common::Error;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
fn agent() -> Actor {
    Actor::from("claude:0f56a916")
}
fn hakan() -> Actor {
    Actor::from("Hakan Serce")
}
fn changed(path: &str) -> FileChange {
    FileChange {
        path: path.into(),
        status: FileStatus::Modified,
        binary: false,
    }
}
fn patch_of(files: &[FileChange]) -> Patch {
    Patch(
        files
            .iter()
            .map(|f| match &f.status {
                FileStatus::Renamed { from } => format!(
                    "diff --git a/{from} b/{0}\nrename from {from}\nrename to {0}\n",
                    f.path
                ),
                _ => format!("diff --git a/{0} b/{0}\n", f.path),
            })
            .collect(),
    )
}
fn files_round(files: &[FileChange], by: &Actor) -> Increment {
    stored_round(None, &patch_of(files).0, by)
}
fn round(by: &Actor) -> Increment {
    commit_round(&"b2".repeat(20), by)
}
fn first_files() -> Vec<FileChange> {
    ["a.rs", "x", "crates/atm-cli/src/process.rs"]
        .map(changed)
        .to_vec()
}
fn new_review(status: Status) -> CodeReview {
    review_from(status, Some(&"a1".repeat(20)))
}
fn files_review(status: Status) -> CodeReview {
    review_from(status, None)
}
fn review_from(status: Status, baseline: Option<&str>) -> CodeReview {
    let mut review = opened(
        "Claim hold on Windows",
        status,
        &["ATM-482"],
        Some(&agent()),
        baseline,
    );
    review.data.summary = Markdown::new("The watcher found its shell as pid 0.");
    review.data.reviewers = vec![hakan()];
    review
}
fn new_live() -> LiveReview {
    new_live_review(
        "Working on it",
        Some(agent()),
        vec![hakan()],
        atm_common::ObjectId::parse(&"a1".repeat(20)).unwrap(),
    )
}
fn on(path: &str, round: u32) -> Anchor {
    Anchor {
        round: Some(round),
        path: Some(path.into()),
        lines: Some((40, 41)),
        quote: Some("let shell = 0;\nlet pid = 0;".into()),
        ..Anchor::default()
    }
}
fn cr(n: u32) -> ReviewRef {
    ReviewRef::numbered(n)
}
fn status(store: &MemoryStore, n: u32) -> Status {
    store.review(&cr(n)).unwrap().data().status
}
fn someone() -> Actor {
    Actor::from("someone else")
}
fn at(store: &mut MemoryStore, status: Status) -> ReviewRef {
    let header =
        crate::records::keep_opened(store, new_review(Status::Waiting), &round(&agent())).unwrap();
    let review = store.review(&header.reference).unwrap();
    crate::records::change_data(store, &review, |data| data.status = status).unwrap();
    header.reference
}
const TABLE_STATUSES: [Status; 6] = [
    Status::Draft,
    Status::Waiting,
    Status::Live,
    Status::ChangesRequested,
    Status::Approved,
    Status::Closed,
];
const TABLE_EVENTS: [&str; 9] = [
    "ask", "round", "approve", "request", "comment", "close", "reopen", "tasks", "summary",
];
type Row = (Status, &'static str, Result<Option<Status>, &'static str>);
fn table_event(name: &str) -> super::ReviewEvent<'static> {
    use super::ReviewEvent;
    match name {
        "ask" => ReviewEvent::AskForReview,
        "round" => ReviewEvent::Round,
        "approve" | "request" | "comment" => ReviewEvent::Submit {
            verdict: match name {
                "approve" => Verdict::Approve,
                "request" => Verdict::RequestChanges,
                _ => Verdict::Comment,
            },
            overriding: None,
            also_open: &[],
        },
        "close" => ReviewEvent::Close,
        "reopen" => ReviewEvent::Reopen,
        "tasks" => ReviewEvent::SetTasks,
        "baseline" => ReviewEvent::SetBaseline,
        _ => ReviewEvent::EditSummary,
    }
}
fn table_by(name: &str) -> Actor {
    match name {
        "ask" | "round" | "summary" => agent(),
        _ => hakan(),
    }
}
fn review_rows() -> Vec<Row> {
    use Status::{Approved, ChangesRequested, Closed, Draft, Live, Waiting};
    let mut rows: Vec<Row> = vec![
        (Draft, "ask", Ok(Some(Waiting))),
        (Waiting, "ask", Err("it can't be asked for again")),
        (Live, "ask", Err("it can't be asked for again")),
        (ChangesRequested, "ask", Err("it can't be asked for again")),
        (Approved, "ask", Err("it can't be asked for again")),
        (Closed, "ask", Err("it can't be asked for again")),
        (Draft, "round", Ok(None)),
        (Waiting, "round", Ok(None)),
        (Live, "round", Err("it can't have a round")),
        (ChangesRequested, "round", Ok(Some(Waiting))),
        (Approved, "round", Ok(Some(Waiting))),
        (Closed, "round", Ok(Some(Waiting))),
        (Approved, "reopen", Ok(Some(Waiting))),
        (Closed, "reopen", Ok(Some(Waiting))),
        (Draft, "approve", Err("it can't be approved")),
        (Waiting, "approve", Ok(Some(Approved))),
        (Live, "approve", Err("it can't be approved")),
        (ChangesRequested, "approve", Ok(Some(Approved))),
        (Draft, "request", Err("it can't be sent back")),
        (Waiting, "request", Ok(Some(ChangesRequested))),
        (Live, "request", Err("it can't be sent back")),
        (ChangesRequested, "request", Err("it can't be sent back")),
    ];
    for status in [Draft, Waiting, Live, ChangesRequested] {
        rows.push((status, "comment", Ok(None)));
        rows.push((status, "close", Ok(Some(Closed))));
        rows.push((status, "reopen", Err("it can't be reopened")));
        rows.push((status, "tasks", Ok(None)));
        rows.push((status, "summary", Ok(None)));
    }
    rows.push((Live, "baseline", Ok(None)));
    for status in [Draft, Waiting, ChangesRequested, Approved, Closed] {
        rows.push((status, "baseline", Err("it can't change its baseline")));
    }
    let ended_words = [
        ("approve", "it can't be submitted on"),
        ("request", "it can't be submitted on"),
        ("comment", "it can't be submitted on"),
        ("close", "it can't be closed"),
        ("tasks", "it can't change its tasks"),
        ("summary", "it can't change its summary"),
    ];
    for (what, words) in ended_words {
        rows.push((Approved, what, Err(words)));
        rows.push((Closed, what, Err(words)));
    }
    rows
}
fn is_refused(result: &Result<impl std::fmt::Debug, Error>) -> bool {
    matches!(result, Err(Error::Refused(_)))
}
fn is_not_now(result: &Result<impl std::fmt::Debug, Error>) -> bool {
    matches!(result, Err(Error::Failed { .. }))
}

mod comments;
mod deciding;
mod docs;
mod rounds;
mod table;
