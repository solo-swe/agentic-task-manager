use std::time::Duration;

use atm_common::{Instant, TaskHandle};
use atm_db::WatchStore;

use super::*;

fn refs(names: &[&str]) -> Vec<ReviewRef> {
    names.iter().map(|r| ReviewRef((*r).to_string())).collect()
}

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

fn heartbeat_now(project: &Project) -> Option<atm_common::task::Heartbeat> {
    let now_open = project
        .runtime()
        .open_project(&project.address().unwrap())
        .unwrap();
    crate::test_reads::working_tasks(&now_open)[0]
        .heartbeat()
        .copied()
}

#[test]
fn a_watch_beats_on_its_agents_tasks_while_it_runs_and_hands_back_when_it_ends() {
    use crate::reviews::test_support::{AGENT, NOW, project};
    use atm_common::task::HeartbeatSource::{Command, Watch};
    let worked = |worker: &str, beat: Option<&str>| {
        let mut task = serde_json::json!({
            "id": "T-1", "status": "in_progress", "worker": {"who": worker, "since": "2026-05-01T07:00:00Z"}
        });
        if let Some(at) = beat {
            task["heartbeat"] = serde_json::json!({"at": at, "from": "command"});
        }
        project(&serde_json::json!([task]), AGENT)
    };
    let me = Actor::from(AGENT);
    let now = Instant::parse(NOW).unwrap();
    let mine = worked(AGENT, Some("2026-05-01T07:59:00Z"));
    let another = || {
        mine.runtime()
            .open_project(&mine.address().unwrap())
            .unwrap()
    };
    {
        let _heartbeat = ListeningHeartbeat::start(&mine, &me);
        let beat = heartbeat_now(&mine).unwrap();
        assert_eq!((beat.at(), beat.from()), (now, Watch));
        assert!(listens(&another(), &me), "the heartbeat says it listens");
    }
    let after = heartbeat_now(&mine).unwrap();
    assert_eq!((after.at(), after.from()), (now, Command));
    assert!(!listens(&another(), &me), "its watch ended");
    let theirs = worked("claude:other", Some("2026-05-01T07:59:00Z"));
    drop(ListeningHeartbeat::start(&theirs, &me));
    assert_eq!(heartbeat_now(&theirs).unwrap().from(), Command);
    let unbeating = worked(AGENT, None);
    drop(ListeningHeartbeat::start(&unbeating, &me));
    assert_eq!(heartbeat_now(&unbeating), None);
}

fn beating_task(worker: &str, at: &str, from: &str) -> serde_json::Value {
    serde_json::json!([{
        "id": "T-1", "status": "in_progress",
        "worker": {"who": worker, "since": "2026-05-01T07:00:00Z"},
        "heartbeat": {"at": at, "from": from}
    }])
}

const BEATS: [(&str, &str, &str, bool); 4] = [
    (
        crate::reviews::test_support::AGENT,
        "2026-05-01T07:50:00Z",
        "watch",
        true,
    ),
    (
        crate::reviews::test_support::AGENT,
        "2026-05-01T07:45:00Z",
        "watch",
        false,
    ),
    (
        crate::reviews::test_support::AGENT,
        "2026-05-01T07:59:00Z",
        "command",
        false,
    ),
    ("claude:other", "2026-05-01T07:59:00Z", "watch", false),
];

#[test]
fn an_agent_listens_by_its_lease_here_or_its_watchs_heartbeat_elsewhere() {
    use crate::reviews::test_support::{AGENT, project};
    let beating =
        |worker: &str, at: &str, from: &str| project(&beating_task(worker, at, from), AGENT);
    let me = Actor::from(AGENT);
    for (worker, at, from, listening) in BEATS {
        let p = beating(worker, at, from);
        assert_eq!(listens(&p, &me), listening, "{worker} {from} at {at}");
    }
    let p = beating("claude:other", "2026-05-01T07:59:00Z", "command");
    p.runtime().watch_store().renew_lease(
        &watch_key(&p, &me),
        1,
        Instant::from_unix_seconds(99_999_999_999),
    );
    assert!(listens(&p, &me), "its lease here");
}

#[test]
fn on_a_store_read_by_name_an_agent_listens_by_its_active_tasks_heartbeat() {
    use crate::reviews::test_support::{AGENT, project_read_by_name};
    let me = Actor::from(AGENT);
    for (worker, at, from, listening) in BEATS {
        let p = project_read_by_name(&beating_task(worker, at, from), AGENT);
        assert_eq!(listens(&p, &me), listening, "{worker} {from} at {at}");
    }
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
    assert_eq!(changed, refs(&["CR-4"]));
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
    assert_eq!(reminder_for(&state(true, &["CR-1"], &[]), None, now), None);
    assert_eq!(reminder_for(&state(false, &[], &[]), None, now), None);
    let said = reminder_for(&state(false, &["CR-1", "CR-2"], &[]), None, now).unwrap();
    assert!(said.contains("(2 open: CR-1, CR-2)"), "{said}");
    assert!(said.contains("atm review watch --json"), "{said}");
    let quiet = state(false, &["CR-1"], &["CR-1"]);
    assert_eq!(
        reminder_for(&quiet, Some(&at(now - minute, &["CR-1"])), now),
        None
    );
    assert!(reminder_for(&quiet, Some(&at(now - REMIND_EVERY, &["CR-1"])), now).is_some());
    assert_eq!(
        reminder_for(&quiet, Some(&at(now + minute, &["CR-1"])), now),
        None
    );
    let new = reminder_for(
        &state(false, &["CR-1", "CR-2"], &["CR-2"]),
        Some(&at(now - minute, &[])),
        now,
    )
    .unwrap();
    assert!(new.contains("changed since your last watch: CR-2"), "{new}");
    let many = reminder_for(
        &state(false, &["CR-1", "CR-2", "CR-3", "CR-9"], &[]),
        None,
        now,
    )
    .unwrap();
    assert!(many.contains("(4 open: CR-1, CR-2, … CR-9)"), "{many}");
}
