//! `atm task comment` and `atm task resolve` on a project in memory: what they read beyond atm-lib (a body's file),
//! what they print, and that a refusal or a dry run writes nothing.

use atm_common::test_dir::TestDir;
use serde_json::{Value, json};

use super::super::super::test_project::{
    AGENT, DRY, JSON, TEXT, command, folder, folder_in, printed, stored_tasks,
};
use super::super::{TaskCommand, run};
use crate::commands::{Context, WorkingFolder};

fn task(f: &mut WorkingFolder, words: &[&str], ctx: Context) -> atm_common::Result<String> {
    run(command::<TaskCommand>(words), ctx, f)?;
    Ok(printed())
}

fn todo() -> WorkingFolder<'static> {
    folder(
        json!([{"id": "T-1", "status": "todo"}]),
        json!([]),
        json!({}),
    )
}

fn comments(f: &mut WorkingFolder) -> Value {
    stored_tasks(f.project().unwrap())[0]["comments"].clone()
}

#[test]
fn a_thread_is_started_replied_to_and_resolved_and_each_said() {
    let mut f = todo();
    assert_eq!(
        task(
            &mut f,
            &["comment", "T-1", "--body", "Which?", "--issue"],
            TEXT
        )
        .unwrap(),
        "T-1: c1 written, an open issue\n"
    );
    assert_eq!(
        task(
            &mut f,
            &["comment", "T-1", "--body", "This", "--reply-to", "c1"],
            TEXT
        )
        .unwrap(),
        "T-1: c2 written, an open issue\n"
    );
    assert_eq!(
        task(&mut f, &["resolve", "T-1", "c1"], TEXT).unwrap(),
        "T-1: c1 resolved\n"
    );
    assert_eq!(
        task(&mut f, &["comment", "T-1", "--body", "Just saying"], TEXT).unwrap(),
        "T-1: c4 written\n"
    );
    let stored = comments(&mut f);
    assert_eq!(stored[0]["by"], json!(AGENT));
    assert_eq!(stored[0]["issue"], json!(true));
    assert_eq!(stored[2]["resolved"], json!(true));
}

#[test]
fn with_json_the_thread_is_printed_as_it_is_now() {
    let mut f = todo();
    let started = task(&mut f, &["comment", "T-1", "--body", "Q", "--issue"], JSON).unwrap();
    let started: Value = serde_json::from_str(&started).unwrap();
    assert_eq!(
        (&started["id"], &started["open"], &started["waiting_on"]),
        (&json!("c1"), &json!(true), &json!("requester"))
    );
    let unticked = task(
        &mut f,
        &[
            "comment",
            "T-1",
            "--body",
            "never mind",
            "--reply-to",
            "c1",
            "--no-issue",
        ],
        JSON,
    )
    .unwrap();
    let unticked: Value = serde_json::from_str(&unticked).unwrap();
    assert_eq!(unticked["issue"], json!(false));
    assert_eq!(unticked["comments"].as_array().map(Vec::len), Some(2));
    task(&mut f, &["comment", "T-1", "--body", "Q2", "--issue"], TEXT).unwrap();
    let resolved = task(&mut f, &["resolve", "T-1", "c3"], JSON).unwrap();
    let resolved: Value = serde_json::from_str(&resolved).unwrap();
    assert_eq!(
        (&resolved["open"], &resolved["resolved_by"]),
        (&json!(false), &json!(AGENT))
    );
}

#[test]
fn the_body_comes_from_a_file_too() {
    let dir = TestDir::new();
    dir.with_file("comment.md", "From a *file*\n");
    let mut f = folder_in(&dir, json!([{"id": "T-1", "status": "todo"}]));
    task(
        &mut f,
        &["comment", "T-1", "--body-file", "comment.md"],
        TEXT,
    )
    .unwrap();
    assert_eq!(comments(&mut f)[0]["text"], json!("From a *file*\n"));
}

#[test]
fn a_dry_run_and_refusals_write_nothing() {
    let mut f = todo();
    assert_eq!(
        task(&mut f, &["comment", "T-1", "--body", "x"], DRY).unwrap(),
        "[dry-run] would start a thread on T-1\n"
    );
    assert_eq!(
        task(
            &mut f,
            &["comment", "T-1", "--body", "x", "--reply-to", "c1"],
            DRY
        )
        .unwrap(),
        "[dry-run] would reply to c1 on T-1\n"
    );
    assert_eq!(
        task(&mut f, &["resolve", "T-1", "c1"], DRY).unwrap(),
        "[dry-run] would resolve c1 on T-1\n"
    );
    for refused in [
        vec!["comment", "T-1"],
        vec!["comment", "T-1", "--body", "  "],
        vec!["comment", "T-9", "--body", "x"],
        vec!["comment", "T-1", "--body", "x", "--reply-to", "c1"],
        vec!["resolve", "T-1", "c1"],
        vec!["resolve", "T-9", "c1"],
    ] {
        assert!(task(&mut f, &refused, TEXT).is_err(), "{refused:?}");
    }
    let long = "x".repeat(20_001);
    assert!(task(&mut f, &["comment", "T-1", "--body", &long], TEXT).is_err());
    assert_eq!(printed(), "");
    assert_eq!(comments(&mut f), Value::Null);
}

/// An agent never resolves another's issue
#[test]
fn another_agents_issue_is_not_an_agents_to_resolve() {
    let mut f = todo();
    task(&mut f, &["comment", "T-1", "--body", "Q", "--issue"], TEXT).unwrap();
    let refused = task(
        &mut f,
        &["resolve", "T-1", "c1", "--agent", "codex:b"],
        TEXT,
    )
    .unwrap_err()
    .to_string();
    assert_eq!(
        refused,
        format!("only whoever started c1 ({AGENT}) or a person resolves it")
    );
    assert!(task(&mut f, &["resolve", "T-1", "c1", "--agent", "Hakan"], TEXT).is_ok());
}
