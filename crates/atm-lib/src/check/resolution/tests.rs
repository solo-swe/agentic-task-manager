//! A finished task's resolution, the task it duplicates and the tasks it is related to (SR-2.8).

use std::collections::HashSet;

use serde_json::{Value, json};

use super::super::test_support::{task_object, vocabulary};
use super::check_resolution;

/// The errors for task `id` with `fields`, the project's tasks being T-0 to T-4
fn errors(id: &str, fields: &Value) -> Vec<String> {
    let known: HashSet<String> = (0..5).map(|n| format!("T-{n}")).collect();
    let mut errors = Vec::new();
    check_resolution(
        &vocabulary(&json!({})),
        &task_object(id, fields),
        &known,
        &mut errors,
    );
    errors
}

#[test]
fn a_task_without_a_resolution_has_nothing_to_say() {
    assert_eq!(errors("T-1", &json!({})), Vec::<String>::new());
}

#[test]
fn a_resolution_is_one_of_four_on_a_done_or_skipped_task() {
    for (status, resolution) in [
        ("done", "done"),
        ("skipped", "wont_do"),
        ("skipped", "obsolete"),
    ] {
        assert_eq!(
            errors("T-1", &json!({"status": status, "resolution": resolution})),
            Vec::<String>::new(),
            "{status} {resolution}"
        );
    }
    assert_eq!(
        errors("T-1", &json!({"status": "done", "resolution": "fixed"})),
        ["T-1: the resolution 'fixed' is not one of done, wont_do, duplicate, obsolete"]
    );
    assert_eq!(
        errors("T-1", &json!({"status": "done", "resolution": 1})),
        ["T-1: the resolution 1 is not one of done, wont_do, duplicate, obsolete"]
    );
    for open in ["todo", "in_progress", "in_review", "blocked"] {
        assert_eq!(
            errors("T-1", &json!({"status": open, "resolution": "obsolete"})),
            ["T-1: has a resolution (obsolete) but isn't done or skipped"],
            "{open}"
        );
    }
}

#[test]
fn a_duplicate_names_another_task_with_the_duplicate_resolution() {
    let skipped_as =
        |of: Value| json!({"status": "skipped", "resolution": "duplicate", "duplicate_of": of});
    assert_eq!(
        errors("T-1", &skipped_as(json!("T-0"))),
        Vec::<String>::new()
    );
    assert_eq!(
        errors("T-2", &skipped_as(json!("T-2"))),
        ["T-2: duplicate_of 'T-2' isn't another task"]
    );
    assert_eq!(
        errors("T-1", &skipped_as(json!("T-9"))),
        ["T-1: duplicate_of 'T-9' isn't another task"]
    );
    assert_eq!(
        errors("T-1", &skipped_as(json!(3))),
        ["T-1: duplicate_of 3 isn't another task"]
    );
    assert_eq!(
        errors("T-1", &json!({"duplicate_of": "T-0"})),
        ["T-1: duplicate_of needs the resolution duplicate"]
    );
}

#[test]
fn related_tasks_are_a_list_of_other_tasks() {
    assert_eq!(
        errors("T-1", &json!({"related": ["T-2", "T-0"]})),
        Vec::<String>::new()
    );
    assert_eq!(
        errors("T-2", &json!({"related": ["T-2", "T-9"]})),
        [
            "T-2: related to T-2, which isn't another task",
            "T-2: related to T-9, which isn't another task",
        ]
    );
    for bad in [json!("T-1"), json!([1])] {
        assert_eq!(
            errors("T-3", &json!({"related": bad})),
            ["T-3: 'related' must be a list of task IDs"],
            "{bad}"
        );
    }
}
