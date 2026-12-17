//! `atm task state` on a project in memory: the command each state names, the options it takes and needs, what a
//! change prints, and that a refusal or a dry run writes nothing.

use serde_json::{Value, json};

use super::super::super::test_project::{
    AGENT, DRY, JSON, TEXT, claim, command, folder, folder_with_records, nowhere, printed,
    printed_err, stored_tasks,
};
use super::super::{TaskCommand, run};
use crate::commands::{Context, WorkingFolder};

fn task(f: &mut WorkingFolder, words: &[&str], ctx: Context) -> atm_common::Result<String> {
    run(command::<TaskCommand>(words), ctx, f)?;
    Ok(printed())
}

fn refusal(f: &mut WorkingFolder, words: &[&str]) -> String {
    let refused = task(f, words, TEXT).unwrap_err().to_string();
    assert_eq!(printed(), "", "{words:?} printed nothing");
    refused
}

fn two(first: &str) -> WorkingFolder<'static> {
    folder_with_records(
        json!([
            {"id": "T-1", "name": "One", "status": first, "type": "feature"},
            {"id": "T-2", "name": "Two", "status": "todo", "type": "feature", "dependencies": ["T-1"]}
        ]),
        json!({}),
    )
}

fn mine(id: &str) -> Value {
    json!({ "claims": { id: claim(id, AGENT, "2026-01-02T05:00:00Z") } })
}

fn working(status: &str) -> WorkingFolder<'static> {
    folder_with_records(
        json!([
            // Reviewed by no one (ATM-1097: the default is async), so the agent's done is done
            {"id": "T-1", "name": "One", "status": status, "type": "feature", "started_by": AGENT, "review": "none"},
            {"id": "T-2", "name": "Two", "status": "todo", "type": "feature", "dependencies": ["T-1"]}
        ]),
        mine("T-1"),
    )
}

fn status_of(f: &mut WorkingFolder, n: usize) -> Value {
    stored_tasks(f.project().unwrap())[n]["status"].clone()
}

#[test]
fn starting_a_task_says_so_and_shows_it_in_full() {
    let mut f = two("todo");
    let out = task(&mut f, &["state", "T-1", "in_progress"], TEXT).unwrap();
    assert!(
        out.starts_with(
            "T-1: todo -> in_progress\nT-1  One\n  in_progress · backlog · feature · P2"
        ),
        "{out}"
    );
    assert_eq!(status_of(&mut f, 0), json!("in_progress"));
}

#[test]
fn a_claim_found_expired_is_said_on_standard_error() {
    let mut f = folder_with_records(
        json!([
            {"id": "T-1", "status": "todo", "type": "feature"},
            {"id": "T-3", "status": "in_progress", "type": "feature", "started_by": "codex:b"}
        ]),
        json!({"claims": {"T-3": claim("T-3", "codex:b", "2026-01-01T00:00:00Z")}}),
    );
    run(command(&["state", "T-1", "in_progress"]), TEXT, &mut f).unwrap();
    assert_eq!(
        printed_err(),
        "atm: lease of T-3 by codex:b expired; it is available again\n"
    );
}

#[test]
fn finishing_a_task_says_what_is_ready_now_and_as_json_the_claim_and_what_it_unblocked() {
    let mut text = working("in_progress");
    let out = task(
        &mut text,
        &["state", "T-1", "done", "--commit", "abc1234"],
        TEXT,
    )
    .unwrap();
    assert!(out.starts_with("T-1: in_progress -> done\n"), "{out}");
    assert!(out.contains("Now ready: T-2\n"), "{out}");
    let mut json_ = working("in_progress");
    let done: Value =
        serde_json::from_str(&task(&mut json_, &["state", "T-1", "done"], JSON).unwrap()).unwrap();
    assert_eq!(done["status"], json!("done"));
    assert_eq!(done["unblocked"], json!(["T-2"]));
    assert!(done.get("claim").is_some(), "{done}");
}

#[test]
fn back_to_to_do_is_the_command_for_where_the_task_is() {
    let mut f = working("in_progress");
    assert!(
        task(
            &mut f,
            &["state", "T-1", "todo", "--reason", "tests fail"],
            TEXT
        )
        .unwrap()
        .starts_with("T-1: in_progress -> todo\n")
    );
    let mut blocked = folder_with_records(
        json!([{"id": "T-1", "status": "blocked", "type": "feature", "waiting_on": "user"}]),
        json!({}),
    );
    // From blocked, back to to do takes no reason
    assert!(
        refusal(&mut blocked, &["state", "T-1", "todo", "--reason", "x"])
            .starts_with("--reason: not for todo (")
    );
}

/// Back to to do with nothing said hands a task in progress back; a blocked one takes its answers; a finished one is
/// reopened, said to be stranded when its sprint is closed
#[test]
fn back_to_to_do_releases_unblocks_or_reopens() {
    let mut f = working("in_progress");
    let out = task(&mut f, &["state", "T-1", "todo"], TEXT).unwrap();
    assert!(out.starts_with("T-1: in_progress -> todo\n"), "{out}");
    let mut blocked = folder_with_records(
        json!([{"id": "T-1", "status": "blocked", "type": "feature", "waiting_on": "user",
                "questions": ["Which one?"]}]),
        json!({}),
    );
    task(
        &mut blocked,
        &["state", "T-1", "todo", "--answer", "The first"],
        TEXT,
    )
    .unwrap();
    assert_eq!(status_of(&mut blocked, 0), json!("todo"));
    let mut closed = folder(
        json!([{"id": "T-1", "status": "done", "type": "feature", "sprint": "Old"}]),
        json!([]),
        json!({"sprints": [{"id": "Old", "state": "closed"}]}),
    );
    assert_eq!(
        task(
            &mut closed,
            &["state", "T-1", "todo", "--reason", "broke"],
            TEXT
        )
        .unwrap(),
        "T-1: done -> todo\n  T-1 is now open in the closed sprint 'Old', where the loop won't take it: atm sprint \
         move T-1 --to backlog (or --to active)\n"
    );
}

/// Once a day, finishing a task says when the task file is worth archiving
#[test]
fn finishing_a_task_says_when_to_archive() {
    let mut f = folder(
        json!([
            {"id": "T-0", "status": "done", "type": "feature", "completed_at": "2026-01-01T00:00:00Z"},
            {"id": "T-1", "status": "in_progress", "type": "feature"}
        ]),
        json!([]),
        json!({"archive": {"threshold_tasks": 0, "keep_days": 0}, "review": "none"}),
    );
    let out = task(&mut f, &["state", "T-1", "done"], TEXT).unwrap();
    assert!(out.starts_with("T-1: in_progress -> done\n"), "{out}");
    assert!(out.contains("atm db archive"), "{out}");
}

/// Each command is made of the options it takes; the decisions are `task review`'s, made here alike
#[test]
fn each_command_is_made_of_its_options() {
    use super::{Command, StatusCommand};
    let args = |words: &[&str]| {
        let TaskCommand::State(args) =
            command::<TaskCommand>(&[&["state", "T-1", "todo"], words].concat())
        else {
            panic!("a state command")
        };
        args
    };
    let made = |command: Command, words: &[&str]| {
        super::status_command(command, &args(words), None).unwrap()
    };
    assert!(matches!(
        made(Command::Review, &["--note", "n"]),
        StatusCommand::Review { note: Some(_) }
    ));
    assert!(matches!(
        made(Command::Release, &[]),
        StatusCommand::Release { handoff: None }
    ));
    assert!(matches!(
        made(Command::Drop, &[]),
        StatusCommand::Drop { handoff: None }
    ));
    assert!(matches!(
        made(Command::Reopen, &["--reason", "r"]),
        StatusCommand::Reopen { reason: Some(_) }
    ));
    assert!(matches!(
        made(Command::Approve, &[]),
        StatusCommand::Approve { .. }
    ));
    assert!(matches!(
        made(Command::Reject, &["--reason", "r"]),
        StatusCommand::Reject { .. }
    ));
    let StatusCommand::Unblock { answers, .. } =
        made(Command::Unblock, &["--answer", "a", "--answer", "b"])
    else {
        panic!("an unblock")
    };
    assert_eq!(answers.len(), 2);
    let long = "x".repeat(atm_common::task::MAX_NOTE + 1);
    assert!(super::status_command(Command::Unblock, &args(&["--answer", &long]), None).is_err());
    for (command, options) in [
        (Command::Review, &["note"][..]),
        (Command::Approve, &["note"]),
        (Command::Release, &["note"]),
        (Command::Drop, &[]),
    ] {
        assert_eq!(super::takes(command), options, "{command:?}");
    }
}

#[test]
fn an_unknown_state_is_refused_before_the_project_is_opened() {
    assert_eq!(
        refusal(&mut nowhere(), &["state", "T-1", "finished"]),
        "unknown state 'finished'. Use: blocked, done, in_progress, in_review, skipped, todo"
    );
}

#[test]
fn an_option_the_command_doesnt_take_or_one_it_needs_missing_is_refused() {
    let mut f = two("todo");
    let extra = refusal(
        &mut f,
        &[
            "state",
            "T-1",
            "in_progress",
            "--reason",
            "x",
            "--note",
            "y",
        ],
    );
    assert!(
        extra.starts_with("--note, --reason: not for in_progress ("),
        "{extra}"
    );
    assert!(extra.ends_with(") from where T-1 is"), "{extra}");
    let blocked = refusal(&mut f, &["state", "T-1", "blocked"]);
    assert!(
        blocked.starts_with("blocked (") && blocked.ends_with(") needs --on"),
        "{blocked}"
    );
    let skipped = refusal(&mut f, &["state", "T-1", "skipped"]);
    assert!(skipped.ends_with(") needs --reason"), "{skipped}");
    assert_eq!(status_of(&mut f, 0), json!("todo"));
}

/// CR-295: an option's value is checked as the command is made, before the task is looked at, and so in a dry run
/// too; each refusal a usage error
#[test]
fn an_options_value_is_refused_before_the_tasks_state_and_in_a_dry_run() {
    let long = "x".repeat(atm_common::task::MAX_NOTE + 1);
    for (words, message) in [
        (
            vec!["state", "T-1", "blocked", "--on", "user", "--reason", ""],
            "say what it waits for: --question (repeatable) or --reason".to_string(),
        ),
        (
            vec![
                "state",
                "T-1",
                "skipped",
                "--reason",
                "r",
                "--resolution",
                "done",
            ],
            "--resolution must be one of wont_do, obsolete, duplicate".to_string(),
        ),
        (
            vec![
                "state",
                "T-1",
                "skipped",
                "--reason",
                "r",
                "--duplicate-of",
                "T-2",
            ],
            "--duplicate-of goes with --resolution duplicate".to_string(),
        ),
        (
            vec![
                "state",
                "T-1",
                "blocked",
                "--on",
                "user",
                "--question",
                &long,
            ],
            format!(
                "a note is at most {} characters",
                atm_common::task::MAX_NOTE
            ),
        ),
    ] {
        // T-1 is done: neither blocked nor skipped is a way out of it, yet the option is the refusal
        let mut f = two("done");
        let error = task(&mut f, &words, TEXT).unwrap_err();
        assert_eq!(error.code(), 2, "{words:?}");
        assert!(error.to_string().starts_with(&message), "{error}");
        let dry = task(&mut f, &words, DRY).unwrap_err();
        assert!(dry.to_string().starts_with(&message), "{dry}");
        assert_eq!(status_of(&mut f, 0), json!("done"));
    }
}

#[test]
fn a_skip_as_a_duplicate_names_the_task_it_duplicates_which_must_be_one() {
    let mut f = two("todo");
    assert!(
        refusal(
            &mut f,
            &[
                "state",
                "T-1",
                "skipped",
                "--reason",
                "dup",
                "--resolution",
                "duplicate",
                "--duplicate-of",
                "T-9"
            ]
        )
        .contains("T-9")
    );
    task(
        &mut f,
        &[
            "state",
            "T-2",
            "skipped",
            "--reason",
            "dup",
            "--resolution",
            "duplicate",
            "--duplicate-of",
            "T-1",
        ],
        TEXT,
    )
    .unwrap();
    let stored = stored_tasks(f.project().unwrap());
    assert_eq!(stored[1]["status"], json!("skipped"));
    assert_eq!(stored[1]["duplicate_of"], json!("T-1"));
}

#[test]
fn a_dry_run_names_the_command_and_writes_nothing() {
    let mut f = two("todo");
    let out = task(&mut f, &["state", "T-1", "in_progress"], DRY).unwrap();
    assert!(
        out.starts_with("[dry-run] would ") && out.ends_with(" T-1\n"),
        "{out}"
    );
    assert_eq!(status_of(&mut f, 0), json!("todo"));
    // Back to to do reads the task first, so a dry run refuses an unknown one
    assert!(task(&mut f, &["state", "T-9", "todo"], DRY).is_err());
}
