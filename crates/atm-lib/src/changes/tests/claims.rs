//! The claim rules (ATM-580): who may change a task, from which working copy, and when a claim ends.

use atm_common::Instant;
use serde_json::json;

use super::super::change_task_status;
use super::super::test_support::{NOW, field, held, project, project_in, records};
use crate::state::{Command, Options};

#[test]
fn a_free_task_is_claimed_with_this_working_copys_branch_and_worktree_and_a_lease() {
    let mut p = project_in(
        &json!([{"id": "T-1", "status": "todo"}]),
        "alice",
        "main",
        &json!({}),
    );
    let started = change_task_status(&mut p, Command::Start, "T-1", &Options::default()).unwrap();
    let claim = started.claim.expect("a claim");
    // As it is written to the store
    assert_eq!(
        &serde_json::to_value(&claim).unwrap(),
        &records(&p, "claims")["T-1"]
    );
    assert_eq!(
        (claim.agent(), claim.branch(), claim.worktree()),
        (Some("alice"), Some("main"), Some("/wt/main"))
    );
    // Claimed now, the default lease two hours
    assert_eq!(
        (claim.claimed_at(), claim.lease_expires_at()),
        (Some(NOW), Instant::parse("2026-05-01T10:00:00Z"))
    );
    assert_eq!(started.task.started_at(), Some(NOW));
}

#[test]
fn a_task_another_agent_holds_is_refused_to_every_command_that_changes_it() {
    let tasks = json!([{"id": "T-1", "status": "in_progress"}]);
    let claims = json!({"T-1": held("T-1", "alice", "main", 600)});
    let block = Options {
        waiting_on: Some("user".into()),
        questions: vec!["Which?".into()],
        ..Options::default()
    };
    let fail = Options {
        reason: Some("no".into()),
        ..Options::default()
    };
    for (command, options) in [
        (Command::Start, Options::default()),
        (Command::Done, Options::default()),
        (Command::Release, Options::default()),
        (Command::Fail, fail),
        (Command::Block, block),
    ] {
        let mut bob = project_in(&tasks, "bob", "main", &claims);
        let error = change_task_status(&mut bob, command, "T-1", &options).unwrap_err();
        assert_eq!(error.code(), 4, "{command:?}");
        assert!(
            error.to_string().contains("it is claimed by alice until "),
            "{command:?}: {error}"
        );
        // Nothing changed: the task is still alice's
        assert_eq!(records(&bob, "claims")["T-1"]["agent"], json!("alice"));
        assert_eq!(field(&bob, "T-1", "status"), json!("in_progress"));
    }
}

#[test]
fn a_task_claimed_in_another_worktree_is_refused_there_though_it_is_to_do_here() {
    let tasks = json!([{"id": "T-1", "status": "todo"}]);
    let claims = json!({"T-1": held("T-1", "alice", "main", 600)});
    let mut bob = project_in(&tasks, "bob", "agent-2", &claims);
    let error =
        change_task_status(&mut bob, Command::Start, "T-1", &Options::default()).unwrap_err();
    assert_eq!(error.code(), 4);
    assert!(
        error
            .to_string()
            .starts_with("can't start T-1: it is claimed by alice until ")
    );
}

#[test]
fn the_holder_starting_its_own_task_again_is_refused_and_keeps_its_claim() {
    let mut p = project_in(
        &json!([{"id": "T-1", "status": "todo"}]),
        "alice",
        "main",
        &json!({}),
    );
    change_task_status(&mut p, Command::Start, "T-1", &Options::default()).unwrap();
    let before = records(&p, "claims")["T-1"].clone();
    let error = change_task_status(&mut p, Command::Start, "T-1", &Options::default()).unwrap_err();
    // Its own: the state machine's refusal (exit code 1), not another agent's claim (4)
    assert_eq!(
        (error.to_string(), error.code()),
        (
            "can't start T-1: it is in_progress, not todo or in_review".into(),
            1
        )
    );
    assert_eq!(records(&p, "claims")["T-1"], before);
}

#[test]
fn a_released_task_is_free_again_and_another_agent_may_claim_it() {
    let tasks = json!([{"id": "T-1", "status": "in_progress"}]);
    let mut alice = project_in(
        &tasks,
        "alice",
        "main",
        &json!({"T-1": held("T-1", "alice", "main", 600)}),
    );
    let note = Options {
        note: Some("half done".into()),
        ..Options::default()
    };
    let released = change_task_status(&mut alice, Command::Release, "T-1", &note).unwrap();
    assert_eq!(released.claim, None);
    assert!(records(&alice, "claims").is_empty());
    assert_eq!(released.task.status(), Some("todo"));
    let mut bob = alice.with_actor(Some("bob".into()));
    let started = change_task_status(&mut bob, Command::Start, "T-1", &Options::default()).unwrap();
    assert_eq!(started.claim.unwrap().agent(), Some("bob"));
}

#[test]
fn an_expired_lease_is_taken_over_by_the_next_agent() {
    let tasks = json!([{"id": "T-1", "status": "in_progress"}]);
    let claims = json!({"T-1": held("T-1", "alice", "main", -10)});
    let mut bob = project_in(&tasks, "bob", "main", &claims);
    let started = change_task_status(&mut bob, Command::Start, "T-1", &Options::default()).unwrap();
    assert_eq!(started.expired.len(), 1);
    assert_eq!(started.expired[0].agent(), Some("alice"));
    assert_eq!(started.claim.unwrap().agent(), Some("bob"));
}

#[test]
fn its_holder_coming_back_after_the_lease_ran_out_is_told_how_to_go_on() {
    let tasks = json!([{"id": "T-1", "status": "in_progress"}]);
    let claims = json!({"T-1": held("T-1", "alice", "main", -10)});
    let block = Options {
        waiting_on: Some("user".into()),
        questions: vec!["Which?".into()],
        ..Options::default()
    };
    for (command, options, then) in [
        (Command::Done, Options::default(), "atm task state T-1 done"),
        (
            Command::Review,
            Options::default(),
            "atm task state T-1 in_review",
        ),
        (Command::Block, block, "atm task state T-1 blocked"),
        (
            Command::Release,
            Options::default(),
            "atm task state T-1 todo",
        ),
    ] {
        let mut alice = project_in(&tasks, "alice", "main", &claims);
        let error = change_task_status(&mut alice, command, "T-1", &options).unwrap_err();
        assert_eq!(error.code(), 4, "{command:?}");
        let message = error.to_string();
        assert!(
            message.starts_with("T-1: your lease expired at "),
            "{message}"
        );
        assert!(message.contains(then), "{command:?}: {message}");
        // The expiry is written: the task is to do again, as `atm task details` shows it
        assert_eq!(field(&alice, "T-1", "status"), json!("todo"));
    }
}

#[test]
fn a_block_is_recorded_for_every_worktree_and_unblocking_ends_it() {
    let mut p = project(&json!([{"id": "T-1", "status": "todo"}]), "alice");
    let block = Options {
        waiting_on: Some("user".into()),
        questions: vec!["Which?".into()],
        ..Options::default()
    };
    change_task_status(&mut p, Command::Block, "T-1", &block).unwrap();
    assert_eq!(records(&p, "waiting")["T-1"]["waiting_on"], json!("user"));
    let answer = Options {
        answers: vec!["A".into()],
        ..Options::default()
    };
    change_task_status(&mut p, Command::Unblock, "T-1", &answer).unwrap();
    assert!(!records(&p, "waiting").contains_key("T-1"));
}
