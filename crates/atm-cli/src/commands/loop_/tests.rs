//! `atm loop next` on a project in memory: the task it names or claims, its exit code when there is none, and the
//! selections it refuses together.

use serde_json::{Value, json};

use super::super::test_project::{
    AGENT, DRY, JSON, TEXT, claim, command, folder_with_records, nowhere, printed, stored_tasks,
};
use super::{LoopCommand, run};
use crate::commands::{Context, WorkingFolder};

fn next(f: &mut WorkingFolder, words: &[&str], ctx: Context) -> (u8, String) {
    let mut line = vec!["next"];
    line.extend_from_slice(words);
    let code = run(command::<LoopCommand>(&line), ctx, f).unwrap();
    (code, printed())
}

fn two() -> WorkingFolder<'static> {
    folder_with_records(
        json!([
            {"id": "T-1", "name": "One", "status": "todo", "type": "feature"},
            {"id": "T-2", "name": "Two", "status": "todo", "type": "bugfix"}
        ]),
        json!({}),
    )
}

#[test]
fn the_next_task_is_named_and_with_claim_started_and_claimed() {
    let mut f = two();
    assert_eq!(
        next(&mut f, &[], TEXT),
        (0, "Next: T-1 One (backlog, feature)\n".into())
    );
    assert_eq!(
        stored_tasks(f.project().unwrap())[0]["status"],
        json!("todo")
    );
    assert_eq!(
        next(&mut f, &["--claim"], TEXT),
        (0, "Claimed: T-1 One (backlog, feature)\n".into())
    );
    let stored = stored_tasks(f.project().unwrap());
    assert_eq!(stored[0]["status"], json!("in_progress"));
    assert_eq!(stored[0]["started_by"], json!(AGENT));
}

#[test]
fn a_type_or_the_tasks_named_choose_among_them() {
    let mut f = two();
    assert_eq!(
        next(&mut f, &["--type", "bugfix"], TEXT).1,
        "Next: T-2 Two (backlog, bugfix)\n"
    );
    assert_eq!(
        next(&mut f, &["--tasks", "T-2, T-1"], TEXT).1,
        "Next: T-2 Two (backlog, bugfix)\n"
    );
}

#[test]
fn with_no_task_available_it_says_why_and_ends_with_3() {
    let mut f = folder_with_records(
        json!([{"id": "T-1", "name": "One", "status": "done", "type": "feature"}]),
        json!({}),
    );
    let (code, out) = next(&mut f, &[], TEXT);
    assert_eq!(code, 3);
    assert!(
        out.starts_with("No task available: ") && out.ends_with(".\n"),
        "{out}"
    );
    let (code, out) = next(&mut f, &[], JSON);
    assert_eq!(code, 3);
    let answer: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(answer["task"], Value::Null);
    assert!(answer["reason"].is_string(), "{answer}");
}

#[test]
fn as_json_it_is_the_task_the_claim_and_whether_reviews_are_watched() {
    let mut f = two();
    let (code, out) = next(&mut f, &["--claim"], JSON);
    assert_eq!(code, 0);
    let answer: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(answer["task"]["id"], json!("T-1"));
    assert_eq!(answer["claim"]["agent"], json!(AGENT));
    let keys: Vec<&String> = answer.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["task", "claim", "reason", "watch"]);
}

/// Claims found expired are said on standard error; a status the project doesn't have is refused
#[test]
fn expired_claims_are_said_and_an_unknown_status_is_refused() {
    let mut f = folder_with_records(
        json!([
            {"id": "T-1", "name": "One", "status": "todo", "type": "feature"},
            {"id": "T-3", "status": "in_progress", "type": "feature", "started_by": "codex:b"}
        ]),
        json!({"claims": {"T-3": claim("T-3", "codex:b", "2026-01-01T00:00:00Z")}}),
    );
    run(command(&["next", "--claim"]), TEXT, &mut f).unwrap();
    assert_eq!(
        crate::output::printed().1,
        "atm: lease of T-3 by codex:b expired; it is available again\n"
    );
    assert!(
        run(
            command(&["next", "--claim", "--status", "nope"]),
            TEXT,
            &mut two()
        )
        .is_err()
    );
}

#[test]
fn two_selections_are_refused_and_a_dry_run_opens_no_project() {
    let refused = run(
        command(&["next", "--all", "--backlog", "--sprint", "S"]),
        TEXT,
        &mut nowhere(),
    );
    assert_eq!(
        refused.unwrap_err().to_string(),
        "--sprint and --all and --backlog can't both be given: they choose the tasks in different ways"
    );
    assert_eq!(
        next(&mut nowhere(), &[], DRY),
        (0, "[dry-run] would show the next task\n".into())
    );
    assert_eq!(
        next(&mut nowhere(), &["--claim"], DRY),
        (0, "[dry-run] would claim the next task\n".into())
    );
}
