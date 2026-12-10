//! One task's checks: its ID and required fields, the vocabularies, its lists, sprint and release, its dependencies,
//! labels and components, each problem as the error or warning it is named by.

use std::collections::HashSet;

use atm_common::ForeignReference;
use atm_common::rules::ForeignDependency;
use serde_json::{Value, json};

use super::super::test_support::{typed_task, vocabulary};
use super::check_task;

/// Another project's task the lookups find: `found`'s, in progress there
const FOUND: &str = "found:0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";

/// The errors and warnings for task `id` with `fields`, in a project with `meta`, whose tasks are `known`; of other
/// projects' tasks, only [`FOUND`] is found
fn checked(meta: &Value, id: &str, fields: &Value, known: &[&str]) -> (Vec<String>, Vec<String>) {
    let known: HashSet<String> = known.iter().map(|k| (*k).to_owned()).collect();
    let (mut errors, mut warnings) = (Vec::new(), Vec::new());
    let foreign = |other: &ForeignReference| {
        (other.to_string() == FOUND).then(|| ForeignDependency {
            met: false,
            status: Some("in_progress".into()),
        })
    };
    let task = typed_task(id, fields);
    check_task(
        &vocabulary(meta),
        (id, &task, &task.malformed_fields()),
        &known,
        &foreign,
        None,
        false,
        &mut errors,
        &mut warnings,
    );
    (errors, warnings)
}

fn errors(fields: &Value) -> Vec<String> {
    checked(&json!({}), "T-1", fields, &["T-1"]).0
}

#[test]
fn a_well_formed_task_has_nothing_to_say() {
    assert_eq!(
        checked(
            &json!({}),
            "T-1",
            &json!({"priority": "P1", "labels": ["ux"]}),
            &["T-1"]
        ),
        (Vec::new(), Vec::new())
    );
}

#[test]
fn an_id_is_checked_for_its_characters() {
    for bad in ["-x", "a b", &"x".repeat(65)] {
        assert_eq!(
            checked(&json!({}), bad, &json!({}), &[]).0,
            [format!(
                "'{bad}': an ID is letters, digits, '.', '_' and '-', at most 64, not starting with '-'"
            )]
        );
    }
}

/// One atm can't read is the typed report's to name
#[test]
fn it_needs_a_name_type_and_status() {
    assert_eq!(
        errors(&json!({"name": null, "type": null, "status": null})),
        [
            "T-1: needs a 'name' (a string)",
            "T-1: needs a 'type' (a string)",
            "T-1: needs a 'status' (a string)",
        ]
    );
    assert_eq!(
        errors(&json!({"name": 3, "type": [], "status": ["todo"]})),
        Vec::<String>::new()
    );
}

#[test]
fn an_unknown_status_is_an_error_and_an_unknown_type_or_priority_a_warning() {
    let (errors, warnings) = checked(
        &json!({}),
        "T-1",
        &json!({"status": "nope", "type": "odd", "priority": "P9"}),
        &["T-1"],
    );
    assert_eq!(
        errors,
        ["T-1: the status 'nope' is not one of the project's statuses"]
    );
    assert_eq!(
        warnings,
        [
            "T-1: the type 'odd' is not one of the project's types",
            "T-1: the priority 'P9' is not one of the project's priorities",
        ]
    );
    // The project's own vocabularies, not the defaults
    let meta =
        json!({"types": [{"id": "odd"}], "priorities": [{"id": "P9"}], "default_priority": "P9"});
    assert_eq!(
        checked(
            &meta,
            "T-1",
            &json!({"type": "odd", "priority": "P9"}),
            &["T-1"]
        ),
        (Vec::new(), Vec::new())
    );
}

/// What atm can't read of them is the typed report's to name; what it can is checked
#[test]
fn values_of_the_wrong_type_are_left_to_the_typed_report() {
    for key in [
        "dependencies",
        "files",
        "labels",
        "requirements",
        "use_cases",
        "related",
        "sprint",
        "release",
        "priority",
        "resolution",
        "duplicate_of",
        "sprint_history",
    ] {
        for bad in [json!([1]), json!({"a": 1}), json!(5)] {
            assert_eq!(
                checked(&json!({}), "T-1", &json!({key: bad}), &["T-1"]),
                (Vec::new(), Vec::new()),
                "{key}: {bad}"
            );
        }
    }
    assert_eq!(
        errors(&json!({"labels": ["ok", 5, "Bad"]})),
        ["T-1: the label 'Bad' isn't lowercase letters, digits, - and _"]
    );
}

#[test]
fn a_sprint_a_release_or_a_sprint_history_must_be_the_projects() {
    let meta = json!({"sprints": [{"id": "S1"}], "releases": [{"id": "1.0"}]});
    let errors = |fields: &Value| checked(&meta, "T-1", fields, &["T-1"]).0;
    assert_eq!(
        errors(
            &json!({"sprint": "S1", "release": "1.0", "sprint_history": [{"sprint": "S1", "from": "x"}]})
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        errors(&json!({"sprint": "S9", "release": "2.0"})),
        [
            "T-1: the sprint 'S9' is not one of meta.sprints",
            "T-1: the release '2.0' is not one of meta.releases",
        ]
    );
    // An entry naming no sprint, or none atm can read (an entry's own fields aren't named one by one)
    for history in [json!([{"from": "x"}]), json!([{"sprint": 1}])] {
        assert_eq!(
            errors(&json!({"sprint_history": history})),
            ["T-1: \"sprint_history\" must be a list of {\"sprint\", \"from\", \"to\"}"],
            "{history}"
        );
    }
}

#[test]
fn a_label_is_lowercase_letters_digits_dashes_and_underscores() {
    assert_eq!(
        errors(&json!({"labels": ["ok-1_x", "Bad", "a b"]})),
        [
            "T-1: the label 'Bad' isn't lowercase letters, digits, - and _",
            "T-1: the label 'a b' isn't lowercase letters, digits, - and _",
        ]
    );
}

#[test]
fn a_dependency_must_exist_here_or_is_warned_about_in_another_project() {
    let (errors, warnings) = checked(
        &json!({}),
        "T-1",
        &json!({"dependencies": ["T-0", "T-9", FOUND, "other:0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b"]}),
        &["T-0", "T-1"],
    );
    assert_eq!(errors, ["T-1: depends on T-9, which doesn't exist"]);
    // Another project's task that is found is fine, done or not; one that can't be found counts as not done
    assert_eq!(
        warnings,
        [
            "T-1: depends on other:0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b, another project's task that can't be found \
          (its project not registered, or the task gone); it counts as not done"
        ]
    );
}

#[test]
fn files_matching_no_component_are_warned_about_only_in_a_project_with_components() {
    let components = json!({"components": [{"id": "cli", "paths": ["cli/**"]}]});
    let warnings = |meta: &Value, fields: &Value| checked(meta, "T-1", fields, &["T-1"]).1;
    assert_eq!(
        warnings(&components, &json!({"files": ["docs/x.md"]})),
        ["T-1: its files match no component (meta.components' paths)"]
    );
    for fine in [
        json!({"files": ["cli/a.rs"]}),
        json!({}),
        json!({"files": []}),
    ] {
        assert_eq!(warnings(&components, &fine), Vec::<String>::new(), "{fine}");
    }
    assert_eq!(
        warnings(&json!({}), &json!({"files": ["docs/x.md"]})),
        Vec::<String>::new()
    );
}

#[test]
fn a_tasks_resolution_is_checked_with_it() {
    assert_eq!(
        errors(&json!({"resolution": "obsolete"})),
        ["T-1: has a resolution (obsolete) but isn't done or skipped"]
    );
}
