//! The lock's rules on made-up times and owners: how long a waiter waits, what a holding is, how an owner is
//! described, and when another machine's lock is stale.

use serde_json::{Value, json};

use super::*;

/// The owner `owner.json` holding `value` names
fn owner(value: Value) -> LockOwner {
    serde_json::from_value(value).unwrap()
}

// The queue's waits on made-up times (`Queue`): real threads handing a lock around stall on shared CI runners
// longer than any wait a test can afford, so these timed the runner, not the lock (CI runs 44013270217,
// 44014913433, 44016638568). The suite's stress test has 16 real agents queueing for the lock.
const WAIT: Duration = Duration::from_millis(500);
fn at(start: Instant, ms: u64) -> Instant {
    start + Duration::from_millis(ms)
}
// reason: it stands for what `holding` reads, which is an Option
#[allow(clippy::unnecessary_wraps)]
fn holder(token: &str) -> Option<LockHolding> {
    Some(LockHolding::Token(token.to_string()))
}

#[test]
fn a_waiter_on_one_holder_gives_up_after_one_wait() {
    let start = Instant::now();
    let mut queue = Queue::new(WAIT, start);
    assert!(queue.waits_on(holder("a"), at(start, 0)));
    assert!(queue.waits_on(holder("a"), at(start, 499)));
    assert!(!queue.waits_on(holder("a"), at(start, 500)));
}

#[test]
fn a_waiter_keeps_waiting_while_the_lock_changes_hands() {
    let start = Instant::now();
    let mut queue = Queue::new(WAIT, start);
    assert!(queue.waits_on(holder("a"), at(start, 0)));
    // A new holder at 400 ms: the wait starts again from there, past the first wait's end
    assert!(queue.waits_on(holder("b"), at(start, 400)));
    assert!(queue.waits_on(holder("b"), at(start, 899)));
    assert!(!queue.waits_on(holder("b"), at(start, 900)));
}

#[test]
fn an_owner_that_couldnt_be_read_changes_nothing() {
    let start = Instant::now();
    let mut queue = Queue::new(WAIT, start);
    assert!(queue.waits_on(holder("a"), at(start, 0)));
    // owner.json half-written, or not yet there: neither a new holder nor a reason to give up early
    assert!(queue.waits_on(None, at(start, 300)));
    assert!(queue.waits_on(holder("a"), at(start, 400)));
    assert!(!queue.waits_on(None, at(start, 500)));
}

#[test]
fn a_waiter_that_keeps_losing_gives_up_after_six_waits() {
    let start = Instant::now();
    let mut queue = Queue::new(WAIT, start);
    // A new holder every 100 ms, for ever: the waiter gives up at six waits, 3 s, however the queue moves
    let mut ms = 0;
    while queue.waits_on(holder(&format!("h{ms}")), at(start, ms)) {
        ms += 100;
        assert!(ms <= 10_000, "never gave up");
    }
    assert_eq!(ms, 3000);
}

#[test]
fn a_holding_is_its_token_else_the_whole_owner_an_older_atm_wrote() {
    assert_eq!(holding(None), None);
    assert_eq!(
        holding(Some(&owner(json!({"pid": 1, "token": "t"})))),
        holder("t")
    );
    let older = owner(json!({"pid": 1, "host": "h"}));
    assert_eq!(
        holding(Some(&older)),
        Some(LockHolding::Owner(older.clone()))
    );
    assert_ne!(new_token(), new_token());
}

#[test]
fn an_owner_is_described_by_its_pid_host_and_time_and_none_as_another_process() {
    assert_eq!(describe_owner(None), "another process");
    assert_eq!(
        describe_owner(Some(&LockOwner::default())),
        "pid unknown on unknown since unknown"
    );
    assert_eq!(
        describe_owner(Some(&owner(
            json!({"pid": 7, "host": "h", "acquired_at": "2026-01-01T00:00:00Z"})
        ))),
        "pid 7 on h since 2026-01-01T00:00:00Z"
    );
    // A field that isn't what it should be is unknown
    assert_eq!(
        describe_owner(Some(&owner(
            json!({"pid": "7", "host": 1, "acquired_at": "soon"})
        ))),
        "pid unknown on unknown since unknown"
    );
}

#[test]
fn a_lock_of_another_machine_is_stale_by_its_age_only_and_one_at_an_unreadable_time_is_not() {
    // An owner with its time: the folder is never read, so it needn't exist
    let lock = Path::new("never-read").join(LOCK_DIR);
    let since = |at: &Value| owner(json!({"host": "elsewhere", "pid": 999_999, "acquired_at": at}));
    let now = atm_common::Instant::real_now();
    // (acquired at, stale)
    for (at, stale) in [
        (json!(now - Duration::from_secs(3600)), true),
        (json!(now), false),
        (json!(now + Duration::from_secs(3600)), false),
        (json!("yesterday"), false),
    ] {
        assert_eq!(
            lock_is_stale(&lock, Some(&since(&at)), "here", |_| false),
            stale,
            "{at}"
        );
    }
}

/// A fresh lock of this machine is stale when its process is gone, and not while it runs or without a pid to ask about
#[test]
fn a_fresh_lock_of_this_machine_is_stale_once_its_process_is_gone() {
    let lock = Path::new("never-read").join(LOCK_DIR);
    let now = atm_common::Instant::real_now();
    let here = owner(json!({"host": "here", "pid": 7, "acquired_at": now}));
    assert!(lock_is_stale(&lock, Some(&here), "here", |_| false));
    assert!(!lock_is_stale(&lock, Some(&here), "here", |pid| pid == 7));
    assert!(
        !lock_is_stale(&lock, Some(&here), "elsewhere", |_| false),
        "another machine's process can't be asked about"
    );
    let no_pid = owner(json!({"host": "here", "acquired_at": now}));
    assert!(!lock_is_stale(&lock, Some(&no_pid), "here", |_| false));
}

mod folders;
