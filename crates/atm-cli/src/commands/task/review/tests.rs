//! `atm task review` on a project in memory: each decision, the reason two of them need, and that a refusal or a dry
//! run writes nothing.

use serde_json::{Value, json};

use super::super::super::test_project::{
    DRY, JSON, TEXT, command, folder_with_records, nowhere, printed, stored_tasks,
};
use super::super::{TaskCommand, run};
use crate::commands::{Context, WorkingFolder};

fn task(f: &mut WorkingFolder, words: &[&str], ctx: Context) -> atm_common::Result<String> {
    run(command::<TaskCommand>(words), ctx, f)?;
    Ok(printed())
}

fn in_review() -> WorkingFolder<'static> {
    folder_with_records(
        json!([
            {"id": "T-1", "name": "One", "status": "in_review", "type": "feature", "started_by": "codex:b"},
            {"id": "T-2", "name": "Two", "status": "todo", "type": "feature"}
        ]),
        json!({}),
    )
}

fn first(f: &mut WorkingFolder) -> Value {
    stored_tasks(f.project().unwrap())[0].clone()
}

#[test]
fn each_decision_is_recorded_and_said_and_the_task_stays_in_review() {
    for (words, ctx) in [
        (vec!["review", "approve", "T-1", "--note", "fine"], TEXT),
        (
            vec!["review", "request-changes", "T-1", "--reason", "rename it"],
            TEXT,
        ),
        (
            vec!["review", "reject", "T-1", "--reason", "not needed"],
            TEXT,
        ),
    ] {
        let mut f = in_review();
        let out = task(&mut f, &words, ctx).unwrap();
        assert!(out.starts_with("T-1: in_review -> "), "{words:?}: {out}");
        assert_ne!(
            first(&mut f),
            json!(
                in_review()
                    .project()
                    .unwrap()
                    .store()
                    .get_task(&atm_common::TaskId::parse("T-1").unwrap())
                    .unwrap()
                    .unwrap()
            ),
            "{words:?} recorded"
        );
    }
    let mut f = in_review();
    let approved: Value =
        serde_json::from_str(&task(&mut f, &["review", "approve", "T-1"], JSON).unwrap()).unwrap();
    assert_eq!(approved["id"], json!("T-1"));
    assert!(approved.get("claim").is_some(), "{approved}");
}

#[test]
fn asking_for_changes_or_rejecting_needs_a_reason_before_the_project_is_opened() {
    for decision in ["request-changes", "reject"] {
        assert_eq!(
            task(&mut nowhere(), &["review", decision, "T-1"], TEXT)
                .unwrap_err()
                .to_string(),
            "Missing option '--reason'."
        );
    }
}

#[test]
fn a_task_not_in_review_or_unknown_is_refused_and_a_dry_run_writes_nothing() {
    let mut f = in_review();
    assert!(task(&mut f, &["review", "approve", "T-2"], TEXT).is_err());
    assert!(task(&mut f, &["review", "approve", "T-9"], DRY).is_err());
    assert_eq!(printed(), "");
    let before = first(&mut f);
    let out = task(&mut f, &["review", "approve", "T-1"], DRY).unwrap();
    assert!(
        out.starts_with("[dry-run] would ") && out.ends_with(" T-1\n"),
        "{out}"
    );
    assert_eq!(first(&mut f), before);
}
