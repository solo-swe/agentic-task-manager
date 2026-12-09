//! A checked sprint read by what it is: its name in any case, its state (planned when the file gave none), and each
//! field absent when the sprint doesn't have it.

use serde_json::{Value, json};

use super::{Sprint, SprintState};

fn sprint(stored: Value) -> Sprint {
    match stored {
        Value::Object(fields) => Sprint::checked(fields),
        other => panic!("not an object: {other}"),
    }
}

#[test]
fn a_sprint_without_a_state_is_planned_and_says_so_when_served() {
    let plain = sprint(json!({"id": "Alpha"}));
    assert_eq!(plain.state(), SprintState::Planned);
    assert_eq!(plain.to_value(), json!({"id": "Alpha", "state": "planned"}));
    assert_eq!(serde_json::to_value(&plain).unwrap(), plain.to_value());
}

#[test]
fn each_state_is_read_and_named_as_the_task_file_names_it() {
    for (name, state) in [
        ("planned", SprintState::Planned),
        ("active", SprintState::Active),
        ("closed", SprintState::Closed),
    ] {
        assert_eq!(sprint(json!({"id": "S", "state": name})).state(), state);
        assert_eq!(state.name(), name);
        assert!(SprintState::NAMES.contains(&name));
    }
}

#[test]
fn a_sprint_is_named_in_any_case_and_keeps_its_own_spelling() {
    let alpha = sprint(json!({"id": "Alpha"}));
    assert_eq!(alpha.id(), "Alpha");
    assert!(alpha.is_named("alpha") && alpha.is_named("ALPHA"));
    assert!(!alpha.is_named("Alph") && !alpha.is_named(""));
}

#[test]
fn its_fields_are_read_and_absent_when_it_has_none() {
    let report = json!({"done": 3, "carried": 1});
    let full = sprint(json!({
        "id": "S", "goal": "Ship", "due": "2026-12-01", "release": "1.0", "start": "a", "end": "b", "report": report
    }));
    assert_eq!(
        [
            full.goal(),
            full.due(),
            full.release(),
            full.start(),
            full.end()
        ],
        ["Ship", "2026-12-01", "1.0", "a", "b"].map(Some)
    );
    assert_eq!(full.report(), report.as_object());
    let bare = sprint(json!({"id": "S"}));
    assert_eq!(
        [
            bare.goal(),
            bare.due(),
            bare.release(),
            bare.start(),
            bare.end()
        ],
        [None; 5]
    );
    assert_eq!(bare.report(), None);
}
