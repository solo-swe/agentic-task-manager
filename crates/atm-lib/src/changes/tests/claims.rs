//! The claim rules (ATM-580): who may change a task, from which working copy, and when a claim ends.

use atm_common::Instant;
use atm_common::task::{Answer, Question};
use serde_json::json;

use super::super::change_task_status;
use super::super::test_support::{NOW, field, held, project, project_in, records, sid, tid};
use crate::state::test_support::plain;
use crate::state::{BlockCause, Command, StatusCommand};
use atm_common::BlockedOn;

/// A block on the user, asking one question.
fn block() -> StatusCommand {
    StatusCommand::Block {
        on: BlockedOn::User,
        cause: BlockCause::new(vec![Question::try_from("Which?").unwrap()], None).unwrap(),
    }
}

#[test]
fn a_free_task_is_claimed_with_this_working_copys_branch_and_worktree_and_a_lease() {
    let mut p = project_in(
        &json!([{"id": "T-1", "status": "todo"}]),
        "alice",
        "main",
        &json!({}),
    );
    let started = change_task_status(&mut p, &plain(Command::Start), &tid("T-1"), None).unwrap();
    let claim = started.claim.expect("a claim");
    // As it is written to the store
    assert_eq!(
        &serde_json::to_value(&claim).unwrap(),
        &records(&p, "claims")["T-1"]
    );
    assert_eq!(
        [
            claim.agent().map(ToString::to_string),
            claim.branch().map(ToString::to_string),
            claim.worktree().map(ToString::to_string)
        ],
        ["alice", "main", "/wt/main"].map(|text| Some(text.to_string()))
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
    let fail = StatusCommand::Fail {
        reason: Some("no".try_into().unwrap()),
    };
    for change in [
        plain(Command::Start),
        plain(Command::Done),
        plain(Command::Release),
        fail,
        block(),
    ] {
        let command = change.command();
        let mut bob = project_in(&tasks, "bob", "main", &claims);
        let error = change_task_status(&mut bob, &change, &tid("T-1"), None).unwrap_err();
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
        change_task_status(&mut bob, &plain(Command::Start), &tid("T-1"), None).unwrap_err();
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
    change_task_status(&mut p, &plain(Command::Start), &tid("T-1"), None).unwrap();
    let before = records(&p, "claims")["T-1"].clone();
    let error = change_task_status(&mut p, &plain(Command::Start), &tid("T-1"), None).unwrap_err();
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
    let release = StatusCommand::Release {
        handoff: Some("half done".try_into().unwrap()),
    };
    let released = change_task_status(&mut alice, &release, &tid("T-1"), None).unwrap();
    assert_eq!(released.claim, None);
    assert!(records(&alice, "claims").is_empty());
    assert_eq!(released.task.status(), Some(&sid("todo")));
    let mut bob = alice.with_actor(Some("bob".into()));
    let started = change_task_status(&mut bob, &plain(Command::Start), &tid("T-1"), None).unwrap();
    assert_eq!(
        started.claim.unwrap().agent(),
        Some(&atm_common::Actor::named("bob"))
    );
}

#[test]
fn an_expired_lease_is_taken_over_by_the_next_agent() {
    let tasks = json!([{"id": "T-1", "status": "in_progress"}]);
    let claims = json!({"T-1": held("T-1", "alice", "main", -10)});
    let mut bob = project_in(&tasks, "bob", "main", &claims);
    let started = change_task_status(&mut bob, &plain(Command::Start), &tid("T-1"), None).unwrap();
    assert_eq!(started.expired.len(), 1);
    assert_eq!(
        started.expired[0].agent(),
        Some(&atm_common::Actor::named("alice"))
    );
    assert_eq!(
        started.claim.unwrap().agent(),
        Some(&atm_common::Actor::named("bob"))
    );
}

#[test]
fn its_holder_coming_back_after_the_lease_ran_out_is_told_how_to_go_on() {
    let tasks = json!([{"id": "T-1", "status": "in_progress"}]);
    let claims = json!({"T-1": held("T-1", "alice", "main", -10)});
    for (change, then) in [
        (plain(Command::Done), "atm task state T-1 done"),
        (plain(Command::Review), "atm task state T-1 in_review"),
        (block(), "atm task state T-1 blocked"),
        (plain(Command::Release), "atm task state T-1 todo"),
    ] {
        let command = change.command();
        let mut alice = project_in(&tasks, "alice", "main", &claims);
        let error = change_task_status(&mut alice, &change, &tid("T-1"), None).unwrap_err();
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
    change_task_status(&mut p, &block(), &tid("T-1"), None).unwrap();
    assert_eq!(records(&p, "waiting")["T-1"]["waiting_on"], json!("user"));
    let answer = StatusCommand::Unblock {
        answers: vec![Answer::try_from("A").unwrap()],
        handoff: None,
    };
    change_task_status(&mut p, &answer, &tid("T-1"), None).unwrap();
    assert!(!records(&p, "waiting").contains_key("T-1"));
}
