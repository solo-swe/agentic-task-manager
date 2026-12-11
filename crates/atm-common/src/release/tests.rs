//! A checked release read by what it is: its state (planned when the file gave none) and each field absent when the
//! release doesn't have it; written back as the task file had it.

use serde_json::{Value, json};

use super::{PullRequestRef, Release, ReleaseState};
use crate::ids::ReleaseId;
use crate::{Date, Instant};

const AT: &str = "2026-05-01T08:00:00Z";

fn at(text: &str) -> Instant {
    Instant::parse(text).unwrap()
}

fn id(text: &str) -> ReleaseId {
    ReleaseId::parse(text).unwrap()
}

fn release(stored: Value) -> Release {
    serde_json::from_value(stored).unwrap()
}

/// The release as the task file keeps it.
fn entry(release: &Release) -> String {
    serde_json::to_string(release).unwrap()
}

#[test]
fn a_new_release_is_planned_and_takes_its_fields_one_by_one() {
    let mut new = Release::planned(id("1.0"));
    assert_eq!(json!(new), json!({"id": "1.0", "state": "planned"}));
    assert!(new.set_name(Some("v".into())));
    assert!(
        !new.set_name(Some("v".into())),
        "the same value is no change"
    );
    let target = Date::parse("2026-12-01").unwrap();
    assert!(new.set_target(Some(target.clone())));
    assert!(!new.set_target(Some(target)));
    assert_eq!(
        entry(&new),
        r#"{"id":"1.0","state":"planned","name":"v","target":"2026-12-01"}"#
    );
    assert!(new.set_name(None) && !new.set_name(None));
    assert_eq!(new.name(), None);
    assert!(new.set_target(None));
    assert_eq!(entry(&new), r#"{"id":"1.0","state":"planned"}"#);
}

#[test]
fn a_release_is_released_planned_again_archived_and_renamed_where_it_is() {
    let mut r = release(json!({"id": "1.0", "name": "One"}));
    assert_eq!(
        entry(&r),
        r#"{"id":"1.0","name":"One"}"#,
        "kept as the file has it"
    );
    r.release(at(AT));
    assert_eq!(
        (r.state(), r.released_at()),
        (ReleaseState::Released, Some(at(AT)))
    );
    r.plan_again();
    assert_eq!((r.state(), r.released_at()), (ReleaseState::Planned, None));
    r.archive();
    assert_eq!(r.state(), ReleaseState::Archived);
    r.rename(id("1.0.0"));
    assert_eq!(
        serde_json::to_string(&r).unwrap(),
        r#"{"id":"1.0.0","name":"One","state":"archived"}"#,
        "its ID stays first"
    );
}

#[test]
fn a_merge_releases_it_with_its_pull_request_then_when() {
    let mut r = Release::planned(id("1.0"));
    r.release_by_pull_request(7, Some("https://x/7"), at(AT));
    assert_eq!(
        serde_json::to_string(&r).unwrap(),
        format!(
            r#"{{"id":"1.0","state":"released","pr":{{"number":7,"url":"https://x/7"}},"released_at":"{AT}"}}"#
        )
    );
    let mut bare = Release::planned(id("2.0"));
    bare.record_pull_request(8, None);
    assert_eq!(bare.pull_request(), Some(&PullRequestRef::new(8, None)));
    assert_eq!(json!(bare)["pr"], json!({"number": 8}));
}

#[test]
fn a_release_without_a_state_is_planned_and_its_entry_says_none() {
    let plain = release(json!({"id": "1.0"}));
    assert_eq!(plain.state(), ReleaseState::Planned);
    assert_eq!(entry(&plain), r#"{"id":"1.0"}"#);
    assert!(!plain.stores_state());
}

#[test]
fn a_release_stores_its_state_when_its_file_has_one_or_it_was_given_one() {
    for stored in [
        json!({"id": "1.0", "state": "released"}),
        json!({"id": "1.0", "state": "gone"}),
        json!({"id": "1.0", "state": null}),
    ] {
        assert!(release(stored.clone()).stores_state(), "{stored}");
    }
    let mut archived = release(json!({"id": "1.0"}));
    archived.archive();
    assert!(archived.stores_state());
    assert!(Release::planned(id("2.0")).stores_state());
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
        [full.name(), full.target().map(Date::as_str)],
        ["One", "2026-12-01"].map(Some)
    );
    assert_eq!(full.released_at(), Some(at("2026-12-02T00:00:00Z")));
    assert_eq!(
        full.pull_request(),
        Some(&PullRequestRef::new(7, Some("https://x/7")))
    );
    let bare = release(json!({"id": "1.0"}));
    assert_eq!((bare.name(), bare.target()), (None, None));
    assert_eq!(bare.released_at(), None);
    let odd = release(json!({"id": "1.0", "released_at": "2026-12-02", "target": "July"}));
    assert_eq!(odd.released_at(), None, "a stamp that isn't a time");
    assert_eq!(odd.target(), None, "a target that isn't a date");
    assert_eq!(bare.pull_request(), None);
}

#[test]
fn a_release_atm_wrote_is_written_back_byte_for_byte() {
    for text in [
        format!(
            r#"{{"id":"1.0","state":"released","name":"One","target":"2026-12-01","pr":{{"number":7,"url":"https://x/7"}},"released_at":"{AT}"}}"#
        ),
        r#"{"id":"Beta","target":"2026-12-01","name":"B","state":"planned","pinned":true}"#.into(),
        r#"{"id":"1.0"}"#.into(),
    ] {
        let read = release(serde_json::from_str(&text).unwrap());
        assert_eq!(entry(&read), text);
    }
}

/// A field of the wrong type reads as absent and is written back as it was; planning it again forgets an unreadable
/// release time
#[test]
fn a_malformed_field_reads_as_absent_and_is_kept_until_it_is_changed() {
    let text = r#"{"id":"1.0","pr":{"number":"seven"},"released_at":"2026-12-02"}"#;
    let mut read = release(serde_json::from_str(text).unwrap());
    assert_eq!((read.pull_request(), read.released_at()), (None, None));
    assert_eq!(entry(&read), text);
    read.plan_again();
    assert_eq!(
        entry(&read),
        r#"{"id":"1.0","pr":{"number":"seven"},"state":"planned"}"#
    );
    read.record_pull_request(8, None);
    assert_eq!(json!(read)["pr"], json!({"number": 8}));
}

#[test]
fn an_entry_without_a_release_id_is_no_release() {
    for stored in [
        json!(null),
        json!({}),
        json!({"id": 1}),
        json!({"id": "a b"}),
    ] {
        assert!(
            serde_json::from_value::<Release>(stored.clone()).is_err(),
            "{stored}"
        );
    }
}

#[test]
fn a_release_names_its_malformed_fields_not_those_it_doesnt_know() {
    let read = release(json!({"id": "1.0", "pr": {"number": "x"}, "custom": 1, "state": "gone"}));
    assert_eq!(
        crate::json_record::held_by_name(&read.malformed_fields()),
        [
            ("pr", r#"{"number":"x"}"#.into()),
            ("state", "'gone'".into())
        ]
    );
    assert_eq!(
        release(json!({"id": "1.0", "custom": 1})).malformed_fields(),
        Vec::new()
    );
}
