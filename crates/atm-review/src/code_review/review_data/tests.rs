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

/// A take is from whoever answered it then: its worker, else its author, else no one
#[test]
fn a_take_is_from_whoever_answers_it_now() {
    let later = Instant::from_unix_seconds(1_767_312_000);
    let by = Actor::from("claude:c");
    for (author, worker, from) in [
        (Some("claude:a"), Some("claude:b"), Some("claude:b")),
        (Some("claude:a"), None, Some("claude:a")),
        (None, None, None),
    ] {
        assert_eq!(
            data(author, worker).taken_by(&by, later),
            Takeover {
                by: by.clone(),
                from: from.map(Actor::from),
                at: later,
            }
        );
    }
}

/// Open to answer while it is neither ended nor live
#[test]
fn a_review_is_answerable_until_it_ends_and_never_while_live() {
    for (status, answerable) in [
        (Status::Draft, true),
        (Status::Waiting, true),
        (Status::ChangesRequested, true),
        (Status::Approved, false),
        (Status::Live, false),
        (Status::Closed, false),
    ] {
        let mut review = data(Some("claude:a"), None);
        review.status = status;
        assert_eq!(review.answerable(), answerable, "{status:?}");
    }
}

#[test]
fn a_title_is_kept_as_written() {
    assert_eq!(ReviewTitle::new(" A change ").as_str(), " A change ");
}
