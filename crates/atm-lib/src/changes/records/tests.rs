use atm_common::{CoordinationRecord, ProjectRecord, Task};
use atm_db::working::WorkLocation;
use serde_json::{Map, Value, json};

use super::super::test_support::NOW;
use super::super::worktrees::WaitingCopy;
use super::{record_change, record_start};
use crate::state::test_support::plain;
use crate::state::{Command, StatusCommand};

fn here() -> WorkLocation {
    WorkLocation {
        worktree: Some(atm_common::WorktreePath::parse("/wt/main").unwrap()),
        branch: Some(atm_common::BranchName::parse("main").unwrap()),
    }
}

fn store_with(sections: &[&str]) -> Map<String, Value> {
    let mut store = json!({"claims": {}, "completed": {}, "waiting": {}, "resolved": {}});
    for section in sections {
        store[*section]["T-1"] = json!({"task": "T-1", "worktree": "/wt/other"});
    }
    store.as_object().unwrap().clone()
}

fn after(stored: &Map<String, Value>, command: Command, status: &str) -> Map<String, Value> {
    after_change(stored, &plain(command), status, None)
}

fn after_change(
    stored: &Map<String, Value>,
    change: &StatusCommand,
    status: &str,
    waits_in: Option<&str>,
) -> Map<String, Value> {
    let task: Task = serde_json::from_value(json!({"id": "T-1", "status": status})).unwrap();
    let record = serde_json::from_value::<ProjectRecord>(json!({"tasks": [task]})).unwrap();
    let mut store = coordination(stored);
    let waits_in = waits_in.map(|worktree| WaitingCopy {
        worktree: Some(atm_common::WorktreePath::parse(worktree).unwrap()),
    });
    record_change(
        &mut store,
        &here(),
        &record,
        change,
        &task,
        waits_in,
        Some(&atm_common::Actor::named("claude:a")),
        NOW,
    );
    stored_map(&store)
}

fn coordination(stored: &Map<String, Value>) -> CoordinationRecord {
    serde_json::from_value(Value::Object(stored.clone())).expect("a record")
}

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
        &serde_json::from_value::<ProjectRecord>(json!({"tasks": [{"id": "T-1"}]})).unwrap(),
        &atm_common::TaskId::parse("T-1").unwrap(),
        Some(&atm_common::Actor::named("claude:a")),
        NOW,
    );
    assert_eq!(
        store
            .claim(&atm_common::TaskId::parse("T-1").unwrap())
            .as_ref(),
        Some(&claim)
    );
    assert_eq!(
        [
            claim.agent().map(ToString::to_string),
            claim.worktree().map(ToString::to_string),
            claim.branch().map(ToString::to_string)
        ],
        ["claude:a", "/wt/main", "main"].map(|text| Some(text.to_string()))
    );
    let stored = stored_map(&store);
    assert!(!has(&stored, "completed") && !has(&stored, "waiting"));
}

#[test]
fn done_drops_the_claim_and_is_recorded_for_the_other_worktrees() {
    let store = after(&store_with(&["claims"]), Command::Done, "done");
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
        let store = after(&store_with(&["claims"]), command, status);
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
        let store = after(&store_with(&["waiting"]), command, "todo");
        assert!(!has(&store, "waiting"), "{command:?}");
        assert!(!has(&store, "resolved"), "{command:?}");
    }
}

#[test]
fn a_decision_on_a_task_waiting_in_another_worktree_is_kept_for_it() {
    let answers = StatusCommand::Unblock {
        answers: vec!["Yes".try_into().unwrap()],
        handoff: Some("a handoff".try_into().unwrap()),
    };
    let store = after_change(
        &store_with(&["waiting"]),
        &answers,
        "todo",
        Some("/wt/other"),
    );
    assert!(!has(&store, "waiting"));
    assert_eq!(
        store["resolved"]["T-1"],
        json!({
            "task": "T-1", "command": "unblock", "answers": ["Yes"], "by": "claude:a",
            "at": "2026-05-01T08:00:00Z", "worktree": "/wt/other"
        })
    );
    let skipped = StatusCommand::Skip {
        resolution: crate::state::SkipResolution::WontDo,
        reason: Some("why".try_into().unwrap()),
    };
    let store = after_change(
        &store_with(&["waiting"]),
        &skipped,
        "skipped",
        Some("/wt/other"),
    );
    assert_eq!(
        store["resolved"]["T-1"],
        json!({
            "task": "T-1", "command": "skip", "reason": "why", "by": "claude:a",
            "at": "2026-05-01T08:00:00Z", "worktree": "/wt/other"
        })
    );
}

#[test]
fn a_decision_still_to_be_applied_elsewhere_is_kept_and_one_for_here_is_dropped() {
    let kept = after(&store_with(&["resolved"]), Command::Release, "todo");
    assert_eq!(kept["resolved"]["T-1"]["worktree"], json!("/wt/other"));
    let mut store = store_with(&[]);
    store["resolved"]
        .as_object_mut()
        .unwrap()
        .insert("T-1".into(), json!({"task": "T-1", "worktree": "/wt/main"}));
    let dropped = after(&store, Command::Release, "todo");
    assert!(!has(&dropped, "resolved"));
}
