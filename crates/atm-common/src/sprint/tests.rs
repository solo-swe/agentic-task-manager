//! A checked sprint read by what it is: its name in any case, its state (planned when the file gave none), and each
//! field absent when the sprint doesn't have it; written back as the task file had it.

use serde_json::{Value, json};

use super::{Sprint, SprintField, SprintReport, SprintState};
use crate::Instant;
use crate::ids::SprintId;

fn sprint(stored: Value) -> Sprint {
    match stored {
        Value::Object(fields) => Sprint::checked(fields).unwrap(),
        other => panic!("not an object: {other}"),
    }
}

fn name(text: &str) -> SprintId {
    SprintId::parse(text).unwrap()
}

const AT: &str = "2026-05-01T08:00:00Z";

fn at(text: &str) -> Instant {
    Instant::parse(text).unwrap()
}

#[test]
fn a_new_sprint_is_planned_and_takes_its_fields_one_by_one() {
    let mut new = Sprint::planned(name("Alpha"));
    assert_eq!(new.to_value(), json!({"id": "Alpha", "state": "planned"}));
    for (field, name) in [
        (SprintField::Goal, "goal"),
        (SprintField::Release, "release"),
        (SprintField::Due, "due"),
    ] {
        assert_eq!(field.name(), name);
        assert!(new.set(field, "v").unwrap(), "{name}");
        assert!(!new.set(field, "v").unwrap(), "the same value is no change");
        assert_eq!(new.to_value()[name], json!("v"));
    }
    assert_eq!(
        serde_json::to_string(&new.stored()).unwrap(),
        r#"{"id":"Alpha","state":"planned","goal":"v","release":"v","due":"v"}"#
    );
    assert!(new.unset(SprintField::Goal) && !new.unset(SprintField::Goal));
    assert_eq!(new.goal(), None);
    assert!(
        new.set(SprintField::Release, "not a release").is_err(),
        "a release is a release's ID"
    );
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
    let report = SprintReport::new(
        vec!["T-1".into()],
        vec!["T-2".into()],
        vec![],
        Some("Beta".into()),
    );
    s.close(at(AT), &report);
    assert_eq!(
        (s.state(), s.ended_at()),
        (SprintState::Closed, Some(at(AT)))
    );
    assert_eq!(s.carried_to(), Some("Beta"));
    s.rename_carried_to("Gamma");
    assert_eq!(s.carried_to(), Some("Gamma"));
    s.rename(name("First"));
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
        &SprintReport::new(vec!["T-1".into()], vec![], vec![], None),
    );
    assert_eq!(
        s.to_value()["report"],
        json!({"done": ["T-1"], "carried": [], "added": []})
    );
    assert_eq!(s.carried_to(), None);
    assert_eq!(s.report().map(|r| r.done.clone()), Some(vec!["T-1".into()]));
}

#[test]
fn a_sprint_that_carried_nothing_names_no_sprint_to_rename() {
    let mut none = sprint(json!({"id": "A", "report": {"done": []}}));
    none.rename_carried_to("B");
    assert_eq!(none.carried_to(), None);
    assert_eq!(
        serde_json::to_string(&none.stored()).unwrap(),
        r#"{"id":"A","report":{"done":[]}}"#,
        "an older report keeps the lists it had"
    );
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
    assert_eq!(plain.stored(), *json!({"id": "Alpha"}).as_object().unwrap());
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
        [
            full.goal(),
            full.due(),
            full.release().map(crate::ReleaseId::as_str)
        ],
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
    assert_eq!([bare.goal(), bare.due()], [None; 2]);
    assert_eq!(bare.release(), None);
    assert_eq!([bare.started_at(), bare.ended_at()], [None; 2]);
    assert_eq!(bare.to_value().get("report"), None);
}

#[test]
fn a_sprint_atm_wrote_is_written_back_byte_for_byte() {
    for text in [
        format!(
            r#"{{"id":"First","state":"closed","goal":"Ship","release":"1.0","due":"2026-12-01","start":"{AT}","end":"{AT}","report":{{"done":["T-1"],"carried":[],"added":[],"to":"backlog"}}}}"#
        ),
        format!(
            r#"{{"id":"Old","state":"closed","due":"2026-12-01","goal":"Ship","x":1,"report":{{"done":["T-1"],"carried":[]}},"start":"{AT}"}}"#
        ),
        r#"{"id":"A"}"#.into(),
    ] {
        let read = sprint(serde_json::from_str(&text).unwrap());
        assert_eq!(serde_json::to_string(&read.stored()).unwrap(), text);
    }
}

/// A field of the wrong type reads as absent and is written back as it was, until it is set or unset
#[test]
fn a_malformed_field_reads_as_absent_and_is_kept_until_it_is_changed() {
    let text = r#"{"id":"A","goal":7,"release":"not a release","start":"a","due":"soon"}"#;
    let mut read = sprint(serde_json::from_str(text).unwrap());
    assert_eq!(
        (read.goal(), read.release(), read.started_at()),
        (None, None, None)
    );
    assert_eq!(serde_json::to_string(&read.stored()).unwrap(), text);
    read.set(SprintField::Goal, "Ship").unwrap();
    read.unset(SprintField::Release);
    read.start(at(AT));
    assert_eq!(
        serde_json::to_string(&read.stored()).unwrap(),
        format!(r#"{{"id":"A","goal":"Ship","start":"{AT}","due":"soon","state":"active"}}"#)
    );
}
