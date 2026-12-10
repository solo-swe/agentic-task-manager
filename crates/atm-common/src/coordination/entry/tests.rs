//! The coordination record's entries: made in the order the record writes them, read by field (absent when missing or of
//! another type), kept whole with what this atm doesn't know, and a claim's lease judged at a time.

use serde_json::{Value, json};

use super::{Claim, Completion, Decision, Resolution, Wait, WaitingEntry};
use crate::Instant;

const AT: &str = "2026-05-01T10:00:00Z";
const UNTIL: &str = "2026-05-01T12:00:00Z";

fn now(at: &str) -> Instant {
    Instant::parse(at).unwrap()
}

#[test]
fn a_new_claim_is_stored_in_its_fields_order_with_nulls_for_what_it_lacks() {
    let claim = Claim::new(
        "T-1",
        Some("claude:1"),
        (Some("/w"), Some("main")),
        now(AT),
        now(UNTIL),
    );
    assert_eq!(
        serde_json::to_string(&claim).unwrap(),
        r#"{"task":"T-1","agent":"claude:1","branch":"main","worktree":"/w","claimed_at":"2026-05-01T10:00:00Z","lease_expires_at":"2026-05-01T12:00:00Z"}"#
    );
    assert_eq!(
        (
            claim.task(),
            claim.agent(),
            claim.branch(),
            claim.worktree()
        ),
        (Some("T-1"), Some("claude:1"), Some("main"), Some("/w"))
    );
    assert_eq!(
        (
            claim.claimed_at(),
            claim.lease_expires_at(),
            claim.renewed_at()
        ),
        (Some(now(AT)), Some(now(UNTIL)), None)
    );
    let bare = Claim::new("T-2", None, (None, None), now(AT), now(UNTIL));
    assert_eq!(
        bare.to_value(),
        json!({"task": "T-2", "agent": null, "branch": null, "worktree": null, "claimed_at": AT, "lease_expires_at": UNTIL})
    );
    assert_eq!(
        (bare.agent(), bare.branch(), bare.worktree()),
        (None, None, None)
    );
}

#[test]
fn a_claim_is_held_while_its_lease_runs_by_its_agent() {
    let claim = Claim::new("T-1", Some("claude:1"), (None, None), now(AT), now(UNTIL));
    assert!(claim.runs_at(now(AT)));
    assert_eq!(claim.holder(now(AT)), Some("claude:1"));
    // At its end and past it: run out
    for at in [UNTIL, "2026-05-02T00:00:00Z"] {
        assert!(!claim.runs_at(now(at)), "{at}");
        assert_eq!(claim.holder(now(at)), None, "{at}");
    }
    // A lease running without an agent: held by nobody
    let anonymous = Claim::new("T-1", None, (None, None), now(AT), now(UNTIL));
    assert!(anonymous.runs_at(now(AT)));
    assert_eq!(anonymous.holder(now(AT)), None);
}

#[test]
fn a_claim_without_a_readable_lease_has_run_out() {
    for stored in [
        json!({"task": "T-1", "agent": "a"}),
        json!({"task": "T-1", "agent": "a", "lease_expires_at": "soon"}),
        json!({"task": "T-1", "agent": "a", "lease_expires_at": 5}),
        json!("not a claim"),
        json!(null),
    ] {
        let claim = Claim::from_value(&stored);
        assert!(!claim.runs_at(Instant::EPOCH), "{stored}");
        assert_eq!(claim.holder(Instant::EPOCH), None, "{stored}");
    }
}

#[test]
fn an_entry_that_isnt_an_object_reads_as_one_with_no_fields() {
    for stored in [json!("x"), json!(3), json!([1]), json!(null)] {
        assert_eq!(Claim::from_value(&stored), Claim::default(), "{stored}");
        assert_eq!(Claim::from_value(&stored).to_value(), json!({}));
        assert_eq!(WaitingEntry::from_value(&stored), WaitingEntry::default());
        assert_eq!(Resolution::from_value(&stored), Resolution::default());
        assert_eq!(Completion::from_value(&stored), Completion::default());
    }
}

#[test]
fn a_field_of_another_type_reads_as_absent_and_is_kept() {
    let stored = json!({
        "task": 1, "agent": ["a"], "branch": {}, "worktree": true, "claimed_at": 2, "lease_expires_at": null,
        "renewed_at": 3, "by": "someone else's field"
    });
    let claim = Claim::from_value(&stored);
    assert_eq!(
        [
            claim.task(),
            claim.agent(),
            claim.branch(),
            claim.worktree(),
        ],
        [None; 4]
    );
    assert_eq!(
        [
            claim.claimed_at(),
            claim.lease_expires_at(),
            claim.renewed_at()
        ],
        [None; 3]
    );
    assert_eq!(claim.to_value(), stored);
    // A text that isn't a time reads as absent too, and is kept
    let odd = json!({"claimed_at": "soon", "renewed_at": "2026-05-01"});
    let claim = Claim::from_value(&odd);
    assert_eq!((claim.claimed_at(), claim.renewed_at()), (None, None));
    assert_eq!(claim.to_value(), odd);
}

#[test]
fn an_entry_atm_wrote_is_written_back_byte_for_byte() {
    let claim = Claim::new("T-1", Some("a"), (None, Some("main")), now(AT), now(UNTIL));
    let text = serde_json::to_string(&claim).unwrap();
    let read: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        serde_json::to_string(&Claim::from_value(&read)).unwrap(),
        text
    );
    let wait = Wait {
        task: Some("T-2"),
        status: Some("blocked"),
        waiting_on: Some("user"),
        questions: &["why?".to_string()],
        review_state: None,
    };
    let entry = WaitingEntry::new(&wait, (Some("/w"), None), now(AT));
    let text = serde_json::to_string(&entry).unwrap();
    let read: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        serde_json::to_string(&WaitingEntry::from_value(&read)).unwrap(),
        text
    );
}

#[test]
fn a_list_with_an_element_of_another_type_is_kept_until_it_changes_and_a_malformed_lease_goes_when_shown()
 {
    let stored = json!({"task": "T-1", "questions": ["a?", 3], "answers": "yes"});
    let entry = WaitingEntry::from_value(&stored);
    assert_eq!(entry.questions().collect::<Vec<_>>(), ["a?"]);
    assert_eq!(entry.to_value(), stored);
    let resolution = Resolution::from_value(&stored);
    assert_eq!(resolution.answers().count(), 0);
    assert_eq!(resolution.to_value(), stored);
    let claim =
        Claim::from_value(&json!({"task": "T-1", "lease_expires_at": 5, "renewed_at": "x"}));
    assert_eq!(claim.without_lease().to_value(), json!({"task": "T-1"}));
}

#[test]
fn a_renewal_moves_the_lease_and_records_when_keeping_the_rest() {
    let mut claim = Claim::from_value(&json!({
        "task": "T-1", "agent": "a", "lease_expires_at": UNTIL, "other": 1
    }));
    claim.renew(now("2026-05-01T14:00:00Z"), now(AT));
    assert_eq!(
        claim.to_value(),
        json!({"task": "T-1", "agent": "a", "lease_expires_at": "2026-05-01T14:00:00Z", "other": 1, "renewed_at": AT})
    );
    // Again: both fields stay where they are
    claim.renew(now("2026-05-01T16:00:00Z"), now("2026-05-01T11:00:00Z"));
    let keys: Vec<String> = claim
        .to_value()
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    assert_eq!(
        keys,
        ["task", "agent", "lease_expires_at", "other", "renewed_at"]
    );
    assert_eq!(claim.renewed_at(), Some(now("2026-05-01T11:00:00Z")));
}

#[test]
fn a_claim_shown_has_no_lease_end_nor_renewal() {
    let mut claim = Claim::new("T-1", Some("a"), (None, Some("main")), now(AT), now(UNTIL));
    claim.renew(now("2026-05-01T14:00:00Z"), now(AT));
    assert_eq!(
        claim.without_lease().to_value(),
        json!({"task": "T-1", "agent": "a", "branch": "main", "worktree": null, "claimed_at": AT})
    );
    assert_eq!(Claim::default().without_lease(), Claim::default());
}

#[test]
fn a_completion_is_stored_in_its_fields_order() {
    let done = Completion::new("T-1", Some("a"), (Some("/w"), None), now(AT));
    assert_eq!(
        serde_json::to_string(&done).unwrap(),
        r#"{"task":"T-1","agent":"a","branch":null,"worktree":"/w","completed_at":"2026-05-01T10:00:00Z"}"#
    );
}

#[test]
fn a_waiting_entry_is_stored_in_its_fields_order_and_read_by_field() {
    let questions = vec!["Which board?".to_string(), "When?".to_string()];
    let entry = WaitingEntry::new(
        &Wait {
            task: Some("T-1"),
            status: Some("blocked"),
            waiting_on: Some("user"),
            questions: &questions,
            review_state: None,
        },
        (Some("/w"), Some("dev")),
        now(AT),
    );
    assert_eq!(
        serde_json::to_string(&entry).unwrap(),
        r#"{"task":"T-1","status":"blocked","waiting_on":"user","questions":["Which board?","When?"],"review_state":null,"worktree":"/w","branch":"dev","at":"2026-05-01T10:00:00Z"}"#
    );
    assert_eq!(
        (
            entry.task(),
            entry.status(),
            entry.waiting_on(),
            entry.review_state()
        ),
        (Some("T-1"), Some("blocked"), Some("user"), None)
    );
    assert_eq!(
        entry.questions().collect::<Vec<_>>(),
        ["Which board?", "When?"]
    );
    assert_eq!(
        (entry.worktree(), entry.branch(), entry.at()),
        (Some("/w"), Some("dev"), Some(now(AT)))
    );
    // Only the questions that are texts; none when it has no list
    let odd = WaitingEntry::from_value(&json!({"questions": ["a", 1, null, "b"]}));
    assert_eq!(odd.questions().collect::<Vec<_>>(), ["a", "b"]);
    for stored in [json!({}), json!({"questions": "a"})] {
        assert_eq!(
            WaitingEntry::from_value(&stored).questions().count(),
            0,
            "{stored}"
        );
    }
}

#[test]
fn a_resolution_is_stored_in_its_fields_order_and_read_by_field() {
    let answers = vec!["yes".to_string()];
    let decided = Resolution::new(
        &Decision {
            task: "T-1",
            command: "unblock",
            answers: &answers,
            reason: None,
            by: Some("ada"),
        },
        now(AT),
        Some("/w"),
    );
    assert_eq!(
        serde_json::to_string(&decided).unwrap(),
        r#"{"task":"T-1","command":"unblock","answers":["yes"],"reason":null,"by":"ada","at":"2026-05-01T10:00:00Z","worktree":"/w"}"#
    );
    assert_eq!(
        (
            decided.command(),
            decided.reason(),
            decided.by(),
            decided.worktree()
        ),
        (Some("unblock"), None, Some("ada"), Some("/w"))
    );
    assert_eq!(decided.answers().collect::<Vec<_>>(), ["yes"]);
    let odd =
        Resolution::from_value(&json!({"answers": [1, "b"], "reason": "r", "worktree": null}));
    assert_eq!(odd.answers().collect::<Vec<_>>(), ["b"]);
    assert_eq!((odd.reason(), odd.worktree()), (Some("r"), None));
    assert_eq!(
        Resolution::from_value(&json!({"answers": "a"}))
            .answers()
            .count(),
        0
    );
}

#[test]
fn every_entry_serializes_as_it_is_stored() {
    let stored: Value = json!({"z": 1, "a": [2], "task": "T-1"});
    assert_eq!(
        serde_json::to_value(Claim::from_value(&stored)).unwrap(),
        stored
    );
    assert_eq!(
        serde_json::to_value(Completion::from_value(&stored)).unwrap(),
        stored
    );
    assert_eq!(
        serde_json::to_value(WaitingEntry::from_value(&stored)).unwrap(),
        stored
    );
    assert_eq!(
        serde_json::to_value(Resolution::from_value(&stored)).unwrap(),
        stored
    );
}
