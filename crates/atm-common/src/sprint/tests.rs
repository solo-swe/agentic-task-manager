//! A checked sprint read by what it is: its name in any case, its state (planned when the file gave none), and each
//! field absent when the sprint doesn't have it.

use serde_json::{Value, json};

use super::{Sprint, SprintField, SprintReport, SprintState};
use crate::Instant;

fn sprint(stored: Value) -> Sprint {
    match stored {
        Value::Object(fields) => Sprint::checked(fields),
        other => panic!("not an object: {other}"),
    }
}

const AT: &str = "2026-05-01T08:00:00Z";

fn at(text: &str) -> Instant {
    Instant::parse(text).unwrap()
}

#[test]
fn a_new_sprint_is_planned_and_takes_its_fields_one_by_one() {
    let mut new = Sprint::planned("Alpha");
    assert_eq!(new.to_value(), json!({"id": "Alpha", "state": "planned"}));
    for (field, name) in [
        (SprintField::Goal, "goal"),
        (SprintField::Release, "release"),
        (SprintField::Due, "due"),
    ] {
        assert_eq!(field.name(), name);
        assert!(new.set(field, "v"), "{name}");
        assert!(!new.set(field, "v"), "the same value is no change");
        assert_eq!(new.to_value()[name], json!("v"));
    }
    assert!(new.unset(SprintField::Goal) && !new.unset(SprintField::Goal));
    assert_eq!(new.goal(), None);
}

#[test]
fn a_sprint_is_started_closed_and_renamed_where_it_is() {
    let mut s = sprint(json!({"id": "Alpha", "goal": "Ship"}));
    assert_eq!(s.stored().get("state"), None, "kept as the file has it");
    s.start(at(AT));
    assert_eq!(
        (s.state(), s.started_at()),
        (SprintState::Active, Some(at(AT)))
    );
    let report = SprintReport {
        done: vec!["T-1".into()],
        carried: vec!["T-2".into()],
        added: vec![],
        to: Some("Beta".into()),
    };
    s.close(at(AT), &report);
    assert_eq!(
        (s.state(), s.ended_at()),
        (SprintState::Closed, Some(at(AT)))
    );
    assert_eq!(s.carried_to(), Some("Beta"));
    s.rename_carried_to("Gamma");
    assert_eq!(s.carried_to(), Some("Gamma"));
    s.rename("First");
    assert_eq!(
        serde_json::to_string(&s).unwrap(),
        format!(
            r#"{{"id":"First","goal":"Ship","state":"closed","start":"{AT}","end":"{AT}","report":{{"done":["T-1"],"carried":["T-2"],"added":[],"to":"Gamma"}}}}"#
        ),
        "its name stays first"
    );
}

#[test]
fn a_report_that_carried_nothing_is_stored_without_where_to() {
    let mut s = sprint(json!({"id": "A", "state": "active"}));
    s.close(
        at(AT),
        &SprintReport {
            done: vec!["T-1".into()],
            ..SprintReport::default()
        },
    );
    assert_eq!(
        s.to_value()["report"],
        json!({"done": ["T-1"], "carried": [], "added": []})
    );
    assert_eq!(s.carried_to(), None);
}

#[test]
fn a_sprint_that_carried_nothing_names_no_sprint_to_rename() {
    let mut none = sprint(json!({"id": "A", "report": {"done": []}}));
    none.rename_carried_to("B");
    assert_eq!(none.carried_to(), None);
    let mut open = sprint(json!({"id": "A"}));
    open.rename_carried_to("B");
    assert_eq!(open.to_value(), json!({"id": "A", "state": "planned"}));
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
        "id": "S", "goal": "Ship", "due": "2026-12-01", "release": "1.0", "start": AT,
        "end": "2026-05-15T08:00:00Z", "report": report
    }));
    assert_eq!(
        [full.goal(), full.due(), full.release()],
        ["Ship", "2026-12-01", "1.0"].map(Some)
    );
    assert_eq!(
        [full.started_at(), full.ended_at()],
        [at(AT), at("2026-05-15T08:00:00Z")].map(Some)
    );
    let odd = sprint(json!({"id": "S", "start": "a", "end": 3}));
    assert_eq!(
        [odd.started_at(), odd.ended_at()],
        [None; 2],
        "what isn't a time"
    );
    assert_eq!(
        full.to_value()["report"],
        report,
        "an older report kept as it is"
    );
    let bare = sprint(json!({"id": "S"}));
    assert_eq!([bare.goal(), bare.due(), bare.release()], [None; 3]);
    assert_eq!([bare.started_at(), bare.ended_at()], [None; 2]);
    assert_eq!(bare.to_value().get("report"), None);
}
