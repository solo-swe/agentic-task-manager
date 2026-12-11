//! `atm task edit` on a project in memory: what it says changed, the options it refuses together, and that a refusal
//! or a dry run writes nothing.

use atm_common::test_dir::TestDir;
use serde_json::{Value, json};

use super::super::super::test_project::{
    DRY, JSON, TEXT, command, folder, folder_in, nowhere, printed, stored_tasks,
};
use super::super::{TaskCommand, run};
use crate::commands::{Context, WorkingFolder};

fn task(f: &mut WorkingFolder, words: &[&str], ctx: Context) -> atm_common::Result<String> {
    run(command::<TaskCommand>(words), ctx, f)?;
    Ok(printed())
}

fn two() -> WorkingFolder<'static> {
    folder(
        json!([
            {"id": "T-1", "name": "One", "status": "todo", "type": "feature", "dependencies": ["T-2"]},
            {"id": "T-2", "name": "Two", "status": "todo", "type": "feature"}
        ]),
        json!([]),
        json!({"components": [{"id": "ui", "paths": ["dashboard/**"]}]}),
    )
}

fn first(f: &mut WorkingFolder) -> Value {
    stored_tasks(f.project().unwrap())[0].clone()
}

#[test]
fn an_edit_says_what_changed_or_that_nothing_did() {
    let mut f = two();
    assert_eq!(
        task(
            &mut f,
            &["edit", "T-1", "--name", "First", "--priority", "P1"],
            TEXT
        )
        .unwrap(),
        "T-1: changed name, priority\n"
    );
    assert_eq!(first(&mut f)["name"], json!("First"));
    assert_eq!(
        task(&mut f, &["edit", "T-1", "--name", "First"], TEXT).unwrap(),
        "T-1: nothing changed\n"
    );
    let edited: Value =
        serde_json::from_str(&task(&mut f, &["edit", "T-1", "--add-label", "api"], JSON).unwrap())
            .unwrap();
    assert_eq!(edited, first(&mut f));
    assert_eq!(edited["labels"], json!(["api"]));
}

#[test]
fn files_added_suggest_the_components_they_are_in_and_only_then() {
    let mut f = two();
    assert_eq!(
        task(
            &mut f,
            &["edit", "T-1", "--add-file", "dashboard/a.ts"],
            TEXT
        )
        .unwrap(),
        "T-1: changed files\n  T-1: its files suggest the component ui (atm task edit T-1 --add-component ui)\n"
    );
    assert_eq!(
        task(&mut f, &["edit", "T-1", "--name", "Renamed"], TEXT).unwrap(),
        "T-1: changed name\n"
    );
}

#[test]
fn references_added_must_name_tasks_and_one_taken_away_is_taken_as_written() {
    let mut f = two();
    assert!(task(&mut f, &["edit", "T-2", "--add-dep", "T-9"], TEXT).is_err());
    assert_eq!(printed(), "");
    // A dangling one is taken away as written
    let mut dangling = folder(
        json!([{"id": "T-1", "status": "todo", "type": "feature", "dependencies": ["T-9"]}]),
        json!([]),
        json!({}),
    );
    task(&mut dangling, &["edit", "T-1", "--remove-dep", "T-9"], TEXT).unwrap();
    assert_eq!(first(&mut dangling)["dependencies"], json!([]));
}

#[test]
fn options_that_cant_go_together_are_refused_before_the_project_is_opened() {
    for (words, refusal) in [
        (
            vec![
                "edit",
                "T-1",
                "--description",
                "a",
                "--description-file",
                "d.md",
            ],
            "--description and --description-file can't both be given",
        ),
        (
            vec!["edit", "T-1", "--sprint", "S", "--backlog"],
            "--sprint and --backlog can't both be given",
        ),
    ] {
        assert_eq!(
            task(&mut nowhere(), &words, TEXT).unwrap_err().to_string(),
            refusal
        );
    }
}

#[test]
fn a_dry_run_finds_the_task_and_its_references_first_and_writes_nothing() {
    let mut f = two();
    assert_eq!(
        task(&mut f, &["edit", "T-1", "--name", "x"], DRY).unwrap(),
        "[dry-run] would edit task T-1\n"
    );
    assert_eq!(first(&mut f)["name"], json!("One"));
    assert!(task(&mut f, &["edit", "T-9", "--name", "x"], DRY).is_err());
    assert_eq!(printed(), "");
}

/// The sprint, type, priority and release given are the project's: a sprint by its name, the backlog for none; one
/// that isn't refuses the edit
#[test]
fn the_sprint_type_priority_and_release_are_the_projects() {
    let mut f = folder(
        json!([{"id": "T-1", "status": "todo", "type": "feature"}]),
        json!([]),
        json!({"sprints": [{"id": "S", "state": "planned"}], "releases": [{"id": "1.0", "state": "planned"}]}),
    );
    let edit = [
        "edit",
        "T-1",
        "--sprint",
        "S",
        "--type",
        "bugfix",
        "--priority",
        "P1",
        "--release",
        "1.0",
    ];
    assert_eq!(
        task(&mut f, &edit, TEXT).unwrap(),
        "T-1: changed sprint, type, priority, release\n"
    );
    task(&mut f, &["edit", "T-1", "--backlog"], TEXT).unwrap();
    assert_eq!(first(&mut f).get("sprint"), None);
    for option in ["--type", "--priority", "--release"] {
        let refused = task(&mut f, &["edit", "T-1", option, "no such"], TEXT);
        assert!(refused.is_err(), "{option}");
    }
    assert_eq!(printed(), "");
}

#[test]
fn the_description_is_read_from_the_file_named() {
    let dir = TestDir::new();
    dir.with_file("d.md", "From a file.");
    let mut f = folder_in(
        &dir,
        json!([{"id": "T-1", "status": "todo", "type": "feature"}]),
    );
    task(&mut f, &["edit", "T-1", "--description-file", "d.md"], TEXT).unwrap();
    assert_eq!(first(&mut f)["description"], json!("From a file."));
    assert!(
        task(
            &mut f,
            &["edit", "T-1", "--description-file", "gone.md"],
            TEXT
        )
        .is_err()
    );
}
