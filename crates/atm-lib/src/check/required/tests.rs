//! The fields a record can't do without: a task's ID, name, type and status, an inbox item's text and a decision's
//! command, each an error when missing or empty, and left to the typed report when atm can't read it.

use atm_common::inbox::Inbox;
use atm_common::{CoordinationRecord, Task};
use serde_json::{Value, json};

use super::{check_coordination, check_inbox, check_task};

fn errors_of(check: impl FnOnce(&mut Vec<String>)) -> Vec<String> {
    let mut errors = Vec::new();
    check(&mut errors);
    errors
}

/// What doctor says of a task stored as `stored`, named `T-1`
fn task_said(stored: &Value) -> Vec<String> {
    let task: Task = serde_json::from_value(stored.clone()).unwrap();
    errors_of(|errors| check_task("T-1", &task, errors))
}

#[test]
fn a_task_needs_a_non_empty_id_name_type_and_status() {
    let all = [
        "T-1: needs an \"id\" (a non-empty string)",
        "T-1: needs a 'name' (a non-empty string)",
        "T-1: needs a 'type' (a non-empty string)",
        "T-1: needs a 'status' (a non-empty string)",
    ];
    let cases = [
        (json!({}), all.to_vec()),
        (
            json!({"id": null, "name": null, "type": null, "status": null}),
            all.to_vec(),
        ),
        (
            json!({"id": "", "name": "", "type": "", "status": ""}),
            all.to_vec(),
        ),
        (
            json!({"id": "T-1", "name": "n", "type": "feature", "status": "todo"}),
            Vec::new(),
        ),
        // One atm can't read is the typed report's to name
        (
            json!({"id": 1, "name": 3, "type": [], "status": ["todo"]}),
            Vec::new(),
        ),
        (
            json!({"id": "T-1", "name": "n", "type": "feature"}),
            vec![all[3]],
        ),
    ];
    for (stored, expected) in cases {
        assert_eq!(task_said(&stored), expected, "{stored}");
    }
}

#[test]
fn an_inbox_item_needs_a_non_empty_text() {
    let inbox = Inbox::read(json!({"version": 1, "next": 5, "items": [
        {"id": "IN-1", "state": "created", "text": "a"},
        {"id": "IN-2", "state": "created"},
        {"id": "IN-3", "state": "discarded", "text": ""},
        {"id": "IN-4", "state": "created", "text": 5}
    ]}))
    .unwrap();
    assert_eq!(
        errors_of(|errors| check_inbox(&inbox, errors)),
        [
            "the inbox's IN-2: needs a 'text' (a non-empty string)",
            "the inbox's IN-3: needs a 'text' (a non-empty string)",
        ]
    );
}

/// A claim, completion or wait needs nothing but its task, which keys it
#[test]
fn a_decision_needs_a_non_empty_command() {
    let record: CoordinationRecord = serde_json::from_value(json!({
        "claims": {"T-1": {}},
        "completed": {"T-2": {}},
        "waiting": {"T-3": {}},
        "resolved": {
            "T-4": {"command": "approve"}, "T-5": {}, "T-6": {"command": ""}, "T-7": 5, "T-8": {"command": 5}
        }
    }))
    .unwrap();
    let needs = |task: &str| {
        format!(
            "the coordination record's decision on {task}: needs a 'command' (a non-empty string)"
        )
    };
    assert_eq!(
        errors_of(|errors| check_coordination(&record, errors)),
        [needs("T-5"), needs("T-6"), needs("T-7")]
    );
}
