//! `atm doctor` on a project in memory: its verdict, its exit code, and its warnings as printed (those saying the same
//! of several tasks grouped); what a task reference is. `atm service` runs a server process: the CLI suite's.

use serde_json::{Value, json};

use super::super::test_project::{JSON, TEXT, folder, printed};
use super::{doctor, is_task_reference, warning_lines};

#[test]
fn doctor_says_the_task_data_is_fine_with_its_count_and_its_warnings() {
    let mut fine = folder(
        json!([{"id": "T-1", "name": "One", "status": "todo", "type": "feature"}]),
        json!([]),
        json!({}),
    );
    let code = doctor(false, TEXT, &mut fine).unwrap();
    assert_eq!(
        (code, printed()),
        (0, "tasks.json is fine (1 tasks)\n".into())
    );
    let mut warned = folder(
        json!([{"id": "T-1", "name": "One", "status": "todo", "type": "chore"}]),
        json!([]),
        json!({}),
    );
    let code = doctor(false, TEXT, &mut warned).unwrap();
    let out = printed();
    assert_eq!(code, 0, "{out}");
    assert!(out.starts_with("warning: T-1: "), "{out}");
    assert!(
        out.ends_with("tasks.json is fine (1 tasks, 1 warnings)\n"),
        "{out}"
    );
}

#[test]
fn doctor_ends_with_1_on_errors_and_as_json_lists_both() {
    let mut broken = folder(
        json!([{"id": "T-1", "status": "todo", "type": "feature"}, {"id": "T-1", "status": "todo", "type": "feature"}]),
        json!([]),
        json!({}),
    );
    assert_eq!(doctor(false, TEXT, &mut broken).unwrap(), 1);
    let out = printed();
    assert!(out.starts_with("error: "), "{out}");
    assert!(!out.contains("is fine"), "{out}");
    assert_eq!(doctor(false, JSON, &mut broken).unwrap(), 1);
    let report: Value = serde_json::from_str(&printed()).unwrap();
    assert!(!report["errors"].as_array().unwrap().is_empty(), "{report}");
    assert!(report["warnings"].is_array(), "{report}");
}

#[test]
fn warnings_saying_the_same_of_several_tasks_are_grouped() {
    let w: Vec<String> = [
        "T-1: its files match no component",
        "meta.x: something",
        "T-2: its files match no component",
        "T-3: another thing",
        "T-4: its files match no component",
    ]
    .map(String::from)
    .to_vec();
    assert_eq!(
        warning_lines(&w, None),
        [
            "warning: its files match no component: 3 tasks",
            "  T-1 T-2 T-4",
            "warning: meta.x: something",
            "warning: T-3: another thing",
        ]
    );
    assert_eq!(warning_lines(&w, Some(10))[1..3], ["  T-1 T-2", "  T-4"]);
}

#[test]
fn task_references_are_ids_keys_and_uuids() {
    for yes in [
        "T-1",
        "ATM-538",
        "~ATM-540",
        "T-P1-03",
        "0195f0a4-1b2c-7d3e-8f40-0123456789ab",
    ] {
        assert!(is_task_reference(yes), "{yes}");
    }
    for no in ["meta.x", "tasks.json", "-1", "T-", "a b-1"] {
        assert!(!is_task_reference(no), "{no}");
    }
}
