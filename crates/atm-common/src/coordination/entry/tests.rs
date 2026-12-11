//! The coordination record's entries: made in the order the record writes them, read by field (absent when missing or of
//! another type), kept whole with what this atm doesn't know, and a claim's lease judged at a time.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::{Claim, Completion, Decision, Resolution, Wait, WaitingEntry};
use crate::task::{Answer, NoteText, Question};
use crate::{Actor, BlockedOn, BranchName, Instant, StatusId, TaskId, WorktreePath};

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

fn status_id(id: &str) -> StatusId {
    StatusId::parse(id).unwrap()
}

/// The texts of typed texts, to compare with.
fn texts<'a, T: std::fmt::Display + 'a>(items: impl Iterator<Item = &'a T>) -> Vec<String> {
    items.map(ToString::to_string).collect()
}

const AT: &str = "2026-05-01T10:00:00Z";
const UNTIL: &str = "2026-05-01T12:00:00Z";

fn now(at: &str) -> Instant {
    Instant::parse(at).unwrap()
}

/// The entry an object of the record's file is.
fn read<T: DeserializeOwned>(stored: &Value) -> T {
    serde_json::from_value(stored.clone()).expect("an object is an entry")
}

/// The entry as the record's file keeps it.
fn written(entry: &impl Serialize) -> Value {
    serde_json::to_value(entry).unwrap()
}

#[test]
fn a_new_claim_is_stored_in_its_fields_order_with_nulls_for_what_it_lacks() {
    let claim = Claim::new(
        &task_id("T-1"),
        Some(&actor("claude:1")),
        (Some(&worktree("/w")), Some(&branch("main"))),
        now(AT),
        now(UNTIL),
    );
    assert_eq!(
        serde_json::to_string(&claim).unwrap(),
        r#"{"task":"T-1","agent":"claude:1","branch":"main","worktree":"/w","claimed_at":"2026-05-01T10:00:00Z","lease_expires_at":"2026-05-01T12:00:00Z"}"#
    );
    assert_eq!(
        [
            claim.task().map(ToString::to_string),
            claim.agent().map(ToString::to_string),
            claim.branch().map(ToString::to_string),
            claim.worktree().map(ToString::to_string)
        ],
        ["T-1", "claude:1", "main", "/w"].map(|text| Some(text.to_string()))
    );
    assert_eq!(
        (
            claim.claimed_at(),
            claim.lease_expires_at(),
            claim.renewed_at()
        ),
        (Some(now(AT)), Some(now(UNTIL)), None)
    );
    let bare = Claim::new(&task_id("T-2"), None, (None, None), now(AT), now(UNTIL));
    assert_eq!(
        written(&bare),
        json!({"task": "T-2", "agent": null, "branch": null, "worktree": null, "claimed_at": AT, "lease_expires_at": UNTIL})
    );
    assert_eq!(
        (bare.agent(), bare.branch(), bare.worktree()),
        (None, None, None)
    );
}

#[test]
fn a_claim_is_held_while_its_lease_runs_by_its_agent() {
    let claim = Claim::new(
        &task_id("T-1"),
        Some(&actor("claude:1")),
        (None, None),
        now(AT),
        now(UNTIL),
    );
    assert!(claim.runs_at(now(AT)));
    assert_eq!(claim.holder(now(AT)), Some(&actor("claude:1")));
    // At its end and past it: run out
    for at in [UNTIL, "2026-05-02T00:00:00Z"] {
        assert!(!claim.runs_at(now(at)), "{at}");
        assert_eq!(claim.holder(now(at)), None, "{at}");
    }
    // A lease running without an agent: held by nobody
    let anonymous = Claim::new(&task_id("T-1"), None, (None, None), now(AT), now(UNTIL));
    assert!(anonymous.runs_at(now(AT)));
    assert_eq!(anonymous.holder(now(AT)), None);
}

#[test]
fn a_claim_without_a_readable_lease_has_run_out() {
    for stored in [
        json!({"task": "T-1", "agent": "a"}),
        json!({"task": "T-1", "agent": "a", "lease_expires_at": "soon"}),
        json!({"task": "T-1", "agent": "a", "lease_expires_at": 5}),
        json!({}),
    ] {
        let claim: Claim = read(&stored);
        assert!(!claim.runs_at(Instant::EPOCH), "{stored}");
        assert_eq!(claim.holder(Instant::EPOCH), None, "{stored}");
    }
}

/// The record reads an entry that isn't an object as one with no fields (its tests); the entry itself is an object
#[test]
fn an_entry_is_read_from_an_object_only() {
    for stored in [json!("x"), json!(3), json!([1]), json!(null)] {
        assert!(
            serde_json::from_value::<Claim>(stored.clone()).is_err(),
            "{stored}"
        );
        assert!(serde_json::from_value::<Completion>(stored.clone()).is_err());
        assert!(serde_json::from_value::<WaitingEntry>(stored.clone()).is_err());
        assert!(serde_json::from_value::<Resolution>(stored.clone()).is_err());
    }
    assert_eq!(read::<Claim>(&json!({})), Claim::default());
    assert_eq!(
        written(&read::<Claim>(&json!({}))),
        json!({}),
        "no null written for a field its file lacked"
    );
}

#[test]
fn a_field_of_another_type_reads_as_absent_and_is_kept() {
    let stored = json!({
        "task": 1, "agent": ["a"], "branch": {}, "worktree": true, "claimed_at": 2, "lease_expires_at": null,
        "renewed_at": 3, "by": "someone else's field"
    });
    let claim: Claim = read(&stored);
    assert_eq!(
        [
            claim.task().map(ToString::to_string),
            claim.agent().map(ToString::to_string),
            claim.branch().map(ToString::to_string),
            claim.worktree().map(ToString::to_string),
        ],
        [None, None, None, None]
    );
    assert_eq!(
        [
            claim.claimed_at(),
            claim.lease_expires_at(),
            claim.renewed_at()
        ],
        [None; 3]
    );
    assert_eq!(written(&claim), stored);
    // A text that isn't a time reads as absent too, and is kept
    let odd = json!({"claimed_at": "soon", "renewed_at": "2026-05-01"});
    let claim: Claim = read(&odd);
    assert_eq!((claim.claimed_at(), claim.renewed_at()), (None, None));
    assert_eq!(written(&claim), odd);
    // So does a text that is no task's ID, no branch's name or no working copy's folder, and doctor names each
    let odd = json!({"task": "-x", "agent": "claude:a", "branch": "a..b", "worktree": ""});
    let claim: Claim = read(&odd);
    assert_eq!(
        (claim.task(), claim.branch(), claim.worktree()),
        (None, None, None)
    );
    assert_eq!(claim.agent(), Some(&actor("claude:a")));
    assert_eq!(written(&claim), odd);
    assert_eq!(
        crate::json_record::held_by_name(&claim.malformed_fields()),
        [
            ("task", "'-x'".to_string()),
            ("branch", "'a..b'".into()),
            ("worktree", "''".into())
        ]
    );
}

#[test]
fn an_entry_atm_wrote_is_written_back_byte_for_byte() {
    let claim = Claim::new(
        &task_id("T-1"),
        Some(&actor("a")),
        (None, Some(&branch("main"))),
        now(AT),
        now(UNTIL),
    );
    let text = serde_json::to_string(&claim).unwrap();
    assert_eq!(
        serde_json::to_string(&serde_json::from_str::<Claim>(&text).unwrap()).unwrap(),
        text
    );
    let (task, status) = (task_id("T-2"), status_id("blocked"));
    let wait = Wait {
        task: Some(&task),
        status: Some(&status),
        waiting_on: Some(BlockedOn::User),
        questions: &[Question::try_from("why?").unwrap()],
        review_state: None,
    };
    let entry = WaitingEntry::new(&wait, (Some(&worktree("/w")), None), now(AT));
    let text = serde_json::to_string(&entry).unwrap();
    assert_eq!(
        serde_json::to_string(&serde_json::from_str::<WaitingEntry>(&text).unwrap()).unwrap(),
        text
    );
    // One another atm wrote without the fields this one writes as null: written back without them
    let older = r#"{"task":"T-3","answers":[],"command":"approve"}"#;
    assert_eq!(
        serde_json::to_string(&serde_json::from_str::<Resolution>(older).unwrap()).unwrap(),
        older
    );
}

#[test]
fn a_list_with_an_element_of_another_type_is_kept_until_it_changes_and_a_malformed_lease_goes_when_shown()
 {
    let stored = json!({"task": "T-1", "questions": ["a?", 3], "answers": "yes"});
    let entry: WaitingEntry = read(&stored);
    assert_eq!(texts(entry.questions()), ["a?"]);
    assert_eq!(written(&entry), stored);
    let resolution: Resolution = read(&stored);
    assert_eq!(resolution.answers().count(), 0);
    assert_eq!(written(&resolution), stored);
    let claim: Claim = read(&json!({"task": "T-1", "lease_expires_at": 5, "renewed_at": "x"}));
    assert_eq!(written(&claim.without_lease()), json!({"task": "T-1"}));
}

#[test]
fn a_renewal_moves_the_lease_and_records_when_keeping_the_rest() {
    let mut claim: Claim = read(&json!({
        "task": "T-1", "agent": "a", "lease_expires_at": UNTIL, "other": 1
    }));
    claim.renew(now("2026-05-01T14:00:00Z"), now(AT));
    assert_eq!(
        written(&claim),
        json!({"task": "T-1", "agent": "a", "lease_expires_at": "2026-05-01T14:00:00Z", "other": 1, "renewed_at": AT})
    );
    // Again: both fields stay where they are
    claim.renew(now("2026-05-01T16:00:00Z"), now("2026-05-01T11:00:00Z"));
    let keys: Vec<String> = written(&claim)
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
    let mut claim = Claim::new(
        &task_id("T-1"),
        Some(&actor("a")),
        (None, Some(&branch("main"))),
        now(AT),
        now(UNTIL),
    );
    claim.renew(now("2026-05-01T14:00:00Z"), now(AT));
    assert_eq!(
        written(&claim.without_lease()),
        json!({"task": "T-1", "agent": "a", "branch": "main", "worktree": null, "claimed_at": AT})
    );
    assert_eq!(Claim::default().without_lease(), Claim::default());
}

#[test]
fn a_completion_is_stored_in_its_fields_order() {
    let done = Completion::new(
        &task_id("T-1"),
        Some(&actor("a")),
        (Some(&worktree("/w")), None),
        now(AT),
    );
    assert_eq!(
        serde_json::to_string(&done).unwrap(),
        r#"{"task":"T-1","agent":"a","branch":null,"worktree":"/w","completed_at":"2026-05-01T10:00:00Z"}"#
    );
}

#[test]
fn a_waiting_entry_is_stored_in_its_fields_order_and_read_by_field() {
    let questions = vec![
        Question::try_from("Which board?").unwrap(),
        Question::try_from("When?").unwrap(),
    ];
    let (task, status) = (task_id("T-1"), status_id("blocked"));
    let entry = WaitingEntry::new(
        &Wait {
            task: Some(&task),
            status: Some(&status),
            waiting_on: Some(BlockedOn::User),
            questions: &questions,
            review_state: None,
        },
        (Some(&worktree("/w")), Some(&branch("dev"))),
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
        (Some(&task), Some(&status), Some(BlockedOn::User), None)
    );
    assert_eq!(texts(entry.questions()), ["Which board?", "When?"]);
    assert_eq!(
        (
            entry.worktree().map(WorktreePath::as_str),
            entry.branch().map(BranchName::as_str),
            entry.at()
        ),
        (Some("/w"), Some("dev"), Some(now(AT)))
    );
    // Only the questions that are texts a question may be; none when it has no list
    let long = "q".repeat(crate::task::MAX_NOTE + 1);
    let odd: WaitingEntry = read(&json!({"questions": ["a", 1, null, long, "b"]}));
    assert_eq!(texts(odd.questions()), ["a", "b"]);
    for stored in [json!({}), json!({"questions": "a"})] {
        assert_eq!(
            read::<WaitingEntry>(&stored).questions().count(),
            0,
            "{stored}"
        );
    }
}

#[test]
fn a_resolution_is_stored_in_its_fields_order_and_read_by_field() {
    let answers = vec![Answer::try_from("yes").unwrap()];
    let decided = Resolution::new(
        &Decision {
            task: &task_id("T-1"),
            command: "unblock",
            answers: &answers,
            reason: None,
            by: Some(&actor("ada")),
        },
        now(AT),
        Some(&worktree("/w")),
    );
    assert_eq!(
        serde_json::to_string(&decided).unwrap(),
        r#"{"task":"T-1","command":"unblock","answers":["yes"],"reason":null,"by":"ada","at":"2026-05-01T10:00:00Z","worktree":"/w"}"#
    );
    assert_eq!(
        (
            decided.command(),
            decided.reason(),
            decided.by().map(ToString::to_string),
            decided.worktree().map(WorktreePath::as_str)
        ),
        (Some("unblock"), None, Some("ada".to_string()), Some("/w"))
    );
    assert_eq!(texts(decided.answers()), ["yes"]);
    let odd: Resolution = read(&json!({"answers": [1, "b"], "reason": "r", "worktree": null}));
    assert_eq!(texts(odd.answers()), ["b"]);
    assert_eq!(
        (odd.reason(), odd.worktree()),
        (Some(&NoteText::try_from("r").unwrap()), None)
    );
    // A reason longer than a note reads as none, and is kept
    let long = json!({"reason": "r".repeat(crate::task::MAX_NOTE + 1)});
    let resolution: Resolution = read(&long);
    assert_eq!(resolution.reason(), None);
    assert_eq!(written(&resolution), long);
    assert_eq!(
        read::<Resolution>(&json!({"answers": "a"}))
            .answers()
            .count(),
        0
    );
}

#[test]
fn every_entry_serializes_as_it_is_stored() {
    let stored: Value = json!({"z": 1, "a": [2], "task": "T-1"});
    assert_eq!(written(&read::<Claim>(&stored)), stored);
    assert_eq!(written(&read::<Completion>(&stored)), stored);
    assert_eq!(written(&read::<WaitingEntry>(&stored)), stored);
    assert_eq!(written(&read::<Resolution>(&stored)), stored);
}

/// Each entry by its own fields: `task` is every entry's, `agent` a claim's and not a decision's
#[test]
fn every_entry_names_its_malformed_fields_not_those_it_doesnt_know() {
    use crate::json_record::held_by_name;
    let stored = json!({"task": 5, "agent": 5, "custom": 1, "at": "soon"});
    let task = ("task", "5".to_string());
    assert_eq!(
        held_by_name(&read::<Claim>(&stored).malformed_fields()),
        [task.clone(), ("agent", "5".into())]
    );
    assert_eq!(
        held_by_name(&read::<Completion>(&stored).malformed_fields()),
        [task.clone(), ("agent", "5".into())]
    );
    assert_eq!(
        held_by_name(&read::<WaitingEntry>(&stored).malformed_fields()),
        [task.clone(), ("at", "'soon'".into())]
    );
    assert_eq!(
        held_by_name(&read::<Resolution>(&stored).malformed_fields()),
        [task, ("at", "'soon'".into())]
    );
    assert_eq!(
        held_by_name(&read::<WaitingEntry>(&json!({"questions": ["ok?", 5]})).malformed_fields()),
        [("questions", "5".into())]
    );
}
