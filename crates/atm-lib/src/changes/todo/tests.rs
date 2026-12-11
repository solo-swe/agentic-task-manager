//! What `atm task state <id> todo` runs, by where the task is: here, claimed or waiting in another worktree, or
//! archived.

use serde_json::json;

use super::super::test_support::{NOW, held, project, project_in, project_with, tid};
use crate::project::Project;
use crate::state::Command;

/// What `atm task state <id> todo` runs on task `id`, failing it with `failing`
fn todo_command(p: &Project, id: &str, failing: bool) -> atm_common::Result<Command> {
    super::todo_command(p, &tid(id), failing)
}

#[test]
fn back_to_todo_is_decided_by_the_kind_the_task_is_in() {
    let p = project(
        &json!([
            {"id": "T-1", "status": "in_progress"},
            {"id": "T-2", "status": "blocked"},
            {"id": "T-3", "status": "done"},
            {"id": "T-4", "status": "in_review"},
            {"id": "T-5", "status": "skipped"},
            {"id": "T-6", "status": "todo"}
        ]),
        "alice",
    );
    assert_eq!(todo_command(&p, "T-1", false).unwrap(), Command::Release);
    assert_eq!(todo_command(&p, "T-1", true).unwrap(), Command::Fail);
    assert_eq!(todo_command(&p, "T-2", false).unwrap(), Command::Unblock);
    assert_eq!(todo_command(&p, "T-3", false).unwrap(), Command::Reopen);
    assert_eq!(todo_command(&p, "T-4", false).unwrap(), Command::Drop);
    assert_eq!(todo_command(&p, "T-5", false).unwrap(), Command::Reopen);
    assert_eq!(
        todo_command(&p, "T-6", false).unwrap_err().to_string(),
        "T-6 is already todo"
    );
}

#[test]
fn an_unknown_task_is_refused_and_an_archived_one_is_reopened() {
    let p = project_with(
        &json!([]),
        &json!([{"id": "T-0", "name": "old", "status": "done"}]),
        &json!({}),
        &json!({}),
        "alice",
        "main",
    );
    assert_eq!(
        todo_command(&p, "T-9", false).unwrap_err().to_string(),
        "no task T-9"
    );
    assert_eq!(todo_command(&p, "T-0", false).unwrap(), Command::Reopen);
}

#[test]
fn a_task_to_do_here_but_claimed_in_another_worktree_is_released_or_failed_there() {
    let tasks = json!([{"id": "T-1", "status": "todo"}]);
    let claimed = json!({"T-1": held("T-1", "alice", "main", 600)});
    let p = project_in(&tasks, "bob", "agent-2", &claimed);
    assert_eq!(todo_command(&p, "T-1", false).unwrap(), Command::Release);
    assert_eq!(todo_command(&p, "T-1", true).unwrap(), Command::Fail);
    // An expired claim held nothing: it is to do
    let expired = json!({"T-1": held("T-1", "alice", "main", -10)});
    let p = project_in(&tasks, "bob", "agent-2", &expired);
    assert!(todo_command(&p, "T-1", false).is_err());
}

#[test]
fn a_task_to_do_here_but_waiting_in_another_worktree_is_decided_as_it_is_there() {
    let waiting = |worktree: &str, status: &str| json!({"waiting": {"T-1": {"task": "T-1", "status": status, "worktree": worktree, "at": NOW}}});
    let tasks = json!([{"id": "T-1", "status": "todo"}]);
    let in_other = |status: &str| {
        project_with(
            &tasks,
            &json!([]),
            &json!({}),
            &waiting("/wt/main", status),
            "bob",
            "agent-2",
        )
    };
    assert_eq!(
        todo_command(&in_other("blocked"), "T-1", false).unwrap(),
        Command::Unblock
    );
    assert_eq!(
        todo_command(&in_other("in_review"), "T-1", false).unwrap(),
        Command::Drop
    );
    // Its record from this worktree: to do here is what it is
    let here = project_with(
        &tasks,
        &json!([]),
        &json!({}),
        &waiting("/wt/agent-2", "blocked"),
        "bob",
        "agent-2",
    );
    assert!(todo_command(&here, "T-1", false).is_err());
}

#[test]
fn a_project_with_its_own_statuses_is_read_by_their_kinds() {
    let meta = json!({"statuses": [
        {"id": "open", "label": "Open", "kind": "todo"},
        {"id": "doing", "label": "Doing", "kind": "active"},
        {"id": "waiting", "label": "Waiting", "kind": "blocked"},
        {"id": "closed", "label": "Closed", "kind": "done"}
    ]});
    let tasks = json!([{"id": "T-1", "status": "doing"}, {"id": "T-2", "status": "open"}]);
    let records =
        json!({"waiting": {"T-2": {"task": "T-2", "status": "waiting", "worktree": "/wt/main"}}});
    let p = project_with(&tasks, &json!([]), &meta, &records, "bob", "agent-2");
    assert_eq!(todo_command(&p, "T-1", false).unwrap(), Command::Release);
    assert_eq!(todo_command(&p, "T-2", false).unwrap(), Command::Unblock);
}
