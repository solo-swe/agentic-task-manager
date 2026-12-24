use atm_common::review::{ReviewId, ReviewRef, Status};
use atm_common::{Actor, Instant};

use super::{Markdown, ReviewData, ReviewIdentity, ReviewTitle};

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

pub(crate) fn identity(reference: &str) -> ReviewIdentity {
    ReviewIdentity {
        id: ReviewId("r1".into()),
        number: 7,
        reference: ReviewRef(reference.into()),
    }
}
