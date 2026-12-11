//! The inbox's line on every command (ATM-708).

use super::*;

/// ATM-708: the inbox's first read starts where the watch's cursor is (what was told before the inbox existed counts as
/// read, once) and keeps that at once; later reads start at its own, in a folder of the test's own
#[test]
fn the_inbox_starts_at_the_watchs_cursor_once_then_at_its_own() {
    let dir = atm_common::test_dir::TestDir::new();
    let cursor = dir.path().join("watches").join("me.json");
    let mut seen: HashSet<String> = ["r1/told".to_string()].into();
    let mut statuses: HashMap<String, Status> = [("r1".to_string(), Status::Waiting)].into();
    let (then, now) = (
        atm_common::Instant::parse("2026-11-17T10:00:00Z").unwrap(),
        atm_common::Instant::parse("2026-11-17T11:00:00Z").unwrap(),
    );
    save_cursor(&cursor, &mut seen, &mut statuses, then);
    let store = crate::ReviewMemoryStore::default();
    let (first, first_statuses, since) = inbox_start(&store, &cursor, now).unwrap();
    assert_eq!(first, seen);
    assert_eq!(first_statuses, statuses);
    assert_eq!(
        since,
        Some(then - CHANGED_SLACK),
        "from when the watch's cursor was written, on the runtime's clock"
    );
    assert!(inbox_file(&cursor).exists(), "kept at once");
    // The watch moves on: the inbox still starts at its own, written now
    let mut more: HashSet<String> = ["r1/later".to_string()].into();
    save_cursor(&cursor, &mut more, &mut statuses, now);
    let (again, _, since) = inbox_start(&store, &cursor, now).unwrap();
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
    reviews.expect_reviews().returning(move || {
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

/// A cursor an older atm wrote says no time: its file's stands for it; with neither, the inbox starts from now
#[test]
fn an_older_cursor_was_written_when_its_file_was() {
    let dir = atm_common::test_dir::TestDir::new();
    let file = dir.path().join("me.inbox");
    assert_eq!(written_at(&file), None);
    std::fs::write(&file, r#"{"seen": [], "statuses": {}}"#).unwrap();
    let modified = std::fs::metadata(&file).unwrap().modified().unwrap();
    assert_eq!(
        written_at(&file),
        Some(atm_common::Instant::from(modified) - CHANGED_SLACK)
    );
    // From now: the reviews of a store with none, and its cursor written at now
    let store = crate::ReviewMemoryStore::default();
    let now = atm_common::Instant::parse("2026-11-17T11:00:00Z").unwrap();
    let (seen, _, since) = inbox_start(&store, &dir.path().join("new.json"), now).unwrap();
    assert!(seen.is_empty());
    assert_eq!(since, Some(now - CHANGED_SLACK));
}

/// ATM-708: the line every command prints while something is unread
#[test]
fn the_unread_line_names_the_first_three_and_counts_the_rest_and_is_none_without_any() {
    let ana = comment("c1", "Ana", "", Vec::new());
    let heard = |n: u32, said: &Comment| {
        let header = header(n, Status::Waiting, "claude:me", &[], "2026-11-17T10:00:00Z");
        ReviewEvent::Comment(HeardComment::of(&header, &whole_review(), said, None, None))
    };
    let comment = |n: u32| heard(n, &ana);
    let mut nudge = ana.clone();
    nudge.poke = true;
    let poke = heard(5, &nudge);
    let decided = ReviewEvent::Decision(HeardDecision::of(
        &header(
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
