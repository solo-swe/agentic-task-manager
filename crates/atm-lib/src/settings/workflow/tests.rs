//! The workflow: none until set, its type and what is given set, the rest kept, the trailer rule set or removed.

use serde_json::json;

use super::super::test_support::{meta, project_with};
use super::{WorkflowChange, get_workflow, set_workflow};

#[test]
fn a_project_has_no_workflow_until_one_is_set_with_its_defaults() {
    let mut p = project_with(&json!([]), &json!([]), &json!({}));
    assert_eq!(get_workflow(&p).unwrap(), None);
    let set = set_workflow(&mut p, Some("direct"), &WorkflowChange::default()).unwrap();
    assert_eq!(set["type"], "direct");
    assert_eq!(get_workflow(&p).unwrap().unwrap()["type"], "direct");
    assert_eq!(
        meta(&p)["workflow"],
        json!({"type": "direct"}),
        "only what was given is written"
    );
}

#[test]
fn what_is_given_is_set_and_the_rest_kept() {
    let mut p = project_with(
        &json!([]),
        &json!([]),
        &json!({"workflow": {"type": "direct", "base": "main"}}),
    );
    let change = WorkflowChange {
        verify: Some(false),
        max_rounds: Some(5),
        commit_template: Some("{id}: {name}".into()),
        ..WorkflowChange::default()
    };
    set_workflow(&mut p, Some("pull-request"), &change).unwrap();
    assert_eq!(
        meta(&p)["workflow"],
        json!({"type": "pull-request", "base": "main", "verify": false, "max_rounds": 5, "commit_template": "{id}: {name}"})
    );
    let based = WorkflowChange {
        base: Some("dev".into()),
        ..WorkflowChange::default()
    };
    set_workflow(&mut p, Some("pull-request"), &based).unwrap();
    assert_eq!(meta(&p)["workflow"]["base"], "dev");
}

#[test]
fn the_trailer_rule_is_forbid_require_with_its_lines_or_removed() {
    let mut p = project_with(&json!([]), &json!([]), &json!({}));
    let rule = |trailers: &str, lines: &[&str]| WorkflowChange {
        trailers: Some(trailers.into()),
        trailer: lines.iter().map(|l| (*l).to_owned()).collect(),
        ..WorkflowChange::default()
    };
    set_workflow(&mut p, Some("direct"), &rule("forbid", &[])).unwrap();
    assert_eq!(meta(&p)["workflow"]["trailers"], "forbid");
    set_workflow(
        &mut p,
        Some("direct"),
        &rule("require", &["Signed-off-by: me"]),
    )
    .unwrap();
    assert_eq!(
        meta(&p)["workflow"]["trailers"],
        json!({"require": ["Signed-off-by: me"]})
    );
    assert_eq!(
        set_workflow(&mut p, Some("direct"), &rule("require", &[]))
            .unwrap_err()
            .to_string(),
        "--trailers require needs at least one --trailer LINE"
    );
    set_workflow(&mut p, Some("direct"), &rule("none", &[])).unwrap();
    assert_eq!(meta(&p)["workflow"].get("trailers"), None);
}

#[test]
fn a_workflow_needs_a_type_atm_knows() {
    let mut p = project_with(&json!([]), &json!([]), &json!({}));
    for bad in [None, Some("trunk")] {
        assert_eq!(
            set_workflow(&mut p, bad, &WorkflowChange::default())
                .unwrap_err()
                .to_string(),
            "atm project workflow set needs a type: direct or pull-request"
        );
    }
    assert_eq!(meta(&p).get("workflow"), None);
}
