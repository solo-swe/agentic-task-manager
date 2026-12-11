//! A task waiting in one worktree, decided in another (T-204): the decision applies to this copy as it would there,
//! and the worktree it waits in applies it on its next change.

use atm_common::{CoordinationRecord, Vocabulary};
use serde_json::{Map, Value, json};

use super::super::test_support::{field, project_with, records, sid, tid};
use super::super::{change_task_status, next_task_for};
use super::{adopt_waiting, decided};
use crate::loop_rules::Selection;
use crate::state::{Command, SkipResolution, StatusCommand};

/// The records with T-1 waiting in `worktree` as `status`, on the user with a question
fn waiting_in(worktree: &str, status: &str) -> Map<String, Value> {
    json!({"waiting": {"T-1": {
        "task": "T-1", "status": status, "worktree": worktree, "waiting_on": "user", "questions": ["Which?"],
        "review_state": ""
    }}})
    .as_object()
    .unwrap()
    .clone()
}

/// T-1 here, `status` in this copy, after `command` adopts what `store` says of it; and the worktree it waits in, if
/// it was adopted (null for a wait recorded outside git)
fn adopted(store: &Map<String, Value>, status: &str, command: Command) -> (Value, Option<Value>) {
    let mut task: atm_common::Task =
        serde_json::from_value(json!({"id": "T-1", "status": status})).unwrap();
    let vocab = Vocabulary::of_stored(&json!({})).unwrap();
    let store: CoordinationRecord = serde_json::from_value(Value::Object(store.clone())).unwrap();
    let waits_in = adopt_waiting(
        &mut task,
        &vocab,
        &store,
        Some(&atm_common::WorktreePath::parse("/wt/here").unwrap()),
        command,
    );
    (json!(task), waits_in.map(|copy| json!(copy.worktree)))
}

#[test]
fn a_decision_on_a_task_waiting_elsewhere_gives_this_copy_its_waiting_state() {
    let (task, waits_in) = adopted(
        &waiting_in("/wt/other", "blocked"),
        "todo",
        Command::Unblock,
    );
    assert_eq!(waits_in, Some(json!("/wt/other")));
    // Its status, whom it waits on and its questions; an empty field isn't copied
    assert_eq!(
        task,
        json!({"id": "T-1", "status": "blocked", "waiting_on": "user", "questions": ["Which?"]})
    );
}

#[test]
fn each_decision_applies_to_the_kinds_it_decides() {
    for (command, status) in [
        (Command::Unblock, "blocked"),
        (Command::Skip, "blocked"),
        (Command::Skip, "in_review"),
        (Command::Done, "in_review"),
        (Command::Drop, "in_review"),
    ] {
        let (_, waits_in) = adopted(&waiting_in("/wt/other", status), "todo", command);
        assert_eq!(waits_in, Some(json!("/wt/other")), "{command:?} {status}");
    }
    // Not what it waits as there, or a command that decides nothing
    for (command, status) in [
        (Command::Unblock, "in_review"),
        (Command::Done, "blocked"),
        (Command::Start, "blocked"),
        (Command::Release, "blocked"),
    ] {
        let (task, waits_in) = adopted(&waiting_in("/wt/other", status), "todo", command);
        assert_eq!(
            (task["status"].clone(), waits_in),
            (json!("todo"), None),
            "{command:?} {status}"
        );
    }
}

#[test]
fn a_task_waiting_here_or_waiting_nowhere_is_decided_here_as_usual() {
    // It waits in this worktree
    assert_eq!(
        adopted(&waiting_in("/wt/here", "blocked"), "todo", Command::Unblock).1,
        None
    );
    // Blocked here too
    assert_eq!(
        adopted(
            &waiting_in("/wt/other", "blocked"),
            "blocked",
            Command::Unblock
        )
        .1,
        None
    );
    // No record of it waiting
    assert_eq!(adopted(&Map::new(), "todo", Command::Unblock).1, None);
}

#[test]
fn a_task_blocked_in_another_worktree_is_answered_here_and_the_answer_kept_for_it() {
    let mut p = project_with(
        &json!([{"id": "T-1", "status": "todo"}]),
        &json!([]),
        &json!({}),
        &Value::Object(waiting_in("/wt/other", "blocked")),
        "hakan",
        "here",
    );
    let answer = StatusCommand::Unblock {
        answers: vec!["This one".try_into().unwrap()],
        handoff: None,
    };
    let changed = change_task_status(&mut p, &answer, &tid("T-1"), None).unwrap();
    assert_eq!(changed.previous, Some(sid("blocked")));
    assert_eq!(changed.task.status(), Some(&sid("todo")));
    assert!(records(&p, "waiting").is_empty());
    let resolved = &records(&p, "resolved")["T-1"];
    assert_eq!(
        (
            &resolved["command"],
            &resolved["answers"],
            &resolved["worktree"]
        ),
        (&json!("unblock"), &json!(["This one"]), &json!("/wt/other"))
    );
}

/// A decision kept for this worktree is the command it records: its answers and reason as kept, a skip as won't do;
/// a block, or a decision that isn't approved kept without a reason, is none
#[test]
fn a_decision_kept_for_this_worktree_is_the_command_it_records() {
    let record = |reason: Value| -> atm_common::coordination::Resolution {
        serde_json::from_value(json!({
            "task": "T-1", "command": "x", "answers": ["Yes"], "reason": reason, "worktree": "/wt/main"
        }))
        .unwrap()
    };
    let why = record(json!("why"));
    let unexplained = record(Value::Null);
    let note = |text: &str| Some(text.try_into().unwrap());
    assert_eq!(
        decided(Command::Unblock, &why),
        Some(StatusCommand::Unblock {
            answers: vec!["Yes".try_into().unwrap()],
            handoff: None,
        })
    );
    assert_eq!(
        decided(Command::Skip, &why),
        Some(StatusCommand::Skip {
            resolution: SkipResolution::WontDo,
            reason: note("why"),
        })
    );
    assert_eq!(
        decided(Command::Reject, &why),
        Some(StatusCommand::Reject {
            reason: "why".try_into().unwrap()
        })
    );
    assert_eq!(
        decided(Command::Approve, &unexplained),
        Some(StatusCommand::Approve { note: None })
    );
    for refused in [Command::Reject, Command::RequestChanges] {
        assert_eq!(decided(refused, &unexplained), None, "{refused:?}");
    }
    assert_eq!(decided(Command::Block, &why), None);
    // Every other command is recorded as itself, with the reason kept where it takes one
    let reason = note("why");
    for (command, expected) in [
        (Command::Start, StatusCommand::Start),
        (Command::Review, StatusCommand::Review { note: None }),
        (
            Command::Done,
            StatusCommand::Done {
                note: None,
                commit: None,
            },
        ),
        (
            Command::Fail,
            StatusCommand::Fail {
                reason: reason.clone(),
            },
        ),
        (Command::Release, StatusCommand::Release { handoff: None }),
        (Command::Drop, StatusCommand::Drop { handoff: None }),
        (Command::Reopen, StatusCommand::Reopen { reason }),
    ] {
        assert_eq!(decided(command, &why), Some(expected), "{command:?}");
    }
}

#[test]
fn the_worktree_a_task_waits_in_applies_the_decision_made_elsewhere_on_its_next_change() {
    let decided = |command: &str| {
        json!({"resolved": {"T-1": {
            "task": "T-1", "command": command, "answers": ["This one"], "reason": null, "by": "hakan",
            "at": "2026-04-30T00:00:00Z", "worktree": "/wt/main"
        }}})
    };
    let blocked =
        json!([{"id": "T-1", "status": "blocked", "waiting_on": "user", "questions": ["Which?"]}]);
    let mut p = project_with(
        &blocked,
        &json!([]),
        &json!({}),
        &decided("unblock"),
        "claude:a",
        "main",
    );
    let next = next_task_for(&mut p, &Selection::default(), false, false, None).unwrap();
    assert_eq!(
        next.task.unwrap().id(),
        Some(&tid("T-1")),
        "to do again, the loop's next"
    );
    assert_eq!(field(&p, "T-1", "status"), json!("todo"));
    assert!(records(&p, "resolved").is_empty());
    // A decision for another worktree, one atm doesn't know, or one that no longer applies: left, or dropped
    for (records_given, status) in [
        (
            json!({"resolved": {"T-1": {"command": "unblock", "worktree": "/wt/other"}}}),
            "blocked",
        ),
        (decided("frobnicate"), "blocked"),
        (decided("approve"), "blocked"),
    ] {
        let mut p = project_with(
            &blocked,
            &json!([]),
            &json!({}),
            &records_given,
            "claude:a",
            "main",
        );
        next_task_for(&mut p, &Selection::default(), false, false, None).unwrap();
        assert_eq!(field(&p, "T-1", "status"), json!(status), "{records_given}");
    }
    // A task no longer here: the decision is dropped
    let mut gone = project_with(
        &json!([]),
        &json!([]),
        &json!({}),
        &decided("unblock"),
        "claude:a",
        "main",
    );
    next_task_for(&mut gone, &Selection::default(), false, false, None).unwrap();
    assert!(records(&gone, "resolved").is_empty());
}
