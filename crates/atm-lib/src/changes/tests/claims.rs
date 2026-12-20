//! The claim rules (ATM-580): who may change a task, from which working copy, and when a claim ends.

use atm_common::Instant;
use atm_common::task::{Answer, Question};
use serde_json::{Value, json};

use super::super::change_task_status;
use super::super::test_support::{NOW, field, held, project, project_in, records, sid, tid};
use crate::Project;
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

/// ATM-900: a pull merged another working copy's start of a task claimed here (the newer start wins). The claim here is
/// dropped, the task left theirs, and its agent told when it acts on it as its own; a person may still finish it, and a
/// claim taken in another worktree of this clone is that worktree's to judge
#[test]
fn a_claim_another_working_copys_start_overtook_is_dropped_and_its_agent_told() {
    let tasks = json!([
        {"id": "T-1", "status": "in_progress", "started_by": "claude:b"},
        {"id": "T-2", "status": "todo"}
    ]);
    let claims = json!({"T-1": held("T-1", "claude:a", "main", 600)});
    for change in [plain(Command::Done), plain(Command::Release), block()] {
        let command = change.command();
        let mut a = project_in(&tasks, "claude:a", "main", &claims);
        let error = change_task_status(&mut a, &change, &tid("T-1"), None).unwrap_err();
        assert_eq!(error.code(), 4, "{command:?}");
        assert!(
            error.to_string().starts_with(
                "T-1 is in progress by claude:b, who started it in another working copy"
            ),
            "{command:?}: {error}"
        );
        assert!(records(&a, "claims").is_empty(), "{command:?}: dropped");
        assert_eq!(field(&a, "T-1", "status"), json!("in_progress"));
        assert_eq!(field(&a, "T-1", "started_by"), json!("claude:b"));
    }
    // A review's move into review isn't refused: a review covers its tasks whoever started them
    let mut reviewing = project_in(&tasks, "claude:a", "main", &claims);
    let review = StatusCommand::Review { note: None };
    super::super::move_task_status(&mut reviewing, &review, &tid("T-1"), None).unwrap();
    assert_eq!(field(&reviewing, "T-1", "status"), json!("in_review"));
    // Any change drops it, a heartbeat says why
    let mut a = project_in(&tasks, "claude:a", "main", &claims);
    change_task_status(&mut a, &plain(Command::Start), &tid("T-2"), None).unwrap();
    assert!(!records(&a, "claims").contains_key("T-1"));
    let mut beat = project_in(&tasks, "claude:a", "main", &claims);
    let error = crate::claims::renew_lease(&mut beat, &tid("T-1"), true).unwrap_err();
    assert!(
        error.to_string().contains("is in progress by claude:b"),
        "{error}"
    );
    // A person finishes it
    let mut ana = project_in(&tasks, "Ana", "main", &claims);
    change_task_status(&mut ana, &plain(Command::Done), &tid("T-1"), None).unwrap();
    assert_eq!(field(&ana, "T-1", "status"), json!("done"));
    // Taken in another worktree: kept
    let elsewhere = json!({"T-1": held("T-1", "claude:a", "feature", 600)});
    let mut here = project_in(&tasks, "claude:c", "main", &elsewhere);
    change_task_status(&mut here, &plain(Command::Start), &tid("T-2"), None).unwrap();
    assert!(records(&here, "claims").contains_key("T-1"));
}

/// The claim's own agent, or a task started by no one named: nothing overtook it
#[test]
fn a_claim_whose_task_its_own_agent_or_no_one_started_is_kept() {
    let claims = json!({"T-1": held("T-1", "claude:a", "main", 600)});
    for task in [
        json!({"id": "T-1", "status": "in_progress", "started_by": "claude:a"}),
        json!({"id": "T-1", "status": "in_progress"}),
        json!({"id": "T-1", "status": "in_progress", "started_by": ""}),
        json!({"id": "T-1", "status": "in_review", "started_by": "claude:b"}),
    ] {
        let tasks = json!([task, {"id": "T-2", "status": "todo"}]);
        let mut a = project_in(&tasks, "claude:a", "main", &claims);
        change_task_status(&mut a, &plain(Command::Start), &tid("T-2"), None).unwrap();
        assert!(records(&a, "claims").contains_key("T-1"), "{task}");
    }
    let tasks =
        json!([{"id": "T-1", "status": "in_progress", "started_by": "claude:a", "review": "none"}]);
    let mut a = project_in(&tasks, "claude:a", "main", &claims);
    change_task_status(&mut a, &plain(Command::Done), &tid("T-1"), None).unwrap();
    assert_eq!(field(&a, "T-1", "status"), json!("done"));
}

/// The latest note's text on `id`.
fn last_note(p: &Project, id: &str) -> Value {
    field(p, id, "notes")
        .as_array()
        .and_then(|notes| notes.last())
        .map_or(Value::Null, |note| note["text"].clone())
}

/// A claim informs, never refuses (ATM-1161, ADR-017 §4): each command another runs on alice's task goes through, the
/// takeover in its notes; the start moves the claim, the others end it as they would their own
#[test]
fn a_task_another_agent_holds_is_taken_over_by_every_command_that_changes_it() {
    let tasks = json!([{
        "id": "T-1", "status": "in_progress", "started_by": "alice",
        "started_at": "2026-05-01T07:00:00Z", "review": "none"
    }]);
    let claims = json!({"T-1": held("T-1", "alice", "main", 600)});
    let fail = StatusCommand::Fail {
        reason: Some("no".try_into().unwrap()),
    };
    for (change, status, claimed_by) in [
        (plain(Command::Start), "in_progress", Some("bob")),
        (plain(Command::Done), "done", None),
        (plain(Command::Release), "todo", None),
        (fail, "todo", None),
        (block(), "blocked", None),
    ] {
        let command = change.command();
        let mut bob = project_in(&tasks, "bob", "main", &claims);
        change_task_status(&mut bob, &change, &tid("T-1"), None)
            .unwrap_or_else(|e| panic!("{command:?}: {e}"));
        assert_eq!(field(&bob, "T-1", "status"), json!(status), "{command:?}");
        let holder = records(&bob, "claims")
            .get("T-1")
            .map(|c| c["agent"].clone());
        assert_eq!(holder, claimed_by.map(|by| json!(by)), "{command:?}");
        let notes = field(&bob, "T-1", "notes");
        assert!(
            notes.as_array().is_some_and(|n| n
                .iter()
                .any(|n| n["text"] == json!("Taken over from alice"))),
            "{command:?}: {notes}"
        );
    }
    // The start: bob's attempt starts, alice's is kept in the history
    let mut bob = project_in(&tasks, "bob", "main", &claims);
    change_task_status(&mut bob, &plain(Command::Start), &tid("T-1"), None).unwrap();
    assert_eq!(field(&bob, "T-1", "started_by"), json!("bob"));
    assert_eq!(field(&bob, "T-1", "attempts")[0]["by"], json!("alice"));
    assert_eq!(last_note(&bob, "T-1"), json!("Taken over from alice"));
}

#[test]
fn a_task_claimed_in_another_worktree_is_taken_over_there_though_it_is_to_do_here() {
    let tasks = json!([{"id": "T-1", "status": "todo"}]);
    let claims = json!({"T-1": held("T-1", "alice", "main", 600)});
    let mut bob = project_in(&tasks, "bob", "agent-2", &claims);
    let started = change_task_status(&mut bob, &plain(Command::Start), &tid("T-1"), None).unwrap();
    assert_eq!(
        started.claim.unwrap().agent(),
        Some(&atm_common::Actor::named("bob"))
    );
    assert_eq!(last_note(&bob, "T-1"), json!("Taken over from alice"));
}

/// Alice, coming back to the task bob took over, is told, and takes nothing back (ATM-900)
#[test]
fn the_agent_a_task_was_taken_from_is_told_at_its_next_command() {
    let tasks = json!([{"id": "T-1", "status": "in_progress", "started_by": "claude:alice", "review": "none"}]);
    let claims = json!({"T-1": held("T-1", "claude:alice", "main", 600)});
    let mut bob = project_in(&tasks, "claude:bob", "main", &claims);
    change_task_status(&mut bob, &plain(Command::Start), &tid("T-1"), None).unwrap();
    let mut alice = bob.with_actor(Some("claude:alice".into()));
    let error =
        change_task_status(&mut alice, &plain(Command::Done), &tid("T-1"), None).unwrap_err();
    assert_eq!(error.code(), 4, "{error}");
    assert_eq!(field(&alice, "T-1", "status"), json!("in_progress"));
    assert_eq!(
        records(&alice, "claims")["T-1"]["agent"],
        json!("claude:bob")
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

/// A lease run out never refuses (ATM-1161): its holder's next command takes the task back and goes on
#[test]
fn its_holder_coming_back_after_the_lease_ran_out_takes_it_back_and_goes_on() {
    let tasks = json!([{"id": "T-1", "status": "in_progress", "review": "none"}]);
    let claims = json!({"T-1": held("T-1", "alice", "main", -10)});
    for (change, status) in [
        (plain(Command::Done), "done"),
        (block(), "blocked"),
        (plain(Command::Release), "todo"),
    ] {
        let command = change.command();
        let mut alice = project_in(&tasks, "alice", "main", &claims);
        change_task_status(&mut alice, &change, &tid("T-1"), None)
            .unwrap_or_else(|e| panic!("{command:?}: {e}"));
        assert_eq!(field(&alice, "T-1", "status"), json!(status), "{command:?}");
    }
    // Not another's lapse: bob's done of alice's lapsed task is the state machine's to refuse, from to do
    let mut bob = project_in(&tasks, "bob", "main", &claims);
    assert!(change_task_status(&mut bob, &plain(Command::Done), &tid("T-1"), None).is_err());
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
