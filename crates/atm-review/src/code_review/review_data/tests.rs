use atm_common::review::{Status, Takeover};
use atm_common::{Actor, Instant};

use super::{Markdown, ReviewData, ReviewTitle};

const AT: Instant = Instant::from_unix_seconds(1_767_225_600);

fn data(author: Option<&str>, worker: Option<&str>) -> ReviewData {
    ReviewData {
        title: ReviewTitle::new("A change"),
        summary: Markdown::new(""),
        status: Status::Waiting,
        author: author.map(Actor::from),
        worker: worker.map(|by| Takeover {
            by: Actor::from(by),
            from: author.map(Actor::from),
            at: AT,
        }),
        reviewers: Vec::new(),
        created: AT,
        updated: AT,
    }
}

/// Its worker answers it once someone took it; its author before; no one while neither is known
#[test]
fn a_review_is_answered_by_its_worker_else_its_author() {
    let answered = |d: &ReviewData| d.answered_by().map(ToString::to_string);
    assert_eq!(
        answered(&data(Some("claude:a"), Some("claude:b"))).as_deref(),
        Some("claude:b")
    );
    assert_eq!(
        answered(&data(Some("claude:a"), None)).as_deref(),
        Some("claude:a")
    );
    assert_eq!(
        answered(&data(None, Some("claude:b"))).as_deref(),
        Some("claude:b")
    );
    assert_eq!(answered(&data(None, None)), None);
}

#[test]
fn a_title_is_kept_as_written() {
    assert_eq!(ReviewTitle::new(" A change ").as_str(), " A change ");
}
