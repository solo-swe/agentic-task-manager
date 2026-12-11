//! Whether a watch runs: its lease, the agent's watch state, the reminder (ATM-642).

use std::time::Duration;

use atm_common::{Instant, TaskHandle};

use super::*;

/// Reviews as a watch names them
fn refs(names: &[&str]) -> Vec<ReviewRef> {
    names.iter().map(|r| ReviewRef((*r).to_string())).collect()
}

#[test]
fn a_watch_lease_holds_until_its_time_and_a_missing_or_broken_one_never() {
    for (text, holds_now) in [
        (Some("1000"), true),
        (Some(" 1000\n"), true),
        (Some("999"), false),
        (Some("500"), false),
        (Some("soon"), false),
        (Some(""), false),
        (None, false),
    ] {
        assert_eq!(
            holds(text, Instant::from_unix_seconds(999)),
            holds_now,
            "{text:?}"
        );
    }
}

/// The leases beside a cursor, in a folder of the test's own: one holding is enough, one run out is removed, another
/// cursor's or another file left alone; a cursor with no folder or name has none
#[test]
fn a_cursors_watch_runs_while_any_of_its_leases_holds_and_those_run_out_are_removed() {
    let dir = atm_common::test_dir::TestDir::new();
    let cursor = dir.path().join("w.json");
    let now = Instant::from_unix_seconds(1_000);
    let write = |name: &str, text: &str| std::fs::write(dir.path().join(name), text).unwrap();
    write("w.json", "{}");
    write("w.7.live", "900");
    write("other.8.live", "900");
    write("w.reminded", "{}");
    assert!(!any_lease_holds(&cursor, now));
    assert!(!dir.path().join("w.7.live").exists(), "run out: removed");
    assert!(dir.path().join("other.8.live").exists(), "another cursor's");
    assert!(dir.path().join("w.reminded").exists(), "not a lease");
    write("w.9.live", "2000");
    // An older atm's one shared lease counts too
    write("w.live", "800");
    assert!(any_lease_holds(&cursor, now));
    assert!(!dir.path().join("w.live").exists());
    assert!(!any_lease_holds(Path::new(""), now), "no folder");
    assert!(!any_lease_holds(Path::new("/"), now), "no name");
}

/// A watch of the agent's running: that is all its state says
#[test]
fn while_a_watch_runs_the_state_says_so_and_lists_nothing() {
    use crate::reviews::test_support::{AGENT, NOW, project_at, tasks};
    let dir = atm_common::test_dir::TestDir::new();
    let runtime = crate::runtime::MemoryRuntime::default()
        .at_iso(NOW)
        .with_state_dir(dir.path());
    let project = project_at(&tasks(&[]), &serde_json::json!({}), AGENT, runtime);
    let me = Actor::from(AGENT);
    let cursor = cursor_of(&project, &me);
    std::fs::create_dir_all(cursor.parent().unwrap()).unwrap();
    std::fs::write(lease_file(&cursor), "99999999999").unwrap();
    assert_eq!(
        watch_state(&project, &me).unwrap(),
        WatchState {
            running: true,
            ..WatchState::default()
        }
    );
}

/// The lease's file, written and removed for real
mod integration_tests {
    use super::*;

    #[test]
    fn a_watch_writes_its_lease_while_it_runs_and_removes_it_when_it_ends() {
        let dir = atm_common::test_dir::TestDir::new();
        let file = dir.path().join("w.live");
        {
            let lease = Lease::take(file.clone());
            let now = Instant::real_now();
            let text = std::fs::read_to_string(&file).unwrap();
            assert!(holds(Some(&text), now));
            assert!(
                !holds(Some(&text), now + LEASE + Duration::from_secs(1)),
                "it runs out unrenewed"
            );
            lease.renew();
            assert!(file.exists());
        }
        assert!(!file.exists());
    }
}

#[test]
fn open_reviews_are_the_agents_own_or_naming_its_tasks_not_yet_decided_and_changed_ones_after_its_last_watch()
 {
    let at = Instant::parse("2026-11-19T05:00:00Z").unwrap();
    let headers = [
        header(4, Status::Waiting, "claude:me", &[], "2026-11-19T05:30:00Z"),
        header(
            2,
            Status::ChangesRequested,
            "Hakan",
            &["ATM-1"],
            "2026-11-19T04:00:00Z",
        ),
        header(3, Status::Live, "claude:me", &[], "2026-11-19T05:00:00Z"),
        header(
            5,
            Status::Waiting,
            "claude:other",
            &["ATM-9"],
            "2026-11-19T06:00:00Z",
        ),
        header(
            6,
            Status::Approved,
            "claude:me",
            &["ATM-1"],
            "2026-11-19T06:00:00Z",
        ),
        header(7, Status::Closed, "claude:me", &[], "2026-11-19T06:00:00Z"),
        header(8, Status::Draft, "claude:me", &[], "2026-11-19T06:00:00Z"),
    ];
    let mine: HashSet<TaskHandle> = [TaskHandle::parse("ATM-1").unwrap()].into();
    let (open, changed) = open_and_changed(&headers, &mine, &Actor::from("claude:me"), Some(at));
    assert_eq!(open, refs(&["CR-2", "CR-3", "CR-4"]));
    // Changed after the last watch only: CR-3 at that very time was told
    assert_eq!(changed, refs(&["CR-4"]));
    // Before any watch, nothing counts as changed since one
    let (_, none) = open_and_changed(&headers, &mine, &Actor::from("claude:me"), None);
    assert_eq!(none, Vec::<ReviewRef>::new());
    let (theirs, _) = open_and_changed(
        &headers,
        &HashSet::new(),
        &Actor::from("claude:other"),
        Some(at),
    );
    assert_eq!(theirs, refs(&["CR-5"]));
}

#[test]
fn the_reminder_is_said_only_without_a_watch_with_reviews_open_and_again_after_ten_minutes_or_a_change()
 {
    let state = |running: bool, open: &[&str], changed: &[&str]| WatchState {
        running,
        open: refs(open),
        since_last_watch: refs(changed),
    };
    let at = |at: Instant, changed: &[&str]| Reminder::new(at, refs(changed));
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
