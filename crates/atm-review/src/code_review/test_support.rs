//! What the code review's unit tests share: a review's data as an agent's change waiting on anyone's decision.

use atm_common::review::Status;
use atm_common::{Actor, Instant};

use super::{Markdown, ReviewData, ReviewTitle};

/// A waiting review of `claude:a`'s change, opened and last changed at 2026-12-19T10:00:00Z, decided by anyone.
pub(crate) fn waiting_data() -> ReviewData {
    let at = Instant::parse("2026-12-19T10:00:00Z").expect("the tests' time");
    ReviewData {
        title: ReviewTitle::new("A change"),
        summary: Markdown::new(""),
        status: Status::Waiting,
        author: Some(Actor::named("claude:a")),
        worker: None,
        reviewers: Vec::new(),
        created: at,
        updated: at,
    }
}
