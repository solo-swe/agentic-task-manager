use serde_json::{Value, json};

use super::{Sprint, SprintReport, SprintState};
use crate::ids::{ReleaseId, SprintId};
use crate::manual_order::{ManualOrder, ManuallyOrdered, place_for};
use crate::{Date, Instant};

fn sprint(stored: Value) -> Sprint {
    serde_json::from_value(stored).unwrap()
}

fn entry(sprint: &Sprint) -> String {
    serde_json::to_string(sprint).unwrap()
}

fn name(text: &str) -> SprintId {
    SprintId::parse(text).unwrap()
}

fn date(text: &str) -> Date {
    Date::parse(text).unwrap()
}

const AT: &str = "2026-05-01T08:00:00Z";

fn at(text: &str) -> Instant {
    Instant::parse(text).unwrap()
}

#[test]
fn a_new_sprint_is_planned_and_takes_its_fields_one_by_one() {
    let mut new = Sprint::planned(name("Alpha"));
    assert_eq!(json!(new), json!({"id": "Alpha", "state": "planned"}));
    assert!(new.set_goal(Some("v".into())));
    assert!(
        !new.set_goal(Some("v".into())),
        "the same value is no change"
    );
    assert!(new.set_release(Some(ReleaseId::parse("v").unwrap())));
    assert!(!new.set_release(Some(ReleaseId::parse("v").unwrap())));
    assert!(new.set_due(Some(date("2026-12-01"))));
    assert!(!new.set_due(Some(date("2026-12-01"))));
    assert_eq!(
        entry(&new),
        r#"{"id":"Alpha","state":"planned","goal":"v","release":"v","due":"2026-12-01"}"#
    );
    assert!(new.set_goal(None) && !new.set_goal(None));
    assert!(new.set_release(None) && new.set_due(None));
    assert_eq!((new.goal(), new.release(), new.due()), (None, None, None));
    assert_eq!(entry(&new), r#"{"id":"Alpha","state":"planned"}"#);
}

#[test]
fn a_sprint_is_started_closed_and_renamed_where_it_is() {
    let mut s = sprint(json!({"id": "Alpha", "goal": "Ship"}));
    assert_eq!(
        entry(&s),
        r#"{"id":"Alpha","goal":"Ship"}"#,
        "kept as the file has it"
    );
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
            r#"{{"id":"First","state":"closed","goal":"Ship","start":"{AT}","end":"{AT}","report":{{"done":["T-1"],"carried":["T-2"],"added":[],"to":"Gamma"}}}}"#
        ),
        "its name first"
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
        json!(s)["report"],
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
        entry(&none),
        r#"{"id":"A","report":{"done":[],"carried":[],"added":[]}}"#,
        "an older report is written with every list"
    );
    let mut open = sprint(json!({"id": "A"}));
    open.rename_carried_to("B");
    assert_eq!(entry(&open), r#"{"id":"A"}"#);
}

#[test]
fn a_sprint_without_a_state_is_planned_and_its_entry_says_none() {
    let plain = sprint(json!({"id": "Alpha"}));
    assert_eq!(plain.state(), SprintState::Planned);
    assert_eq!(entry(&plain), r#"{"id":"Alpha"}"#);
    assert!(!plain.stores_state());
}

#[test]
fn a_sprint_stores_its_state_when_its_file_has_one_or_it_was_given_one() {
    assert!(sprint(json!({"id": "A", "state": "closed"})).stores_state());
    for stored in [
        json!({"id": "A", "state": 5}),
        json!({"id": "A", "state": null}),
    ] {
        assert!(!sprint(stored.clone()).stores_state(), "{stored}");
    }
    let mut started = sprint(json!({"id": "A"}));
    started.start(at(AT));
    assert!(started.stores_state());
    assert!(Sprint::planned(name("B")).stores_state());
}

#[test]
fn a_sprint_is_read_from_an_object_with_a_name_only() {
    for refused in [
        json!(null),
        json!("Alpha"),
        json!({}),
        json!({"id": 3}),
        json!({"id": "a;b"}),
    ] {
        assert!(
            serde_json::from_value::<Sprint>(refused.clone()).is_err(),
            "{refused}"
        );
    }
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
            full.due().map(Date::as_str),
            full.release().map(ReleaseId::as_str)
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
        json!(full)["report"],
        json!({"done": [], "carried": [], "added": []}),
        "a report's lists that aren't lists read as empty"
    );
    let bare = sprint(json!({"id": "S"}));
    assert_eq!((bare.goal(), bare.due()), (None, None));
    assert_eq!(bare.release(), None);
    assert_eq!([bare.started_at(), bare.ended_at()], [None; 2]);
    assert_eq!(json!(bare).get("report"), None);
}

#[test]
fn a_sprint_atm_wrote_is_written_back_byte_for_byte() {
    for text in [
        format!(
            r#"{{"id":"First","state":"closed","goal":"Ship","release":"1.0","due":"2026-12-01","start":"{AT}","end":"{AT}","report":{{"done":["T-1"],"carried":[],"added":[],"to":"backlog"}}}}"#
        ),
        r#"{"id":"A"}"#.into(),
    ] {
        let read = sprint(serde_json::from_str(&text).unwrap());
        assert_eq!(entry(&read), text);
    }
}

#[test]
fn a_malformed_field_reads_as_absent() {
    let text =
        r#"{"id":"A","goal":7,"release":"not a release","start":"a","due":"soon","custom":1}"#;
    let mut read = sprint(serde_json::from_str(text).unwrap());
    assert_eq!(
        (read.goal(), read.release(), read.started_at(), read.due()),
        (None, None, None, None)
    );
    assert_eq!(entry(&read), r#"{"id":"A"}"#);
    assert!(read.set_goal(Some("Ship".into())));
    assert!(!read.set_release(None), "it had no release it read");
}

fn sprints(stored: Value) -> Vec<Sprint> {
    serde_json::from_value(stored).unwrap()
}

#[test]
fn a_manual_order_is_read_written_and_absent_when_it_isnt_a_number() {
    let ordered = sprint(json!({"id": "A", "manual_order": 1.5}));
    assert_eq!(ordered.manual_order(), Some(ManualOrder::new(1.5)));
    assert_eq!(entry(&ordered), r#"{"id":"A","manual_order":1.5}"#);
    for odd in [json!("first"), json!(null), json!([1])] {
        let read = sprint(json!({"id": "A", "manual_order": odd}));
        assert_eq!(read.manual_order(), None, "{odd}");
    }
    let mut set = Sprint::planned(name("B"));
    set.set_manual_order(ManualOrder::new(2.0));
    assert_eq!(set.manual_order().map(ManualOrder::value), Some(2.0));
}

#[test]
fn a_sprint_put_after_another_goes_halfway_to_the_next_or_one_past_the_last() {
    let unordered = sprints(json!([{"id": "A"}, {"id": "B"}, {"id": "C"}]));
    assert_eq!(ManualOrder::after(&unordered, 0), ManualOrder::new(0.5));
    assert_eq!(ManualOrder::after(&unordered, 2), ManualOrder::new(3.0));
    let ordered =
        sprints(json!([{"id": "A", "manual_order": 0.5}, {"id": "B", "manual_order": 0.75}]));
    assert_eq!(ManualOrder::after(&ordered, 0), ManualOrder::new(0.625));
}

#[test]
fn a_sprint_of_an_order_goes_before_the_first_ordered_higher() {
    let held = sprints(json!([{"id": "A"}, {"id": "A2", "manual_order": 0.5}, {"id": "B"}]));
    for (order, at) in [
        (Some(0.25), 1),
        (Some(0.5), 2),
        (Some(0.75), 2),
        (Some(9.0), 3),
        (Some(-1.0), 0),
        (None, 3),
    ] {
        assert_eq!(
            place_for(&held, order.map(ManualOrder::new)),
            at,
            "{order:?}"
        );
    }
    assert_eq!(place_for::<Sprint>(&[], Some(ManualOrder::new(1.0))), 0);
}
