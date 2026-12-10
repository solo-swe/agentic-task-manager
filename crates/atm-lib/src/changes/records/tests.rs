//! What a status change writes to the clone's shared records: the claim taken or dropped, done recorded until the
//! branches merge, a wait recorded for every worktree or ended, and a decision kept for the worktree it waits in.

use atm_common::{CoordinationRecord, ProjectRecord, Task};
use atm_db::working::WorkLocation;
use serde_json::{Map, Value, json};

use super::super::test_support::NOW;
use super::super::worktrees::WaitingCopy;
use super::{record_change, record_start};
use crate::state::{Command, Options};

fn here() -> WorkLocation {
    WorkLocation {
        worktree: Some("/wt/main".into()),
        branch: Some("main".into()),
    }
}

/// The records with T-1 in each of `sections`, as another worktree left it
fn store_with(sections: &[&str]) -> Map<String, Value> {
    let mut store = json!({"claims": {}, "completed": {}, "waiting": {}, "resolved": {}});
    for section in sections {
        store[*section]["T-1"] = json!({"task": "T-1", "worktree": "/wt/other"});
    }
    store.as_object().unwrap().clone()
}

/// The records after `command` on T-1 (`status` after it) by claude:a, decided for a wait in `waits_in`, as stored
fn after(
    stored: &Map<String, Value>,
    command: Command,
    status: &str,
    options: &Options,
    waits_in: Option<&str>,
) -> Map<String, Value> {
    let task: Task = serde_json::from_value(json!({"id": "T-1", "status": status})).unwrap();
    let record = ProjectRecord::from_value(json!({"tasks": [task]})).unwrap();
    let mut store = coordination(stored);
    let waits_in = waits_in.map(|worktree| WaitingCopy {
        worktree: Some(worktree.into()),
    });
    record_change(
        &mut store,
        &here(),
        &record,
        command,
        &task,
        options,
        waits_in,
        Some("claude:a"),
        NOW,
    );
    stored_map(&store)
}

/// The record a store file holding `stored` gives
fn coordination(stored: &Map<String, Value>) -> CoordinationRecord {
    serde_json::from_value(Value::Object(stored.clone())).expect("a record")
}

/// The record as its file holds it
fn stored_map(store: &CoordinationRecord) -> Map<String, Value> {
    let Value::Object(stored) = json!(store) else {
        unreachable!("a record is written as an object")
    };
    stored
}

fn has(store: &Map<String, Value>, section: &str) -> bool {
    store[section].get("T-1").is_some()
}

#[test]
fn a_start_claims_the_task_here_and_it_is_no_longer_done_or_waiting_anywhere() {
    let mut store = coordination(&store_with(&["completed", "waiting"]));
    let claim = record_start(
        &mut store,
        &here(),
        &ProjectRecord::from_value(json!({"tasks": [{"id": "T-1"}]})).unwrap(),
        "T-1",
        Some("claude:a"),
        NOW,
    );
    assert_eq!(store.claim("T-1").as_ref(), Some(&claim));
    assert_eq!(
        (claim.agent(), claim.worktree(), claim.branch()),
        (Some("claude:a"), Some("/wt/main"), Some("main"))
    );
    let stored = stored_map(&store);
    assert!(!has(&stored, "completed") && !has(&stored, "waiting"));
}

#[test]
fn done_drops_the_claim_and_is_recorded_for_the_other_worktrees() {
    let store = after(
        &store_with(&["claims"]),
        Command::Done,
        "done",
        &Options::default(),
        None,
    );
    assert!(!has(&store, "claims"));
    assert_eq!(store["completed"]["T-1"]["agent"], json!("claude:a"));
    assert_eq!(store["completed"]["T-1"]["worktree"], json!("/wt/main"));
}

#[test]
fn a_reopened_task_is_no_longer_claimed_or_done_anywhere() {
    let store = after(
        &store_with(&["claims", "completed"]),
        Command::Reopen,
        "todo",
        &Options::default(),
        None,
    );
    assert!(!has(&store, "claims") && !has(&store, "completed"));
}

#[test]
fn the_commands_that_leave_a_task_waiting_record_it_for_every_worktree() {
    for (command, status) in [
        (Command::Block, "blocked"),
        (Command::Review, "in_review"),
        (Command::Approve, "in_review"),
        (Command::RequestChanges, "in_review"),
        (Command::Reject, "in_review"),
    ] {
        let store = after(
            &store_with(&["claims"]),
            command,
            status,
            &Options::default(),
            None,
        );
        assert!(!has(&store, "claims"), "{command:?}");
        assert_eq!(
            store["waiting"]["T-1"]["status"],
            json!(status),
            "{command:?}"
        );
        assert_eq!(
            store["waiting"]["T-1"]["worktree"],
            json!("/wt/main"),
            "{command:?}"
        );
    }
}

#[test]
fn any_other_change_ends_the_wait() {
    for command in [
        Command::Unblock,
        Command::Drop,
        Command::Skip,
        Command::Release,
    ] {
        let store = after(
            &store_with(&["waiting"]),
            command,
            "todo",
            &Options::default(),
            None,
        );
        assert!(!has(&store, "waiting"), "{command:?}");
        assert!(!has(&store, "resolved"), "{command:?}");
    }
}

#[test]
fn a_decision_on_a_task_waiting_in_another_worktree_is_kept_for_it() {
    let answers = Options {
        answers: vec!["Yes".into()],
        reason: Some("why".into()),
        ..Options::default()
    };
    let store = after(
        &store_with(&["waiting"]),
        Command::Unblock,
        "todo",
        &answers,
        Some("/wt/other"),
    );
    assert!(!has(&store, "waiting"));
    assert_eq!(
        store["resolved"]["T-1"],
        json!({
            "task": "T-1", "command": "unblock", "answers": ["Yes"], "reason": "why", "by": "claude:a",
            "at": "2026-05-01T08:00:00Z", "worktree": "/wt/other"
        })
    );
}

#[test]
fn a_decision_still_to_be_applied_elsewhere_is_kept_and_one_for_here_is_dropped() {
    // Decided for another worktree before: still to be applied there
    let kept = after(
        &store_with(&["resolved"]),
        Command::Release,
        "todo",
        &Options::default(),
        None,
    );
    assert_eq!(kept["resolved"]["T-1"]["worktree"], json!("/wt/other"));
    // Decided for this one: the change here supersedes it
    let mut store = store_with(&[]);
    store["resolved"]
        .as_object_mut()
        .unwrap()
        .insert("T-1".into(), json!({"task": "T-1", "worktree": "/wt/main"}));
    let dropped = after(&store, Command::Release, "todo", &Options::default(), None);
    assert!(!has(&dropped, "resolved"));
}
