//! The watch's cursor: where it was, kept per project and agent, merged with what another watch kept meanwhile.

use atm_common::review_watch::WatchReader;
use atm_db::{MemoryWatchStore, WatchKey, WatchStore};

use super::*;

/// When the tests' cursors are written, on the runtime's clock
fn written() -> atm_common::Instant {
    atm_common::Instant::parse("2026-11-17T10:00:00Z").unwrap()
}

fn mine() -> WatchKey {
    WatchKey {
        project: Some(PathBuf::from("/p")),
        agent: Actor::from("claude:A"),
    }
}

#[test]
fn a_watch_cursor_is_kept_sorted_with_when_it_was_written() {
    let watches = MemoryWatchStore::default();
    let mut seen: HashSet<String> = ["r1/c2".to_string(), "r1/c1".to_string()].into();
    let mut statuses: HashMap<String, Status> = [("r1".to_string(), Status::Approved)].into();
    save_cursor(
        &watches,
        &mine(),
        WatchReader::Watch,
        &mut seen,
        &mut statuses,
        written(),
    );
    let back = watches.cursor(&mine(), WatchReader::Watch).unwrap();
    assert_eq!(back.seen, ["r1/c1", "r1/c2"]);
    assert_eq!(back.statuses, statuses);
    assert_eq!(back.written, Some(written()));
    assert_eq!(watches.cursor(&mine(), WatchReader::Inbox), None);
}

// ATM-663 (R12): two watches of one agent each wrote their own cursor over the other's

#[test]
fn a_watch_cursor_is_merged_with_what_another_watch_kept_meanwhile() {
    let watches = MemoryWatchStore::default();
    // The other watch kept r1/c1 told and r2 approved
    let mut other: HashSet<String> = ["r1/c1".to_string()].into();
    let mut its: HashMap<String, Status> = [("r2".to_string(), Status::Approved)].into();
    save_cursor(
        &watches,
        &mine(),
        WatchReader::Watch,
        &mut other,
        &mut its,
        written(),
    );
    // This one told r1/c2 and saw r1 sent back, and r2 still waiting
    let mut seen: HashSet<String> = ["r1/c2".to_string()].into();
    let mut statuses: HashMap<String, Status> = [
        ("r1".to_string(), Status::ChangesRequested),
        ("r2".to_string(), Status::Waiting),
    ]
    .into();
    save_cursor(
        &watches,
        &mine(),
        WatchReader::Watch,
        &mut seen,
        &mut statuses,
        written(),
    );
    // Both kept, and in memory; for a review both saw, this watch's own status
    let back = watches.cursor(&mine(), WatchReader::Watch).unwrap();
    assert_eq!(back.seen, ["r1/c1", "r1/c2"]);
    assert_eq!(seen, ["r1/c1".to_string(), "r1/c2".to_string()].into());
    assert_eq!(back.statuses, statuses);
    assert_eq!(statuses["r2"], Status::Waiting);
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
fn a_watch_is_the_agents_on_the_project_at_its_folder_or_in_memory() {
    let tasks = atm_db::MemoryStore::new(Vec::new(), Vec::new(), &serde_json::Map::new()).unwrap();
    let project = crate::runtime::MemoryRuntime::of(tasks).open("p1");
    assert_eq!(
        watch_key(&project, &Actor::from("claude:A")),
        WatchKey {
            project: None,
            agent: Actor::from("claude:A"),
        }
    );
}
