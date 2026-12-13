//! `atm label rename` on a project in memory: what it says for each count, its JSON, a refusal that changes nothing,
//! and a dry run that opens no project.

use serde_json::json;

use super::super::test_project::{
    DRY, JSON, TEXT, archived_tasks, folder, nowhere, printed, printed_json, project, project_with,
    stored_tasks,
};
use super::{LabelCommand, rename, run};

#[test]
fn the_label_is_renamed_on_every_task_and_said_with_the_count_and_the_archived_ones() {
    let mut p = project_with(
        json!([
            {"id": "T-1", "labels": ["ui"]},
            {"id": "T-2", "labels": ["ui", "x"]},
            {"id": "T-3"}
        ]),
        json!([{"id": "T-0", "labels": ["ui"]}]),
        json!({}),
    );
    rename(&mut p, TEXT, "ui", "front").unwrap();
    assert_eq!(
        printed(),
        "Renamed the label ui to front on 3 tasks (1 archived).\n"
    );
    assert_eq!(stored_tasks(&p)[1]["labels"], json!(["front", "x"]));
    assert_eq!(archived_tasks(&p)[0]["labels"], json!(["front"]));
}

#[test]
fn one_task_is_said_in_the_singular_and_none_archived_says_nothing_of_the_archive() {
    let mut one = project(json!([{"id": "T-1", "labels": ["ui"]}]));
    rename(&mut one, TEXT, "ui", "front").unwrap();
    assert_eq!(printed(), "Renamed the label ui to front on 1 task.\n");
}

#[test]
fn with_json_it_prints_the_names_and_the_counts() {
    let mut p = project_with(
        json!([{"id": "T-1", "labels": ["ui"]}]),
        json!([{"id": "T-0", "labels": ["ui"]}]),
        json!({}),
    );
    rename(&mut p, JSON, "ui", "front").unwrap();
    assert_eq!(
        printed_json(),
        json!({"from": "ui", "to": "front", "tasks": 1, "archived": 1})
    );
}

#[test]
fn a_name_atm_refuses_or_a_label_no_task_has_prints_nothing_and_changes_nothing() {
    let mut p = project(json!([{"id": "T-1", "labels": ["ui"]}]));
    for (label, new) in [("ui", "Front"), ("ui", "ui"), ("none", "front")] {
        assert!(rename(&mut p, TEXT, label, new).is_err(), "{label} {new}");
    }
    assert_eq!(printed(), "");
    assert_eq!(stored_tasks(&p)[0]["labels"], json!(["ui"]));
}

fn renaming() -> LabelCommand {
    LabelCommand::Rename {
        label: "ui".into(),
        new: "front".into(),
    }
}

#[test]
fn a_dry_run_says_what_it_would_do_without_opening_a_project() {
    run(renaming(), DRY, &mut nowhere()).unwrap();
    assert_eq!(printed(), "[dry-run] would rename the label ui to front\n");
}

#[test]
fn the_command_renames_in_the_folders_project() {
    let mut f = folder(
        json!([{"id": "T-1", "labels": ["ui"]}]),
        json!([]),
        json!({}),
    );
    run(renaming(), TEXT, &mut f).unwrap();
    assert_eq!(printed(), "Renamed the label ui to front on 1 task.\n");
}
