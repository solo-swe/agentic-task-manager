//! The workflow: none until set, its type and what is given set, the rest kept, the trailer rule set or removed.

use atm_common::project_info::{Branches, WorkflowType};
use serde_json::json;

use super::super::test_support::{meta, project_with, shared_only};
use super::{WorkflowChange, get_workflow, set_workflow};

#[test]
fn a_project_has_no_workflow_until_one_is_set_with_its_defaults() {
    let mut p = project_with(&json!([]), &json!([]), &json!({}));
    assert_eq!(get_workflow(&p).unwrap(), None);
    let set = set_workflow(&mut p, Some("direct"), &WorkflowChange::default()).unwrap();
    assert_eq!(set.kind(), Some(WorkflowType::Direct));
    assert_eq!(
        json!(get_workflow(&p).unwrap()),
        json!({"verify": true, "max_rounds": 3, "commit_template": "feat({id}): {name}", "type": "direct"}),
        "with its defaults"
    );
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
        shared: Some(true),
        branches: Some(Branches::Task),
        ..WorkflowChange::default()
    };
    let set = set_workflow(&mut p, Some("pull-request"), &change).unwrap();
    assert_eq!(set.branches_or_default(), Branches::Task);
    assert_eq!(
        meta(&p)["workflow"],
        json!({"type": "pull-request", "base": "main", "verify": false, "max_rounds": 5, "commit_template": "{id}: {name}", "shared": true, "branches": "task"})
    );
    // Back to the shared branch: written, not removed, so the choice shows
    let shared = WorkflowChange {
        branches: Some(Branches::Shared),
        ..WorkflowChange::default()
    };
    set_workflow(&mut p, Some("pull-request"), &shared).unwrap();
    assert_eq!(meta(&p)["workflow"]["branches"], "shared");
    let based = WorkflowChange {
        base: Some(atm_common::BranchName::parse("dev").unwrap()),
        ..WorkflowChange::default()
    };
    set_workflow(&mut p, Some("pull-request"), &based).unwrap();
    assert_eq!(meta(&p)["workflow"]["base"], "dev");
}

#[test]
fn a_branch_per_task_is_refused_where_the_store_keeps_the_shared_branch_only_and_nothing_written() {
    let before = json!({"workflow": {"type": "direct"}});
    let mut p = shared_only(&before);
    let task = WorkflowChange {
        branches: Some(Branches::Task),
        verify: Some(false),
        ..WorkflowChange::default()
    };
    let refused = set_workflow(&mut p, Some("direct"), &task).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "--branches task can't be set: its tasks are kept with the work"
    );
    assert_eq!(meta(&p)["workflow"], before["workflow"], "nothing written");
    // The shared branch, and the rest, are set as ever
    let shared = WorkflowChange {
        branches: Some(Branches::Shared),
        verify: Some(false),
        ..WorkflowChange::default()
    };
    set_workflow(&mut p, Some("direct"), &shared).unwrap();
    assert_eq!(
        meta(&p)["workflow"],
        json!({"type": "direct", "verify": false, "branches": "shared"})
    );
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

#[test]
fn rounds_that_arent_a_positive_whole_number_are_refused_and_nothing_written() {
    let mut p = project_with(&json!([]), &json!([]), &json!({}));
    for rounds in [-1, 0] {
        let change = WorkflowChange {
            max_rounds: Some(rounds),
            ..WorkflowChange::default()
        };
        assert_eq!(
            set_workflow(&mut p, Some("direct"), &change)
                .unwrap_err()
                .to_string(),
            "meta.workflow.max_rounds must be a positive whole number",
            "{rounds}"
        );
    }
    assert_eq!(meta(&p).get("workflow"), None);
}

#[test]
fn a_workflow_set_keeps_what_it_isnt_given() {
    let mut p = project_with(
        &json!([]),
        &json!([]),
        &json!({"workflow": {"type": "direct", "verify": true, "max_rounds": 2}}),
    );
    let change = WorkflowChange {
        verify: Some(false),
        ..WorkflowChange::default()
    };
    set_workflow(&mut p, Some("pull-request"), &change).unwrap();
    assert_eq!(
        serde_json::to_string(&meta(&p)["workflow"]).unwrap(),
        r#"{"type":"pull-request","verify":false,"max_rounds":2}"#
    );
}
