//! A checked release read by what it is: its state (planned when the file gave none) and each field absent when the
//! release doesn't have it.

use serde_json::{Value, json};

use super::{Release, ReleaseField, ReleaseState};
use crate::Instant;

const AT: &str = "2026-05-01T08:00:00Z";

fn at(text: &str) -> Instant {
    Instant::parse(text).unwrap()
}

#[test]
fn a_new_release_is_planned_and_takes_its_fields_one_by_one() {
    let mut new = Release::planned("1.0");
    assert_eq!(new.to_value(), json!({"id": "1.0", "state": "planned"}));
    for (field, name) in [
        (ReleaseField::Name, "name"),
        (ReleaseField::Target, "target"),
    ] {
        assert_eq!(field.name(), name);
        assert!(new.set(field, "v"), "{name}");
        assert!(!new.set(field, "v"), "the same value is no change");
        assert_eq!(new.to_value()[name], json!("v"));
    }
    assert!(new.unset(ReleaseField::Name) && !new.unset(ReleaseField::Name));
    assert_eq!(new.name(), None);
}

#[test]
fn a_release_is_released_planned_again_archived_and_renamed_where_it_is() {
    let mut r = release(json!({"id": "1.0", "name": "One"}));
    assert_eq!(r.stored().get("state"), None, "kept as the file has it");
    r.release(at(AT));
    assert_eq!(
        (r.state(), r.released_at()),
        (ReleaseState::Released, Some(at(AT)))
    );
    r.plan_again();
    assert_eq!((r.state(), r.released_at()), (ReleaseState::Planned, None));
    r.archive();
    assert_eq!(r.state(), ReleaseState::Archived);
    r.rename("1.0.0");
    assert_eq!(
        serde_json::to_string(&r).unwrap(),
        r#"{"id":"1.0.0","name":"One","state":"archived"}"#,
        "its ID stays first"
    );
}

#[test]
fn a_merge_releases_it_with_its_pull_request_then_when() {
    let mut r = Release::planned("1.0");
    r.release_by_pull_request(7, Some("https://x/7"), at(AT));
    assert_eq!(
        serde_json::to_string(&r).unwrap(),
        format!(
            r#"{{"id":"1.0","state":"released","pr":{{"number":7,"url":"https://x/7"}},"released_at":"{AT}"}}"#
        )
    );
    let mut bare = Release::planned("2.0");
    bare.record_pull_request(8, None);
    assert_eq!(bare.pull_request(), json!({"number": 8}).as_object());
}

fn release(stored: Value) -> Release {
    match stored {
        Value::Object(fields) => Release::checked(fields),
        other => panic!("not an object: {other}"),
    }
}

#[test]
fn a_release_without_a_state_is_planned_and_says_so_when_served() {
    let plain = release(json!({"id": "1.0"}));
    assert_eq!(plain.state(), ReleaseState::Planned);
    assert_eq!(plain.to_value(), json!({"id": "1.0", "state": "planned"}));
    assert_eq!(serde_json::to_value(&plain).unwrap(), plain.to_value());
}

#[test]
fn each_state_is_read_and_named_as_the_task_file_names_it() {
    for (name, state) in [
        ("planned", ReleaseState::Planned),
        ("released", ReleaseState::Released),
        ("archived", ReleaseState::Archived),
    ] {
        assert_eq!(release(json!({"id": "R", "state": name})).state(), state);
        assert_eq!(state.name(), name);
        assert!(ReleaseState::NAMES.contains(&name));
    }
}

#[test]
fn its_fields_are_read_and_absent_when_it_has_none() {
    let pr = json!({"number": 7, "url": "https://x/7"});
    let full = release(json!({
        "id": "1.0", "name": "One", "target": "2026-12-01", "released_at": "2026-12-02T00:00:00Z", "pr": pr
    }));
    assert_eq!(full.id(), "1.0");
    assert_eq!(
        [full.name(), full.target()],
        ["One", "2026-12-01"].map(Some)
    );
    assert_eq!(full.released_at(), Some(at("2026-12-02T00:00:00Z")));
    assert_eq!(full.pull_request(), pr.as_object());
    let bare = release(json!({"id": "1.0"}));
    assert_eq!([bare.name(), bare.target()], [None; 2]);
    assert_eq!(bare.released_at(), None);
    let odd = release(json!({"id": "1.0", "released_at": "2026-12-02"}));
    assert_eq!(odd.released_at(), None, "a stamp that isn't a time");
    assert_eq!(bare.pull_request(), None);
}
