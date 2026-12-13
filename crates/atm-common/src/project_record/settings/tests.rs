//! Each setting read as what it is and absent when the file has none or something else there, and each one set
//! leaving the others as they were.

use serde_json::{Value, json};

use super::super::test_support::{meta_of, record, with_meta};
use super::{DEFAULT_LEASE_MINUTES, MAX_LEASE_MINUTES};
use crate::project_info::{TrailerRule, Workflow, WorkflowType};
use crate::{Instant, ProjectKey, ProjectRecord, ProjectUid};

fn at(text: &str) -> Instant {
    Instant::parse(text).unwrap()
}

fn lease_of(given: &Value) -> f64 {
    with_meta(json!({"lease_minutes": given})).lease_minutes()
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < f64::EPSILON
}

fn key(text: &str) -> ProjectKey {
    ProjectKey::parse(text).unwrap()
}

#[test]
fn the_texts_are_read_and_absent_when_the_file_has_none_or_another_kind_of_value() {
    let full = with_meta(json!({
        "id": "ab12cd34", "project": "Atlas", "description": "Maps", "created": "2026-01-02T03:04:05Z"
    }));
    assert_eq!(
        (
            full.project_id().map(ProjectUid::as_str),
            full.project_name(),
            full.description(),
            full.created_at()
        ),
        (
            Some("ab12cd34"),
            Some("Atlas"),
            Some("Maps"),
            Some(at("2026-01-02T03:04:05Z"))
        )
    );
    for other in [
        record(json!({"tasks": []})),
        with_meta(json!({"id": 7, "project": ["Atlas"], "description": null, "created": 2026})),
        with_meta(json!({"id": "", "created": "2026-01-02"})),
        record(json!({"meta": "odd"})),
    ] {
        assert_eq!(
            (
                other.project_id(),
                other.project_name(),
                other.description(),
                other.created_at()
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
    let mut project = with_meta(json!({"project": "Atlas", "logo": 3, "key": "ATL"}));
    project.set_project_id(ProjectUid::parse("ab12cd34").unwrap());
    project.set_repository("https://example.com/a/b");
    project.set_logo("art/logo.svg");
    assert_eq!(
        serde_json::to_string(project.info()).unwrap(),
        r#"{"project":"Atlas","logo":"art/logo.svg","key":"ATL","id":"ab12cd34","repository":"https://example.com/a/b"}"#
    );
    let mut bare = record(json!({"tasks": []}));
    bare.set_project_id(ProjectUid::parse("ab12cd34").unwrap());
    assert_eq!(
        bare.project_id().map(ProjectUid::as_str),
        Some("ab12cd34"),
        "the settings are made"
    );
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
    assert_eq!(project.repository(), Some("https://example.com/old"));
    project.set_repository("https://example.com/new");
    assert_eq!(project.repository(), Some("https://example.com/new"));
}

#[test]
fn the_logo_is_the_path_the_file_names_until_it_is_unset() {
    let mut odd = with_meta(json!({"logo": 3}));
    assert_eq!(odd.logo(), None, "a number names no image");
    assert!(odd.unset_logo(), "what the file had there goes");
    assert_eq!(meta_of(&odd), json!({}));
    let mut project = with_meta(json!({}));
    project.set_logo("art/logo.svg");
    assert_eq!(project.logo(), Some("art/logo.svg"));
    assert!(project.unset_logo());
    assert!(!project.unset_logo(), "it names none now");
    assert_eq!(project.logo(), None);
    assert!(!record(json!({})).unset_logo());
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
    project.set_key(key("NEW"), &["ONE".into(), "OLD".into()]);
    assert_eq!(project.key(), Some(&key("NEW")));
    assert_eq!(project.key_history().collect::<Vec<_>>(), ["ONE", "OLD"]);
    project.set_key(key("NEW"), &[]);
    assert_eq!(meta_of(&project), json!({"key": "NEW"}));
    assert_eq!(record(json!({})).key_history().count(), 0);
    assert_eq!(
        with_meta(json!({"key_history": "ONE"}))
            .key_history()
            .count(),
        0,
        "a text is no list"
    );
    assert_eq!(
        with_meta(json!({"key": "x"})).key(),
        None,
        "a key is 3 to 6 letters and digits"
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
        meta_of(&project),
        json!({
            "next_number": 8, "next_id": 13, "archived": 4, "archived_at": "2026-12-09T10:00:00Z"
        })
    );
}

#[test]
fn the_days_a_finished_task_is_kept_are_the_number_as_the_file_writes_it() {
    for (days, text) in [(json!(7), "7"), (json!(7.0), "7.0"), (json!(0.5), "0.5")] {
        let project = with_meta(json!({"archive": {"keep_days": days}}));
        assert_eq!(
            project.keep_days().map(ToString::to_string).as_deref(),
            Some(text),
            "{days}"
        );
    }
    for none in [
        json!({}),
        json!({"archive": {}}),
        json!({"archive": 7}),
        json!({"archive": {"keep_days": "7"}}),
    ] {
        assert_eq!(with_meta(none.clone()).keep_days(), None, "{none}");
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
        assert_eq!(project.defines_label(&lbl(label)), defined, "{label}");
        assert_eq!(project.label_text(&lbl(label)), text, "{label}");
    }
    for none in [json!({}), json!({"labels": "ux"})] {
        let project = with_meta(none);
        assert!(!project.defines_label(&lbl("ux")));
        assert_eq!(project.label_text(&lbl("ux")), None);
    }
}

fn lbl(label: &str) -> crate::Label {
    crate::Label::parse(label).unwrap()
}

#[test]
fn a_label_dropped_leaves_the_others_and_the_last_one_takes_the_list_with_it() {
    let mut project = labeled();
    project.drop_label(&lbl("other"));
    assert_eq!(
        meta_of(&project),
        json!({"labels": ["ux", {"id": "api", "label": "The API"}, {"id": "docs"}, 4]}),
        "nothing dropped: the list as the file has it"
    );
    project.drop_label(&lbl("api"));
    assert_eq!(
        meta_of(&project),
        json!({"labels": ["ux", {"id": "docs"}]}),
        "an entry that is no label goes once the list changes"
    );
    let mut one = with_meta(json!({"labels": ["ux"], "key": "K"}));
    one.drop_label(&lbl("ux"));
    assert_eq!(meta_of(&one), json!({"key": "K"}));
}

#[test]
fn a_label_renamed_keeps_its_place_and_what_else_its_entry_says() {
    let mut project = with_meta(
        json!({"labels": ["ux", {"id": "api", "label": "The API", "x": 1}, {"id": "docs"}]}),
    );
    project.rename_label(&lbl("ux"), &lbl("design"));
    project.rename_label(&lbl("api"), &lbl("rest"));
    project.rename_label(&lbl("other"), &lbl("none"));
    assert_eq!(
        meta_of(&project),
        json!({"labels": ["design", {"id": "rest", "label": "The API", "x": 1}, {"id": "docs"}]})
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
        project.drop_label(&lbl("ux"));
        project.rename_label(&lbl("ux"), &lbl("design"));
        assert_eq!(serde_json::to_value(&project).unwrap(), stored);
    }
}

#[test]
fn a_deleted_task_leaves_its_tombstone_after_the_earlier_ones() {
    let mut project = with_meta(json!({"deleted": [{"id": "u0"}]}));
    let u1 = crate::TaskId::parse("u1").unwrap();
    let ada = crate::Actor::named("Ada");
    project.bury(Some(&u1), "ATM-1", at("2026-12-09T10:00:00Z"), &ada);
    assert_eq!(
        meta_of(&project),
        json!({"deleted": [
            {"id": "u0"},
            {"id": "u1", "key": "ATM-1", "at": "2026-12-09T10:00:00Z", "by": "Ada"}
        ]})
    );
    let mut first = record(json!({"tasks": []}));
    first.bury(None, "T-1", at("2026-12-09T10:00:00Z"), &ada);
    assert_eq!(
        meta_of(&first),
        json!({"deleted": [{"id": null, "key": "T-1", "at": "2026-12-09T10:00:00Z", "by": "Ada"}]})
    );
    let mut odd = with_meta(json!({"deleted": "all"}));
    odd.bury(Some(&u1), "ATM-1", Instant::EPOCH, &ada);
    assert_eq!(
        meta_of(&odd),
        json!({"deleted": [{"id": "u1", "key": "ATM-1", "at": "1970-01-01T00:00:00Z", "by": "Ada"}]}),
        "what isn't a list of them is replaced"
    );
}

#[test]
fn the_workflow_is_read_with_its_defaults_and_stored_as_given() {
    let mut project = record(json!({"tasks": []}));
    assert_eq!(project.info().workflow().unwrap(), None);
    assert_eq!(project.own_workflow(), None);
    let mut given = Workflow::default();
    given.set_kind(WorkflowType::Direct);
    project.set_workflow(given);
    assert_eq!(
        serde_json::to_value(project.own_workflow()).unwrap(),
        json!({"type": "direct"})
    );
    let read = project.info().workflow().unwrap().expect("a workflow");
    assert_eq!(
        serde_json::to_string(&read).unwrap(),
        r#"{"verify":true,"max_rounds":3,"commit_template":"feat({id}): {name}","type":"direct"}"#,
        "its defaults are filled in, first"
    );
    let unknown = with_meta(json!({"workflow": {"type": "rebase"}}));
    assert!(unknown.info().workflow().is_err());
    assert_eq!(
        with_meta(json!({"workflow": "direct"})).own_workflow(),
        None
    );
    let mut ruled = with_meta(json!({"workflow": {"type": "direct", "own": 1, "verify": false}}));
    let mut workflow = ruled.own_workflow().cloned().unwrap();
    workflow.set_trailers(Some(TrailerRule::Forbid));
    ruled.set_workflow(workflow);
    assert_eq!(
        serde_json::to_string(&ruled.info().workflow().unwrap()).unwrap(),
        r#"{"verify":false,"max_rounds":3,"commit_template":"feat({id}): {name}","type":"direct","own":1,"trailers":"forbid"}"#
    );
}
