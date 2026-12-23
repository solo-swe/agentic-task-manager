use atm_common::Instant;
use atm_db::MemoryStore;
use serde_json::{Map, Value, json};

use super::*;
use crate::runtime::MemoryRuntime;

/// The tests' now: 2026-05-01T08:00:00Z
const NOW: Instant = Instant::from_unix_seconds(1_777_622_400);

/// `seconds` from now (before it, when negative)
fn from_now(seconds: i64) -> Instant {
    Instant::from_unix_seconds(NOW.unix_seconds() + seconds)
}

/// The tests' task's ID
fn t1() -> atm_common::TaskId {
    atm_common::TaskId::parse("T-1").unwrap()
}

/// A time as the tests write it
fn at(text: &str) -> Instant {
    Instant::parse(text).expect("a time")
}

#[test]
fn the_tests_now_is_the_one_written() {
    assert_eq!(NOW.to_string(), "2026-05-01T08:00:00Z");
}

#[allow(clippy::needless_pass_by_value)] // reason: the tests build the claims inline, with json!
fn project(claims: Value, actor: &str) -> Project {
    let task = |v: Value| serde_json::from_value::<atm_common::Task>(v).unwrap();
    let store = MemoryStore::new(
        vec![task(json!({"id": "T-1", "status": "in_progress"}))],
        Vec::new(),
        &Map::new(),
    )
    .unwrap();
    MemoryRuntime::of(store)
        .with_claims("p1", json!({ "claims": claims }).as_object().unwrap())
        .at(NOW)
        .open("p1")
        .with_actor(Some(actor.into()))
}

/// A claim taken `claimed` seconds from now, its lease running out `until` seconds from now
fn claim(agent: &str, claimed: i64, until: i64) -> Value {
    json!({
        "task": "T-1", "agent": agent,
        "claimed_at": from_now(claimed), "lease_expires_at": from_now(until)
    })
}

#[test]
fn a_heartbeat_renews_the_holders_claim_from_now_and_refuses_anyone_elses() {
    let mut p = project(json!({"T-1": claim("alice", -60, 600)}), "alice");
    let renewed = renew_lease(&mut p, &t1(), true).unwrap();
    assert_eq!(renewed.claim.renewed_at(), Some(at("2026-05-01T08:00:00Z")));
    assert_eq!(
        renewed.claim.lease_expires_at(),
        Some(at("2026-05-01T10:00:00Z"))
    );
    // The renewal is written to the local record, as it is returned
    assert_eq!(
        p.local_record()
            .read()
            .claim(&atm_common::TaskId::parse("T-1").unwrap()),
        Some(renewed.claim.clone())
    );
    assert!((renewed.minutes - 120.0).abs() < f64::EPSILON);
    let mut bob = project(json!({"T-1": claim("alice", -60, 600)}), "bob");
    assert_eq!(renew_lease(&mut bob, &t1(), false).unwrap_err().code(), 4);
    let mut none = project(json!({}), "alice");
    assert_eq!(
        renew_lease(&mut none, &t1(), false)
            .unwrap_err()
            .to_string(),
        "T-1 has no live claim"
    );
}

#[test]
fn the_watchers_renewal_needs_a_claim_still_held_at_now() {
    // Running out this very second: no longer held
    let mut ending = project(json!({"T-1": claim("alice", -60, 0)}), "alice");
    assert_eq!(
        renew_lease(&mut ending, &t1(), false)
            .unwrap_err()
            .to_string(),
        "T-1 has no live claim"
    );
    let mut held = project(json!({"T-1": claim("alice", -60, 1)}), "alice");
    assert_eq!(
        renew_lease(&mut held, &t1(), false).unwrap().expired,
        Vec::<atm_common::Claim>::new()
    );
}

#[test]
fn a_heartbeat_on_a_lease_that_ran_out_says_so() {
    let mut p = project(json!({"T-1": claim("alice", -7000, -10)}), "alice");
    let error = renew_lease(&mut p, &t1(), true).unwrap_err();
    assert_eq!(error.code(), 4);
    assert!(error.to_string().contains("your lease expired"), "{error}");
}

#[test]
fn only_claims_ten_minutes_old_are_renewed_by_the_auto_heartbeat() {
    let mut fresh = project(json!({"T-1": claim("alice", -60, 600)}), "alice");
    assert_eq!(renew_due_claims(&mut fresh).unwrap().len(), 0);
    // Ten minutes exactly: due
    let mut old = project(
        json!({"T-1": claim("alice", -i64::try_from(AUTO_RENEW_AFTER.as_secs()).unwrap(), 600)}),
        "alice",
    );
    let renewed = renew_due_claims(&mut old).unwrap();
    assert_eq!(renewed[0].renewed_at(), Some(at("2026-05-01T08:00:00Z")));
    let mut other = project(json!({"T-1": claim("alice", -700, 600)}), "bob");
    assert_eq!(renew_due_claims(&mut other).unwrap().len(), 0);
    // A renewal ten minutes ago counts, not the start
    let mut renewed_lately = project(
        json!({"T-1": {"agent": "alice", "claimed_at": from_now(-7000), "renewed_at": from_now(-60), "lease_expires_at": from_now(600)}}),
        "alice",
    );
    assert_eq!(renew_due_claims(&mut renewed_lately).unwrap().len(), 0);
}

/// A project whose task is worked on by `worker`, its heartbeat `beat` (none: its store keeps none, as `json-git`)
fn worked_on(worker: &str, beat: Option<Value>, actor: &str) -> Project {
    let mut fields = json!({
        "id": "T-1", "status": "in_progress", "worker": {"who": worker, "since": from_now(-7200)}
    });
    if let Some(beat) = beat {
        fields["heartbeat"] = beat;
    }
    let store = MemoryStore::new(
        vec![serde_json::from_value(fields).unwrap()],
        Vec::new(),
        &Map::new(),
    )
    .unwrap();
    MemoryRuntime::of(store)
        .at(NOW)
        .open("p1")
        .with_actor(Some(actor.into()))
}

/// The heartbeat of the tests' task as `p`'s store has it now
fn heartbeat_of(p: &Project) -> Option<Heartbeat> {
    p.runtime()
        .open_project(&p.address().unwrap())
        .unwrap()
        .store()
        .list_tasks()
        .unwrap()[0]
        .heartbeat()
        .copied()
}

/// ATM-1085: every command renews the heartbeat of the tasks its agent works on once it is ten minutes old, where the
/// store keeps one; another's, a fresh one, a watch's still listening, and a store keeping none are left alone
#[test]
fn the_auto_heartbeat_renews_a_workers_heartbeat_ten_minutes_old() {
    let beat = |ago: i64, from: &str| Some(json!({"at": from_now(-ago), "from": from}));
    let renewed = beat(0, "command");
    // (worker, its heartbeat, who runs the command, the heartbeat after)
    let cases = [
        ("alice", beat(600, "command"), "alice", renewed.clone()),
        ("alice", beat(599, "command"), "alice", beat(599, "command")),
        ("alice", beat(600, "command"), "bob", beat(600, "command")),
        ("alice", beat(700, "watch"), "alice", beat(700, "watch")),
        ("alice", beat(900, "watch"), "alice", renewed),
        ("alice", None, "alice", None),
    ];
    for (worker, before, actor, after) in cases {
        let mut p = worked_on(worker, before.clone(), actor);
        assert_eq!(renew_due_claims(&mut p).unwrap(), Vec::new(), "{before:?}");
        let after: Option<Heartbeat> = after.map(|a| serde_json::from_value(a).unwrap());
        assert_eq!(heartbeat_of(&p), after, "{before:?} by {actor}");
    }
}

#[test]
fn an_expired_claim_is_dropped_and_its_task_goes_back_to_todo() {
    let mut p = project(json!({"T-1": claim("alice", -7000, -10)}), "bob");
    let live = expire_claims(&mut p).unwrap();
    assert_eq!(live.claims.len(), 0);
    assert_eq!(live.expired.len(), 1);
    let record = p.store().record().unwrap();
    assert_eq!(
        record.tasks()[0].status().map(atm_common::StatusId::as_str),
        Some("todo")
    );
}
