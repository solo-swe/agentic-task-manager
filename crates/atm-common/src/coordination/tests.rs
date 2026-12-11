//! The coordination record: made of a file's object (its sections in order, what isn't one emptied, anything else dropped),
//! each section read and changed by key in insertion order, its expired claims taken, and the copies the loop's rule
//! and a page read.

use serde_json::{Value, json};

use super::{Claim, Completion, CoordinationRecord, Decision, Resolution, Wait, WaitingEntry};
use crate::{Actor, BranchName, Instant, TaskId, WorktreePath};

const AT: &str = "2026-05-01T10:00:00Z";
const UNTIL: &str = "2026-05-01T12:00:00Z";
const LATER: &str = "2026-05-01T13:00:00Z";

fn store(stored: &Value) -> CoordinationRecord {
    serde_json::from_value(stored.clone()).expect("an object is a record")
}

/// The record as its file keeps it.
fn stored(store: &CoordinationRecord) -> Value {
    serde_json::to_value(store).unwrap()
}

fn now(at: &str) -> Instant {
    Instant::parse(at).unwrap()
}

fn task_id(id: &str) -> TaskId {
    TaskId::parse(id).unwrap()
}

fn actor(name: &str) -> Actor {
    Actor::named(name)
}

fn worktree(path: &str) -> WorktreePath {
    WorktreePath::parse(path).unwrap()
}

fn branch(name: &str) -> BranchName {
    BranchName::parse(name).unwrap()
}

fn claim(task: &str, agent: &str, until: &str) -> Value {
    json!({"task": task, "agent": agent, "lease_expires_at": until})
}

fn keys(store: &CoordinationRecord) -> Vec<String> {
    stored(store).as_object().unwrap().keys().cloned().collect()
}

#[test]
fn a_store_has_every_section_in_order_and_nothing_else() {
    let empty = CoordinationRecord::default();
    assert_eq!(
        stored(&empty),
        json!({"claims": {}, "completed": {}, "waiting": {}, "resolved": {}, "hints": {}})
    );
    assert_eq!(store(&json!({})), empty);
    assert!(
        serde_json::from_value::<CoordinationRecord>(json!([])).is_err(),
        "only an object is a record (its reader takes anything else as an empty one)"
    );
    let given = store(&json!({
        "hints": {"archive": "2026-05-01"}, "other": 1, "claims": {"T-1": claim("T-1", "a", UNTIL)}
    }));
    assert_eq!(
        keys(&given),
        ["claims", "completed", "waiting", "resolved", "hints"]
    );
    assert_eq!(given.hint("archive"), Some("2026-05-01"));
    assert_eq!(given.claimed().collect::<Vec<_>>(), ["T-1"]);
}

#[test]
fn a_section_that_isnt_an_object_is_empty() {
    for odd in [
        json!([1]),
        json!("x"),
        json!(5),
        json!(true),
        json!(null),
        json!(false),
    ] {
        let s = store(&json!({
            "claims": odd, "completed": odd, "waiting": odd, "resolved": odd, "hints": odd
        }));
        assert_eq!(s, CoordinationRecord::default(), "{odd}");
    }
}

#[test]
fn stores_with_the_same_entries_in_another_order_are_equal() {
    let one = store(
        &json!({"claims": {"T-1": claim("T-1", "a", UNTIL), "T-2": claim("T-2", "b", UNTIL)}}),
    );
    let other = store(
        &json!({"claims": {"T-2": claim("T-2", "b", UNTIL), "T-1": claim("T-1", "a", UNTIL)}}),
    );
    assert_eq!(one, other);
    assert_ne!(one, CoordinationRecord::default());
}

#[test]
fn claims_are_read_set_and_removed_by_task_in_the_order_taken() {
    let mut s = store(&json!({"claims": {"T-2": claim("T-2", "b", UNTIL), "d": "not a claim"}}));
    let new = Claim::new(
        &task_id("T-1"),
        Some(&actor("a")),
        (None, None),
        now(AT),
        now(UNTIL),
    );
    s.set_claim(&task_id("T-1"), &new);
    assert_eq!(s.claimed().collect::<Vec<_>>(), ["T-2", "d", "T-1"]);
    assert_eq!(s.claim(&task_id("T-1")), Some(new.clone()));
    assert_eq!(s.claim(&task_id("T-9")), None);
    // An entry that isn't a claim object reads as one with no fields
    assert_eq!(s.claim(&task_id("d")), Some(Claim::default()));
    assert_eq!(
        s.claims()
            .iter()
            .map(|c| c.task().map(TaskId::as_str))
            .collect::<Vec<_>>(),
        [Some("T-2"), None, Some("T-1")]
    );
    assert_eq!(s.remove_claim(&task_id("T-1")), Some(new));
    assert_eq!(s.remove_claim(&task_id("T-1")), None);
    assert_eq!(s.claimed().collect::<Vec<_>>(), ["T-2", "d"]);
    // Set again on a task claimed: replaced where it was
    s.set_claim(
        &task_id("T-2"),
        &Claim::new(
            &task_id("T-2"),
            Some(&actor("c")),
            (None, None),
            now(AT),
            now(LATER),
        ),
    );
    assert_eq!(s.claimed().collect::<Vec<_>>(), ["T-2", "d"]);
    assert_eq!(s.claim(&task_id("T-2")).unwrap().agent(), Some(&actor("c")));
}

#[test]
fn the_expired_claims_are_taken_in_the_order_taken_and_the_rest_kept() {
    let mut s = store(&json!({"claims": {
        "T-1": claim("T-1", "a", AT),
        "T-2": claim("T-2", "b", LATER),
        "T-3": {"task": "T-3", "agent": "c"},
        "T-4": "not a claim",
        "T-5": claim("T-5", "e", UNTIL)
    }}));
    let expired = s.take_expired(now(UNTIL));
    assert_eq!(
        expired
            .iter()
            .map(|(key, claim)| {
                (
                    key.as_ref().map(TaskId::as_str),
                    claim.task().map(TaskId::as_str),
                )
            })
            .collect::<Vec<_>>(),
        [
            (Some("T-1"), Some("T-1")),
            (Some("T-3"), Some("T-3")),
            (Some("T-4"), None),
            (Some("T-5"), Some("T-5"))
        ]
    );
    assert_eq!(s.claimed().collect::<Vec<_>>(), ["T-2"]);
    assert_eq!(s.take_expired(now(UNTIL)), []);
    assert_eq!(
        CoordinationRecord::default().take_expired(Instant::EPOCH),
        []
    );
}

#[test]
fn the_live_store_keeps_only_the_claims_held_and_the_rest_whole() {
    let s = store(&json!({
        "claims": {
            "T-1": claim("T-1", "a", LATER),
            "T-2": claim("T-2", "b", AT),
            "T-3": {"task": "T-3", "agent": null, "lease_expires_at": LATER}
        },
        "waiting": {"T-4": {"task": "T-4"}},
        "hints": {"archive": "x"}
    }));
    let live = s.live(now(UNTIL));
    assert_eq!(live.claimed().collect::<Vec<_>>(), ["T-1"]);
    assert_eq!(live.waiting(&task_id("T-4")), s.waiting(&task_id("T-4")));
    assert_eq!(live.hint("archive"), Some("x"));
    // The store itself is unchanged
    assert_eq!(s.claimed().count(), 3);
}

#[test]
fn the_shown_store_has_no_lease_ends_nor_renewals() {
    let mut renewed = Claim::new(
        &task_id("T-1"),
        Some(&actor("a")),
        (None, None),
        now(AT),
        now(UNTIL),
    );
    renewed.renew(now(LATER), now(AT));
    let mut s = CoordinationRecord::default();
    s.set_claim(&task_id("T-1"), &renewed);
    let mut other = renewed.clone();
    other.renew(now("2026-05-02T00:00:00Z"), now(UNTIL));
    let mut later = CoordinationRecord::default();
    later.set_claim(&task_id("T-1"), &other);
    assert_ne!(s, later);
    assert_eq!(s.without_leases(), later.without_leases());
    assert_eq!(
        s.without_leases().claim(&task_id("T-1")),
        Some(renewed.without_lease())
    );
    // An entry that isn't a claim is left as it is, and so is every other section
    let odd = store(&json!({
        "claims": {"d": "not a claim"},
        "waiting": {"T-2": {"lease_expires_at": "kept: not a claim"}}
    }));
    assert_eq!(odd.without_leases(), odd);
}

#[test]
fn completions_are_set_checked_and_removed_by_task() {
    let mut s = CoordinationRecord::default();
    assert!(!s.is_completed(&task_id("T-1")));
    s.set_completion(
        &task_id("T-1"),
        &Completion::new(&task_id("T-1"), Some(&actor("a")), (None, None), now(AT)),
    );
    s.set_completion(&task_id("T-2"), &Completion::default());
    assert!(s.is_completed(&task_id("T-1")));
    assert_eq!(s.completed().collect::<Vec<_>>(), ["T-1", "T-2"]);
    s.remove_completion(&task_id("T-1"));
    s.remove_completion(&task_id("T-9"));
    assert_eq!(s.completed().collect::<Vec<_>>(), ["T-2"]);
    assert!(store(&json!({"completed": {"T-3": "odd"}})).is_completed(&task_id("T-3")));
}

#[test]
fn waiting_entries_are_set_read_and_removed_by_task_in_order() {
    let mut s = store(&json!({"waiting": {"T-2": "odd"}}));
    let (task, status) = (task_id("T-1"), crate::StatusId::parse("in_review").unwrap());
    let entry = WaitingEntry::new(
        &Wait {
            task: Some(&task),
            status: Some(&status),
            waiting_on: None,
            questions: &[],
            review_state: Some(crate::ReviewState::Waiting),
        },
        (Some(&worktree("/w")), None),
        now(AT),
    );
    s.set_waiting(&task_id("T-1"), &entry);
    assert_eq!(s.waiting(&task_id("T-1")), Some(entry.clone()));
    assert_eq!(s.waiting(&task_id("T-2")), Some(WaitingEntry::default()));
    assert_eq!(s.waiting(&task_id("T-9")), None);
    assert_eq!(
        s.waiting_entries(),
        [
            (TaskId::parse("T-2").unwrap(), WaitingEntry::default()),
            (TaskId::parse("T-1").unwrap(), entry)
        ]
    );
    s.remove_waiting(&task_id("T-2"));
    assert_eq!(s.waiting_entries().len(), 1);
}

#[test]
fn a_resolution_taken_and_set_again_goes_last() {
    let (t1, t2) = (TaskId::parse("T-1").unwrap(), TaskId::parse("T-2").unwrap());
    let decision = |task| Decision {
        task,
        command: "approve",
        answers: &[],
        reason: None,
        by: None,
    };
    let mut s = CoordinationRecord::default();
    s.set_resolution(
        &task_id("T-1"),
        &Resolution::new(&decision(&t1), now(AT), Some(&worktree("/a"))),
    );
    s.set_resolution(
        &task_id("T-2"),
        &Resolution::new(&decision(&t2), now(AT), Some(&worktree("/b"))),
    );
    let tasks = |s: &CoordinationRecord| {
        s.resolutions()
            .into_iter()
            .map(|(t, _)| t)
            .collect::<Vec<_>>()
    };
    assert_eq!(tasks(&s), ["T-1", "T-2"]);
    let kept = s.take_resolution(&task_id("T-1")).unwrap();
    assert_eq!(kept.worktree(), Some(&worktree("/a")));
    assert_eq!(s.take_resolution(&task_id("T-1")), None);
    s.set_resolution(&task_id("T-1"), &kept);
    assert_eq!(tasks(&s), ["T-2", "T-1"]);
}

/// A hint that isn't a text is left out (ATM-935: it was kept and written back)
#[test]
fn a_hint_is_read_as_written_and_set_as_text() {
    let mut s = store(&json!({"hints": {"old": "2026-04-01", "odd": 3}}));
    assert_eq!(s.hint("archive"), None);
    assert_eq!(s.hint("odd"), None);
    s.set_hint("archive", "2026-05-01");
    assert_eq!(s.hint("archive"), Some("2026-05-01"));
    assert_eq!(
        stored(&s)["hints"],
        json!({"old": "2026-04-01", "archive": "2026-05-01"})
    );
}

/// An entry that isn't an object is written back as one with no fields (ATM-935: it was written back as it was)
#[test]
fn an_entry_that_isnt_an_object_is_written_as_one_with_no_fields() {
    let s = store(&json!({"claims": {"d": "not a claim"}, "waiting": {"T-2": 3}}));
    assert_eq!(stored(&s)["claims"], json!({"d": {}}));
    assert_eq!(stored(&s)["waiting"], json!({"T-2": {}}));
}

#[test]
fn a_record_atm_wrote_is_written_back_byte_for_byte() {
    let mut s = CoordinationRecord::default();
    s.set_claim(
        &task_id("T-1"),
        &Claim::new(
            &task_id("T-1"),
            Some(&actor("a")),
            (Some(&worktree("/w")), None),
            now(AT),
            now(UNTIL),
        ),
    );
    s.set_completion(
        &task_id("T-2"),
        &Completion::new(&task_id("T-2"), None, (None, Some(&branch("dev"))), now(AT)),
    );
    s.set_hint("archive", "2026-05-01");
    let text = serde_json::to_string(&s).unwrap();
    let read: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(serde_json::to_string(&store(&read)).unwrap(), text);
    let older = r#"{"claims":{"T-1":{"agent":"a","task":"T-1","x":1}},"completed":{},"waiting":{},"resolved":{},"hints":{}}"#;
    let read: Value = serde_json::from_str(older).unwrap();
    assert_eq!(serde_json::to_string(&store(&read)).unwrap(), older);
}

#[test]
fn the_store_serializes_as_its_file_keeps_it() {
    let s = store(&json!({"claims": {"T-1": claim("T-1", "a", UNTIL)}, "hints": {"archive": "x"}}));
    assert_eq!(
        serde_json::to_string(&s).unwrap(),
        r#"{"claims":{"T-1":{"task":"T-1","agent":"a","lease_expires_at":"2026-05-01T12:00:00Z"}},"completed":{},"waiting":{},"resolved":{},"hints":{"archive":"x"}}"#
    );
}

/// Section by section in the record's order, whatever the file's, each entry by the task it is kept under
#[test]
fn the_entries_malformed_fields_are_named_by_section_and_task() {
    let s = store(&json!({
        "resolved": {"T-4": {"answers": 5}},
        "claims": {"T-1": {"agent": 5, "custom": 1}, "T-5": {"agent": "a"}},
        "completed": {"T-2": {"completed_at": "soon"}},
        "waiting": {"T-3": {"at": 5}},
        "hints": {"h": 5}
    }));
    let named: Vec<(&str, &str, &str, String)> = s
        .malformed_fields()
        .iter()
        .map(|(section, task, field)| (*section, *task, field.name(), field.held()))
        .collect();
    assert_eq!(
        named,
        [
            ("claims", "T-1", "agent", "5".into()),
            ("completed", "T-2", "completed_at", "'soon'".into()),
            ("waiting", "T-3", "at", "5".into()),
            ("resolved", "T-4", "answers", "5".into()),
        ]
    );
}
