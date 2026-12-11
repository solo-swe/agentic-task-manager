//! The watch's cursor: where it was, kept per project and agent.

use super::*;

/// The cursor's file, written and read for real
mod integration_tests {
    use super::*;

    /// When the tests' cursors are written, on the runtime's clock
    fn written() -> atm_common::Instant {
        atm_common::Instant::parse("2026-11-17T10:00:00Z").unwrap()
    }

    #[test]
    fn a_watch_cursor_is_read_back_as_written_and_a_missing_or_broken_one_is_none() {
        let dir = atm_common::test_dir::TestDir::new();
        let file = dir.path().join("watches").join("x.json");
        assert!(read_cursor(&file).is_none());
        let mut seen: HashSet<String> = ["r1/c2".to_string(), "r1/c1".to_string()].into();
        let mut statuses: HashMap<String, Status> = [("r1".to_string(), Status::Approved)].into();
        save_cursor(&file, &mut seen, &mut statuses, written());
        let back = read_cursor(&file).unwrap();
        assert_eq!(back.seen, ["r1/c1", "r1/c2"]);
        assert_eq!(back.statuses, statuses);
        assert_eq!(back.written, Some(written()));
        std::fs::write(&file, "{ not json").unwrap();
        assert!(read_cursor(&file).is_none());
    }

    // ATM-663 (R12): two watches of one agent each wrote their own cursor over the other's

    #[test]
    fn a_watch_cursor_is_merged_with_what_another_watch_kept_meanwhile() {
        let dir = atm_common::test_dir::TestDir::new();
        let file = dir.path().join("watches").join("x.json");
        // The other watch kept r1/c1 told and r2 approved
        let mut other: HashSet<String> = ["r1/c1".to_string()].into();
        let mut its: HashMap<String, Status> = [("r2".to_string(), Status::Approved)].into();
        save_cursor(&file, &mut other, &mut its, written());
        // This one told r1/c2 and saw r1 sent back, and r2 still waiting
        let mut seen: HashSet<String> = ["r1/c2".to_string()].into();
        let mut statuses: HashMap<String, Status> = [
            ("r1".to_string(), Status::ChangesRequested),
            ("r2".to_string(), Status::Waiting),
        ]
        .into();
        save_cursor(&file, &mut seen, &mut statuses, written());
        // Both kept on disk and in memory; for a review both saw, this watch's own status
        let back = read_cursor(&file).unwrap();
        assert_eq!(back.seen, ["r1/c1", "r1/c2"]);
        assert_eq!(seen, ["r1/c1".to_string(), "r1/c2".to_string()].into());
        assert_eq!(back.statuses, statuses);
        assert_eq!(statuses["r2"], Status::Waiting);
    }
}

// ATM-663 (R6): a merge renumbers a comment whose number two clones both gave

#[test]
fn a_comment_is_known_by_its_author_time_and_text_not_its_number() {
    let review = review(Status::Waiting, &["T-1"]);
    let first = comment("c3", "Hakan Serce", "Why?", vec![]);
    let renumbered = comment("c7", "Hakan Serce", "Why?", vec![]);
    assert_eq!(
        seen_key(&review.header, &first),
        seen_key(&review.header, &renumbered)
    );
    let other = comment("c3", "Hakan Serce", "Why not?", vec![]);
    assert_ne!(
        seen_key(&review.header, &first),
        seen_key(&review.header, &other)
    );
    let by_someone_else = comment("c3", "Ana", "Why?", vec![]);
    assert_ne!(
        seen_key(&review.header, &first),
        seen_key(&review.header, &by_someone_else)
    );
    // The key an older watch wrote is its number's
    assert_eq!(
        old_seen_key(&review.header, &first),
        format!("{}/c3", review.header.id.0)
    );
}

#[test]
fn a_watch_cursor_is_one_file_per_project_and_agent_in_the_state_folders_watches() {
    let state = Path::new("/state");
    let (a, b) = (Path::new("/p/one"), Path::new("/p/two"));
    let cursor = cursor_file(state, Some(a), &Actor::from("claude:A"));
    assert_eq!(
        cursor,
        cursor_file(state, Some(a), &Actor::from("claude:A"))
    );
    assert_eq!(cursor.parent(), Some(Path::new("/state/watches")));
    assert_ne!(
        cursor,
        cursor_file(state, Some(a), &Actor::from("claude:B"))
    );
    assert_ne!(
        cursor,
        cursor_file(state, Some(b), &Actor::from("claude:A"))
    );
    assert_ne!(cursor, cursor_file(state, None, &Actor::from("claude:A")));
}
