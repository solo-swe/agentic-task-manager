//! Each setting read as what it is and absent when the file has none or something else there, and each one set
//! leaving the others as they were.

use serde_json::{Value, json};

use super::super::test_support::with_meta;
use super::{DEFAULT_LEASE_MINUTES, MAX_LEASE_MINUTES};
use crate::{Instant, ProjectRecord};

fn at(text: &str) -> Instant {
    Instant::parse(text).unwrap()
}

fn record(stored: Value) -> ProjectRecord {
    ProjectRecord::from_value(stored).expect("a record")
}

fn lease_of(given: &Value) -> f64 {
    with_meta(json!({"lease_minutes": given})).lease_minutes()
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < f64::EPSILON
}

#[test]
fn the_texts_are_read_and_absent_when_the_file_has_none_or_another_kind_of_value() {
    let full = with_meta(json!({
        "id": "ab12cd34", "project": "Atlas", "description": "Maps", "created": "2026-01-02"
    }));
    assert_eq!(
        (
            full.project_id(),
            full.project_name(),
            full.description(),
            full.created()
        ),
        (
            Some("ab12cd34"),
            Some("Atlas"),
            Some("Maps"),
            Some("2026-01-02")
        )
    );
    for other in [
        record(json!({"tasks": []})),
        with_meta(json!({"id": 7, "project": ["Atlas"], "description": null, "created": 2026})),
        record(json!({"meta": "odd"})),
    ] {
        assert_eq!(
            (
                other.project_id(),
                other.project_name(),
                other.description(),
                other.created()
            ),
            (None, None, None, None)
        );
    }
}

#[test]
fn a_project_is_on_the_dashboard_unless_it_opted_out() {
    assert!(!with_meta(json!({"dashboard": {"listed": false}})).on_dashboard());
    for listed in [
        json!({}),
        json!({"dashboard": {}}),
        json!({"dashboard": {"listed": true}}),
        json!({"dashboard": {"listed": "false"}}),
        json!({"dashboard": false}),
    ] {
        assert!(with_meta(listed.clone()).on_dashboard(), "{listed}");
    }
    assert!(record(json!({"tasks": []})).on_dashboard());
}

#[test]
fn a_setting_written_keeps_the_others_and_their_order() {
    let mut project = with_meta(json!({"project": "Atlas", "key": "ATL"}));
    project.set_project_id("ab12cd34");
    project.set_repository("https://example.com/a/b");
    project.set_logo("art/logo.svg");
    assert_eq!(
        serde_json::to_string(project.stored_meta().unwrap()).unwrap(),
        r#"{"project":"Atlas","key":"ATL","id":"ab12cd34","repository":"https://example.com/a/b","logo":"art/logo.svg"}"#
    );
    let mut bare = record(json!({"tasks": []}));
    bare.set_project_id("ab12cd34");
    assert_eq!(bare.project_id(), Some("ab12cd34"), "the settings are made");
}

#[test]
fn the_repository_is_the_address_set_and_none_for_an_empty_one() {
    assert_eq!(record(json!({})).repository(), None);
    for empty in [json!(""), json!(null), json!(0), json!([])] {
        assert_eq!(
            with_meta(json!({"repository": empty})).repository(),
            None,
            "{empty}"
        );
    }
    let mut project = with_meta(json!({"repository": "https://example.com/old"}));
    assert_eq!(
        project.repository().as_deref(),
        Some("https://example.com/old")
    );
    project.set_repository("https://example.com/new");
    assert_eq!(
        project.repository().as_deref(),
        Some("https://example.com/new")
    );
}

#[test]
fn the_logo_is_what_the_file_says_until_it_is_unset() {
    let mut project = with_meta(json!({"logo": 3}));
    assert_eq!(project.logo(), Some(&json!(3)), "checked where it is read");
    project.set_logo("art/logo.svg");
    assert_eq!(project.logo(), Some(&json!("art/logo.svg")));
    assert!(project.unset_logo());
    assert!(!project.unset_logo(), "it names none now");
    assert_eq!(project.logo(), None);
}

#[test]
fn the_lease_is_the_projects_when_it_is_a_positive_number() {
    assert!(same(record(json!({})).lease_minutes(), 120.0));
    for (given, minutes) in [
        (json!(30), 30.0),
        (json!("15"), 15.0),
        (json!(" 45 "), 45.0),
        (json!(0.5), 0.5),
        (json!(true), 1.0),
    ] {
        assert!(same(lease_of(&given), minutes), "{given}");
    }
}

#[test]
fn a_lease_that_isnt_a_positive_number_is_the_default() {
    for given in [
        json!(0),
        json!("0"),
        json!(-1),
        json!("soon"),
        json!(null),
        json!([30]),
        json!(false),
        json!("inf"),
        json!("NaN"),
        json!("-inf"),
    ] {
        assert!(same(lease_of(&given), DEFAULT_LEASE_MINUTES), "{given}");
    }
}

#[test]
fn a_lease_is_a_year_at_most() {
    for huge in [json!(1e300), json!("1e300"), json!(MAX_LEASE_MINUTES * 2.0)] {
        assert!(same(lease_of(&huge), MAX_LEASE_MINUTES), "{huge}");
    }
}

#[test]
fn the_key_is_set_with_its_earlier_ones_and_no_list_is_kept_for_none() {
    let mut project = with_meta(json!({"key": "OLD", "key_history": ["ONE", 2, "TWO"]}));
    assert_eq!(project.key_history().collect::<Vec<_>>(), ["ONE", "TWO"]);
    project.set_key("NEW", &["ONE".into(), "OLD".into()]);
    assert_eq!(project.key(), Some("NEW"));
    assert_eq!(project.key_history().collect::<Vec<_>>(), ["ONE", "OLD"]);
    project.set_key("NEW", &[]);
    assert_eq!(project.stored_meta(), Some(&json!({"key": "NEW"})));
    assert_eq!(record(json!({})).key_history().count(), 0);
    assert_eq!(
        with_meta(json!({"key_history": "ONE"}))
            .key_history()
            .count(),
        0,
        "a text is no list"
    );
}

#[test]
fn the_counters_are_whole_numbers_or_absent() {
    let mut project = with_meta(json!({"next_number": 7, "next_id": 12}));
    assert_eq!(
        (project.next_number(), project.next_id()),
        (Some(7), Some(12))
    );
    for odd in [json!("7"), json!(7.5), json!(-1), json!(null)] {
        assert_eq!(
            with_meta(json!({"next_number": odd})).next_number(),
            None,
            "{odd}"
        );
    }
    for odd in [json!("7"), json!(7.5), json!(null)] {
        assert_eq!(with_meta(json!({"next_id": odd})).next_id(), None, "{odd}");
    }
    assert_eq!(
        with_meta(json!({"next_id": -3})).next_id(),
        Some(-3),
        "read as it is: the next ID is never behind the file's, whatever this says"
    );
    project.set_next_number(8);
    project.set_next_id(13);
    project.set_archived_count(4);
    project.set_archived_at(at("2026-12-09T10:00:00Z"));
    assert_eq!(
        project.stored_meta(),
        Some(&json!({
            "next_number": 8, "next_id": 13, "archived": 4, "archived_at": "2026-12-09T10:00:00Z"
        }))
    );
}

#[test]
fn the_days_a_finished_task_is_kept_are_read_as_the_file_says_them() {
    assert_eq!(
        with_meta(json!({"archive": {"keep_days": "7"}})).stored_keep_days(),
        Some(&json!("7"))
    );
    for none in [json!({}), json!({"archive": {}}), json!({"archive": 7})] {
        assert_eq!(with_meta(none.clone()).stored_keep_days(), None, "{none}");
    }
}

#[test]
fn a_file_has_phases_when_it_lists_some() {
    assert!(with_meta(json!({"phases": [{"id": 1}]})).has_phases());
    for none in [json!({}), json!({"phases": []}), json!({"phases": null})] {
        assert!(!with_meta(none.clone()).has_phases(), "{none}");
    }
}

fn labeled() -> ProjectRecord {
    with_meta(json!({"labels": ["ux", {"id": "api", "label": "The API"}, {"id": "docs"}, 4]}))
}

#[test]
fn a_label_is_defined_as_a_text_or_an_entry_and_has_the_text_its_entry_gives() {
    let project = labeled();
    for (label, defined, text) in [
        ("ux", true, None),
        ("api", true, Some("The API")),
        ("docs", true, None),
        ("other", false, None),
    ] {
        assert_eq!(project.defines_label(label), defined, "{label}");
        assert_eq!(project.label_text(label), text, "{label}");
    }
    for none in [json!({}), json!({"labels": "ux"})] {
        let project = with_meta(none);
        assert!(!project.defines_label("ux"));
        assert_eq!(project.label_text("ux"), None);
    }
}

#[test]
fn a_label_dropped_leaves_the_others_and_the_last_one_takes_the_list_with_it() {
    let mut project = labeled();
    project.drop_label("api");
    project.drop_label("other");
    assert_eq!(
        project.stored_meta(),
        Some(&json!({"labels": ["ux", {"id": "docs"}, 4]}))
    );
    let mut one = with_meta(json!({"labels": ["ux"], "key": "K"}));
    one.drop_label("ux");
    assert_eq!(one.stored_meta(), Some(&json!({"key": "K"})));
}

#[test]
fn a_label_renamed_keeps_its_place_and_what_else_its_entry_says() {
    let mut project = labeled();
    project.rename_label("ux", "design");
    project.rename_label("api", "rest");
    project.rename_label("other", "none");
    assert_eq!(
        project.stored_meta(),
        Some(&json!({"labels": ["design", {"id": "rest", "label": "The API"}, {"id": "docs"}, 4]}))
    );
}

#[test]
fn a_project_that_lists_no_labels_gets_no_list_for_a_drop_or_a_rename() {
    for stored in [
        json!({"tasks": []}),
        json!({"meta": {"key": "K"}}),
        json!({"meta": {"labels": "ux"}}),
    ] {
        let mut project = record(stored.clone());
        project.drop_label("ux");
        project.rename_label("ux", "design");
        assert_eq!(project.to_value(), stored);
    }
}

#[test]
fn a_deleted_task_leaves_its_tombstone_after_the_earlier_ones() {
    let mut project = with_meta(json!({"deleted": [{"id": "u0"}]}));
    project.bury(Some("u1"), "ATM-1", at("2026-12-09T10:00:00Z"), "Ada");
    assert_eq!(
        project.stored_meta(),
        Some(&json!({"deleted": [
            {"id": "u0"},
            {"id": "u1", "key": "ATM-1", "at": "2026-12-09T10:00:00Z", "by": "Ada"}
        ]}))
    );
    let mut first = record(json!({"tasks": []}));
    first.bury(None, "T-1", at("2026-12-09T10:00:00Z"), "Ada");
    assert_eq!(
        first.stored_meta(),
        Some(
            &json!({"deleted": [{"id": null, "key": "T-1", "at": "2026-12-09T10:00:00Z", "by": "Ada"}]})
        )
    );
    let mut odd = with_meta(json!({"deleted": "all"}));
    odd.bury(Some("u1"), "ATM-1", Instant::EPOCH, "Ada");
    assert_eq!(
        odd.stored_meta(),
        Some(
            &json!({"deleted": [{"id": "u1", "key": "ATM-1", "at": "1970-01-01T00:00:00Z", "by": "Ada"}]})
        ),
        "what isn't a list of them is replaced"
    );
}

#[test]
fn the_workflow_is_read_with_its_defaults_and_stored_as_given() {
    let mut project = record(json!({"tasks": []}));
    assert_eq!(project.workflow().unwrap(), None);
    assert!(project.stored_workflow().is_empty());
    let given = json!({"type": "direct"});
    project.set_workflow(given.as_object().unwrap().clone());
    assert_eq!(Value::Object(project.stored_workflow()), given);
    let read = project.workflow().unwrap().expect("a workflow");
    assert_eq!(read["type"], "direct");
    assert!(read.len() > 1, "its defaults are filled in: {read:?}");
    let unknown = with_meta(json!({"workflow": {"type": "rebase"}}));
    assert!(unknown.workflow().is_err());
    assert!(
        with_meta(json!({"workflow": "direct"}))
            .stored_workflow()
            .is_empty()
    );
}
