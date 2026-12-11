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
    save_cursor(&cursor, &mut seen, &mut statuses);
    let store = crate::ReviewMemoryStore::default();
    let (first, first_statuses, since) = inbox_start(&store, &cursor).unwrap();
    assert_eq!(first, seen);
    assert_eq!(first_statuses, statuses);
    assert!(since.is_some(), "from when the watch's cursor was written");
    assert!(inbox_file(&cursor).exists(), "kept at once");
    // The watch moves on: the inbox still starts at its own
    let mut more: HashSet<String> = ["r1/later".to_string()].into();
    save_cursor(&cursor, &mut more, &mut statuses);
    let (again, _, _) = inbox_start(&store, &cursor).unwrap();
    assert_eq!(again, seen);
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
