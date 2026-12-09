//! A checked release read by what it is: its state (planned when the file gave none) and each field absent when the
//! release doesn't have it.

use serde_json::{Value, json};

use super::{Release, ReleaseState};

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
        [full.name(), full.target(), full.released_at()],
        ["One", "2026-12-01", "2026-12-02T00:00:00Z"].map(Some)
    );
    assert_eq!(full.pull_request(), pr.as_object());
    let bare = release(json!({"id": "1.0"}));
    assert_eq!([bare.name(), bare.target(), bare.released_at()], [None; 3]);
    assert_eq!(bare.pull_request(), None);
}
