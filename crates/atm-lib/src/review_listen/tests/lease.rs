//! Whether a watch runs: its lease, the agent's watch state, the reminder (ATM-642).

use std::time::Duration;

use atm_common::{Instant, TaskHandle};
use atm_db::WatchStore;

use super::*;

/// Reviews as a watch names them
fn refs(names: &[&str]) -> Vec<ReviewRef> {
    names.iter().map(|r| ReviewRef((*r).to_string())).collect()
}

/// A watch of the agent's running: that is all its state says
#[test]
fn while_a_watch_runs_the_state_says_so_and_lists_nothing() {
    use crate::reviews::test_support::{AGENT, NOW, project_at, tasks};
    let runtime = crate::runtime::MemoryRuntime::default().at_iso(NOW);
    let project = project_at(&tasks(&[]), &serde_json::json!({}), AGENT, runtime);
    let me = Actor::from(AGENT);
    project.runtime().watch_store().renew_lease(
        &watch_key(&project, &me),
        1,
        Instant::from_unix_seconds(99_999_999_999),
    );
    assert_eq!(
        watch_state(&project, &me).unwrap(),
        WatchState {
            running: true,
            ..WatchState::default()
        }
    );
}

#[test]
fn a_watch_holds_its_lease_while_it_runs_and_drops_it_when_it_ends() {
    let watches = atm_db::MemoryWatchStore::default();
    let key = atm_db::WatchKey {
        project: None,
        agent: Actor::from("claude:me"),
    };
    {
        let lease = Lease::take(&watches, key.clone());
        let now = Instant::real_now();
        assert!(watches.any_lease_holds(&key, now));
        lease.renew();
        assert!(
            !watches.any_lease_holds(&key, now + LEASE + Duration::from_secs(1)),
            "it runs out unrenewed"
        );
        lease.renew();
        assert!(watches.any_lease_holds(&key, now));
    }
    assert!(!watches.any_lease_holds(&key, Instant::real_now()));
}

#[test]
fn open_reviews_are_the_agents_own_or_naming_its_tasks_not_yet_decided_and_changed_ones_after_its_last_watch()
 {
    let at = Instant::parse("2026-11-19T05:00:00Z").unwrap();
    let listed = [
        numbered(4, Status::Waiting, "claude:me", &[], "2026-11-19T05:30:00Z"),
        numbered(
            2,
            Status::ChangesRequested,
            "Hakan",
            &["ATM-1"],
            "2026-11-19T04:00:00Z",
        ),
        numbered(3, Status::Live, "claude:me", &[], "2026-11-19T05:00:00Z"),
        numbered(
            5,
            Status::Waiting,
            "claude:other",
            &["ATM-9"],
            "2026-11-19T06:00:00Z",
        ),
        numbered(
            6,
            Status::Approved,
            "claude:me",
            &["ATM-1"],
            "2026-11-19T06:00:00Z",
        ),
        numbered(7, Status::Closed, "claude:me", &[], "2026-11-19T06:00:00Z"),
        numbered(8, Status::Draft, "claude:me", &[], "2026-11-19T06:00:00Z"),
    ];
    let mine: HashSet<TaskHandle> = [TaskHandle::parse("ATM-1").unwrap()].into();
    let (open, changed) = open_and_changed(&listed, &mine, &Actor::from("claude:me"), Some(at));
    assert_eq!(open, refs(&["CR-2", "CR-3", "CR-4"]));
    // Changed after the last watch only: CR-3 at that very time was told
    assert_eq!(changed, refs(&["CR-4"]));
    // Before any watch, nothing counts as changed since one
    let (_, none) = open_and_changed(&listed, &mine, &Actor::from("claude:me"), None);
    assert_eq!(none, Vec::<ReviewRef>::new());
    let (theirs, _) = open_and_changed(
        &listed,
        &HashSet::new(),
        &Actor::from("claude:other"),
        Some(at),
    );
    assert_eq!(theirs, refs(&["CR-5"]));
}

/// ATM-1155: a review taken over counts as its worker's open review, and no longer as the session's that opened it or
/// worked its task
#[test]
fn a_taken_review_is_open_for_its_worker_and_no_longer_for_the_session_before() {
    let mut taken = numbered(
        2,
        Status::Waiting,
        "claude:me",
        &["ATM-1"],
        "2026-11-19T05:00:00Z",
    );
    let take = taken
        .data()
        .taken_by(&Actor::from("claude:next"), taken.data().updated);
    taken.data_mut().worker = Some(take);
    let listed = vec![taken];
    let mine: HashSet<TaskHandle> = [TaskHandle::parse("ATM-1").unwrap()].into();
    let (before, _) = open_and_changed(&listed, &mine, &Actor::from("claude:me"), None);
    assert!(before.is_empty(), "{before:?}");
    let (next, _) = open_and_changed(&listed, &HashSet::new(), &Actor::from("claude:next"), None);
    assert_eq!(next, refs(&["CR-2"]));
}

#[test]
fn the_reminder_is_said_only_without_a_watch_with_reviews_open_and_again_after_ten_minutes_or_a_change()
 {
    let state = |running: bool, open: &[&str], changed: &[&str]| WatchState {
        running,
        open: refs(open),
        since_last_watch: refs(changed),
        orphaned: Vec::new(),
    };
    let at = |at: Instant, changed: &[&str]| {
        atm_common::review_watch::WatchReminder::new(at, refs(changed))
    };
    let now = Instant::from_unix_seconds(10_000);
    let minute = Duration::from_secs(60);
    // A watch runs, or nothing of its is open: nothing said
    assert_eq!(reminder_for(&state(true, &["CR-1"], &[]), None, now), None);
    assert_eq!(reminder_for(&state(false, &[], &[]), None, now), None);
    // Open, never said: said, naming them
    let said = reminder_for(&state(false, &["CR-1", "CR-2"], &[]), None, now).unwrap();
    assert!(said.contains("(2 open: CR-1, CR-2)"), "{said}");
    assert!(said.contains("atm review watch --json"), "{said}");
    // Said a minute ago, nothing new: quiet; ten minutes on, said again
    let quiet = state(false, &["CR-1"], &["CR-1"]);
    assert_eq!(
        reminder_for(&quiet, Some(&at(now - minute, &["CR-1"])), now),
        None
    );
    assert!(reminder_for(&quiet, Some(&at(now - REMIND_EVERY, &["CR-1"])), now).is_some());
    // One written later than now (a clock set back): as recent as now, quiet
    assert_eq!(
        reminder_for(&quiet, Some(&at(now + minute, &["CR-1"])), now),
        None
    );
    // A review changed that the last one didn't name: said at once, naming it
    let new = reminder_for(
        &state(false, &["CR-1", "CR-2"], &["CR-2"]),
        Some(&at(now - minute, &[])),
        now,
    )
    .unwrap();
    assert!(new.contains("changed since your last watch: CR-2"), "{new}");
    // Many open: the first two and the last
    let many = reminder_for(
        &state(false, &["CR-1", "CR-2", "CR-3", "CR-9"], &[]),
        None,
        now,
    )
    .unwrap();
    assert!(many.contains("(4 open: CR-1, CR-2, … CR-9)"), "{many}");
}
