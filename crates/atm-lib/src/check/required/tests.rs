//! The fields a record can't do without: a task's ID, name, type and status and a decision's command, each an error
//! when missing or empty, and left to the typed report when atm can't read it.

use atm_common::{CoordinationRecord, MalformedField, MalformedValue, RecordPlace, Task};
use serde_json::{Value, json};

use super::{check_coordination, check_task};

fn errors_of(check: impl FnOnce(&mut Vec<String>)) -> Vec<String> {
    let mut errors = Vec::new();
    check(&mut errors);
    errors
}

/// The field `name` atm couldn't read, holding `held`
fn unread(name: &'static str, held: &Value) -> MalformedField {
    MalformedField::new(name, held.to_string(), held.as_str().map(String::from))
}

/// What doctor says of a task stored as `stored`, named `T-1`, whose fields its store couldn't read are those of
/// `stored` that aren't null and read as none
fn task_said(stored: &Value) -> Vec<String> {
    let task: Task = serde_json::from_value(stored.clone()).unwrap();
    let read = serde_json::to_value(&task).unwrap();
    let malformed: Vec<MalformedField> = ["id", "name", "type", "status"]
        .into_iter()
        .filter(|name| !stored[*name].is_null() && read.get(*name).is_none())
        .map(|name| unread(name, &stored[name]))
        .collect();
    errors_of(|errors| check_task("T-1", &task, &malformed, errors))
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
    // The store couldn't read T-8's command: its report names it
    let malformed = [MalformedValue {
        place: RecordPlace::Coordination {
            section: "resolved",
            task: "T-8".into(),
        },
        field: unread("command", &json!(5)),
    }];
    let needs = |task: &str| {
        format!(
            "the coordination record's decision on {task}: needs a 'command' (a non-empty string)"
        )
    };
    assert_eq!(
        errors_of(|errors| check_coordination(&record, &malformed, errors)),
        [needs("T-5"), needs("T-6"), needs("T-7")]
    );
}
