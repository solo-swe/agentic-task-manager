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
/// A round's file, changed.
fn changed(path: &str) -> FileChange {
    FileChange {
        path: path.into(),
        status: FileStatus::Modified,
        binary: false,
    }
}
/// The change of `files`, as git writes it: what a round that stored its change lists its files from.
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
/// A round of files reviewed whole (none before them), storing the change of `files`, by `by`.
fn files_round(files: &[FileChange], by: &Actor) -> Increment {
    stored_round(None, &patch_of(files).0, by)
}
/// A commit round at `b2…`, by `by`.
fn round(by: &Actor) -> Increment {
    commit_round(&"b2".repeat(20), by)
}
/// The files a round of [`files_round`] changes, as the tests' first round.
fn first_files() -> Vec<FileChange> {
    ["a.rs", "x", "crates/atm-cli/src/process.rs"]
        .map(changed)
        .to_vec()
}
/// A review of ATM-482 in `status`, by the agent, for Hakan, its work starting at `a1…`.
fn new_review(status: Status) -> CodeReview {
    review_from(status, Some(&"a1".repeat(20)))
}
/// A review of files reviewed whole, in `status`, as [`new_review`]'s otherwise.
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
/// A live review of the agent's working copy against `a1…`, Hakan looking at it (ATM-1123)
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
        // The lines' text, as the page quotes it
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
/// Store a review of `status`, whatever the rules say about starting there: a review that came to it.
fn at(store: &mut MemoryStore, status: Status) -> ReviewRef {
    let header =
        crate::records::keep_opened(store, new_review(Status::Waiting), &round(&agent())).unwrap();
    let review = store.review(&header.reference).unwrap();
    crate::records::change_data(store, &review, |data| data.status = status).unwrap();
    header.reference
}
/// ATM-633 (docs/task-review-state-machine.md §5.4, §7 step 2): the review table, one row for every status and
/// event, each with the next status or the refusal's words; a pair without a row fails, so a new status or event
/// can't go untested. The author makes rounds and asks for review; the reviewer decides, closes and names tasks.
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
/// A row of the review table: the status, the event, and the next status (`Ok(None)`: it stays) or words the
/// refusal says
type Row = (Status, &'static str, Result<Option<Status>, &'static str>);
/// The event a row names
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
/// Who does it: the author for its own events, the reviewer for the others
fn table_by(name: &str) -> Actor {
    match name {
        "ask" | "round" | "summary" => agent(),
        _ => hakan(),
    }
}
/// The review table's rows (docs/task-review-state-machine.md §3.4)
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
        // The working copy as it is: no round (ATM-1123)
        (Live, "round", Err("it can't have a round")),
        (ChangesRequested, "round", Ok(Some(Waiting))),
        // A round reopens an ended review (ATM-1111)
        (Approved, "round", Ok(Some(Waiting))),
        (Closed, "round", Ok(Some(Waiting))),
        (Approved, "reopen", Ok(Some(Waiting))),
        (Closed, "reopen", Ok(Some(Waiting))),
        (Draft, "approve", Err("it can't be approved")),
        (Waiting, "approve", Ok(Some(Approved))),
        // Commented on and closed, never approved (ATM-1123)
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
    // Only a live review has a baseline to change (ATM-1123)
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
