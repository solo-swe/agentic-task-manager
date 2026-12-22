//! The inbox's line on every command (ATM-708).

use atm_common::review_watch::{WatchCursor, WatchReader};
use atm_db::{MemoryWatchStore, WatchKey, WatchStore};

use super::*;

fn me() -> WatchKey {
    WatchKey {
        project: Some(PathBuf::from("/p")),
        agent: Actor::from("claude:me"),
    }
}

/// ATM-708: the inbox's first read starts where the watch's cursor is (what was told before the inbox existed counts as
/// read, once) and keeps that at once; later reads start at its own
#[test]
fn the_inbox_starts_at_the_watchs_cursor_once_then_at_its_own() {
    let watches = MemoryWatchStore::default();
    let mut seen: HashSet<String> = ["r1/told".to_string()].into();
    let mut statuses: HashMap<String, Status> = [("r1".to_string(), Status::Waiting)].into();
    let (then, now) = (
        atm_common::Instant::parse("2026-11-17T10:00:00Z").unwrap(),
        atm_common::Instant::parse("2026-11-17T11:00:00Z").unwrap(),
    );
    save_cursor(
        &watches,
        &me(),
        WatchReader::Watch,
        &mut seen,
        &mut statuses,
        then,
    );
    let store = crate::ReviewMemoryStore::default();
    let (first, first_statuses, since) = inbox_start(&store, &watches, &me(), now).unwrap();
    assert_eq!(first, seen);
    assert_eq!(first_statuses, statuses);
    assert_eq!(
        since,
        Some(then - CHANGED_SLACK),
        "from when the watch's cursor was written, on the runtime's clock"
    );
    assert!(
        watches.cursor(&me(), WatchReader::Inbox).is_some(),
        "kept at once"
    );
    // The watch moves on: the inbox still starts at its own, written now
    let mut more: HashSet<String> = ["r1/later".to_string()].into();
    save_cursor(
        &watches,
        &me(),
        WatchReader::Watch,
        &mut more,
        &mut statuses,
        now,
    );
    let (again, _, since) = inbox_start(&store, &watches, &me(), now).unwrap();
    assert_eq!(again, seen);
    assert_eq!(since, Some(now - CHANGED_SLACK));
}

/// Reviews that can't be read once the inbox has a cursor: the error comes back, and the cursor is kept as it was
#[test]
fn reviews_that_cant_be_read_fail_the_inbox() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    let state = atm_common::test_dir::TestDir::new();
    let broken = Arc::new(AtomicBool::new(false));
    let mut reviews = atm_review::MockReviewStore::new();
    let fails = Arc::clone(&broken);
    reviews.expect_list().returning(move |_| {
        if fails.load(Ordering::SeqCst) {
            Err(atm_common::Error::failed("the reviews can't be read"))
        } else {
            Ok(Vec::new())
        }
    });
    let tasks = atm_db::MemoryStore::new(Vec::new(), Vec::new(), &serde_json::Map::new()).unwrap();
    let p = crate::runtime::MemoryRuntime::of(tasks)
        .with_state_dir(state.path())
        .with_reviews("p1", Arc::new(Mutex::new(reviews)))
        .open("p1");
    let me = Actor::from("claude:me");
    assert_eq!(super::super::inbox(&p, &me, false).unwrap(), []);
    broken.store(true, Ordering::SeqCst);
    let error = super::super::inbox(&p, &me, true).unwrap_err();
    assert_eq!(error.to_string(), "the reviews can't be read");
}

/// A cursor read from when it was written (an older atm's, as its store says), a little before; one whose time no
/// one knows, from the start. With none, the inbox starts from now
#[test]
fn a_cursor_is_read_from_a_little_before_it_was_written_and_with_none_the_inbox_starts_now() {
    let now = atm_common::Instant::parse("2026-11-17T11:00:00Z").unwrap();
    let written = WatchCursor {
        written: Some(now),
        ..Default::default()
    };
    assert_eq!(written_at(&written), Some(now - CHANGED_SLACK));
    assert_eq!(written_at(&WatchCursor::default()), None);
    // From now: the reviews of a store with none, and its cursor written at now
    let watches = MemoryWatchStore::default();
    let store = crate::ReviewMemoryStore::default();
    let (seen, _, since) = inbox_start(&store, &watches, &me(), now).unwrap();
    assert!(seen.is_empty());
    assert_eq!(since, Some(now - CHANGED_SLACK));
    let kept = watches.cursor(&me(), WatchReader::Inbox).unwrap();
    assert_eq!(kept.written, Some(now));
}

/// ATM-708: the line every command prints while something is unread
#[test]
fn the_unread_line_names_the_first_three_and_counts_the_rest_and_is_none_without_any() {
    let ana = comment("c1", "Ana", "");
    let heard = |n: u32, said: &Comment| {
        let review = numbered(n, Status::Waiting, "claude:me", &[], "2026-11-17T10:00:00Z");
        ReviewEvent::Comment(HeardComment::of(
            review.identity(),
            &whole_review(),
            said,
            None,
            None,
        ))
    };
    let comment = |n: u32| heard(n, &ana);
    let mut nudge = ana.clone();
    nudge.content.kind = CommentKind::Poke;
    let poke = heard(5, &nudge);
    let decided = ReviewEvent::Decision(HeardDecision::of(
        &numbered(
            6,
            Status::ChangesRequested,
            "claude:me",
            &[],
            "2026-11-17T10:00:00Z",
        ),
        None,
    ));
    assert_eq!(unread_summary(&[]), None);
    assert_eq!(
        unread_summary(&[comment(1), decided.clone()]).unwrap(),
        "2 unread about your work: CR-1 comment by Ana, CR-6 changes requested. `atm review inbox` shows them \
         (and marks them read)"
    );
    let many = unread_summary(&[comment(1), poke, decided, comment(7), comment(8)]).unwrap();
    assert!(
        many.starts_with("5 unread about your work: CR-1 comment by Ana, CR-5 poke by Ana, CR-6 changes requested, 2 more."),
        "{many}"
    );
}
