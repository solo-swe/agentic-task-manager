//! A workflow read by setting, its trailer rule a word or the lines required, its defaults filled in, and each
//! setting changed and written in its place.

use serde_json::{Value, json};

use super::{Branches, TrailerRule, Workflow, WorkflowType};

fn workflow(value: Value) -> Workflow {
    serde_json::from_value(value).unwrap()
}

fn text(workflow: &Workflow) -> String {
    serde_json::to_string(workflow).unwrap()
}

#[test]
fn a_type_is_named_and_parsed_by_its_name() {
    for kind in WorkflowType::ALL {
        assert_eq!(WorkflowType::parse(kind.as_str()), Some(kind));
        assert_eq!(json!(kind), json!(kind.as_str()));
    }
    assert_eq!(WorkflowType::parse("rebase"), None);
}

#[test]
fn a_trailer_rule_is_forbid_or_the_lines_required() {
    let rule = |value: Value| serde_json::from_value::<TrailerRule>(value);
    assert_eq!(rule(json!("forbid")).unwrap(), TrailerRule::Forbid);
    let TrailerRule::Require(lines) = rule(json!({"require": ["A: b"], "x": 1})).unwrap() else {
        panic!("lines")
    };
    assert_eq!(lines.lines(), ["A: b"]);
    for refused in [
        json!("allow"),
        json!({"require": [1]}),
        json!({"require": "A: b"}),
        json!({}),
        json!(3),
    ] {
        assert!(rule(refused.clone()).is_err(), "{refused}");
    }
    assert_eq!(json!(TrailerRule::Forbid), json!("forbid"));
    assert_eq!(
        json!(TrailerRule::require(vec!["A: b".into()])),
        json!({"require": ["A: b"]})
    );
}

#[test]
fn a_workflow_is_written_in_its_settings_order_with_what_it_reads() {
    for (stored, written) in [
        (r#"{"type":"direct"}"#, r#"{"type":"direct"}"#),
        (
            r#"{"base":"main","type":"pull-request","own":[1],"trailers":{"require":["A: b"],"why":"x"}}"#,
            r#"{"type":"pull-request","base":"main","trailers":{"require":["A: b"]}}"#,
        ),
        (
            r#"{"type":"rebase","verify":"yes","max_rounds":0,"trailers":"allow"}"#,
            r#"{"max_rounds":0}"#,
        ),
        ("{}", "{}"),
    ] {
        assert_eq!(
            text(&workflow(serde_json::from_str(stored).unwrap())),
            written,
            "{stored}"
        );
    }
}

#[test]
fn what_isnt_its_type_reads_as_absent() {
    let read = workflow(json!({
        "type": "rebase", "base": 3, "verify": "yes", "max_rounds": -1, "commit_template": [], "trailers": "allow",
        "shared": "yes"
    }));
    assert_eq!(
        (
            read.kind(),
            read.base(),
            read.verify(),
            read.max_rounds(),
            read.commit_template(),
            read.trailers()
        ),
        (None, None, None, None, None, None)
    );
    assert_eq!(read.shared(), None);
}

#[test]
fn its_defaults_are_filled_in_first_and_what_it_sets_kept() {
    let filled = workflow(json!({"type": "direct", "base": "main"})).with_defaults();
    assert_eq!(
        text(&filled),
        r#"{"type":"direct","base":"main","verify":true,"max_rounds":3,"commit_template":"feat({id}): {name}"}"#
    );
    let own = workflow(json!({"max_rounds": 5, "type": "direct", "verify": false})).with_defaults();
    assert_eq!(
        text(&own),
        r#"{"type":"direct","verify":false,"max_rounds":5,"commit_template":"feat({id}): {name}"}"#
    );
}

#[test]
fn a_setting_changed_is_written_in_its_place() {
    let mut read = workflow(json!({"base": "main", "type": "direct", "trailers": "forbid"}));
    read.set_base(&crate::BranchName::parse("dev").unwrap());
    read.set_kind(WorkflowType::PullRequest);
    read.set_verify(false);
    read.set_max_rounds(4);
    read.set_commit_template("fix({id})");
    assert_eq!(
        text(&read),
        r#"{"type":"pull-request","base":"dev","verify":false,"max_rounds":4,"commit_template":"fix({id})","trailers":"forbid"}"#
    );
    read.set_shared(true);
    assert_eq!(read.shared(), Some(true));
    assert!(text(&read).ends_with(r#""trailers":"forbid","shared":true}"#));
    read.set_trailers(None);
    assert_eq!(read.trailers(), None);
    assert!(!text(&read).contains("trailers"));
    read.set_trailers(Some(TrailerRule::require(vec!["A: b".into()])));
    assert!(text(&read).ends_with(r#""trailers":{"require":["A: b"]},"shared":true}"#));
    let mut refused = workflow(json!({"max_rounds": "x"}));
    refused.set_max_rounds(2);
    assert_eq!(
        text(&refused),
        r#"{"max_rounds":2}"#,
        "a value set replaces the file's"
    );
}

// ADR-018 §11.1: the branches setting absent, `shared`, `task` and malformed
#[test]
fn the_branches_setting_is_shared_unless_it_says_task() {
    for (case, stored, read, way) in [
        ("absent", json!({}), None, Branches::Shared),
        (
            "shared",
            json!({"branches": "shared"}),
            Some(Branches::Shared),
            Branches::Shared,
        ),
        (
            "task",
            json!({"branches": "task"}),
            Some(Branches::Task),
            Branches::Task,
        ),
        (
            "an unknown word",
            json!({"branches": "feature"}),
            None,
            Branches::Shared,
        ),
        (
            "not a word",
            json!({"branches": true}),
            None,
            Branches::Shared,
        ),
        ("null", json!({"branches": null}), None, Branches::Shared),
    ] {
        let workflow = workflow(stored.clone());
        assert_eq!(workflow.branches(), read, "{case}");
        assert_eq!(workflow.branches_or_default(), way, "{case}");
    }
}

#[test]
fn a_way_of_branching_is_named_and_parsed_by_its_name_and_set_in_its_place() {
    for way in Branches::ALL {
        assert_eq!(Branches::parse(way.as_str()), Some(way));
        assert_eq!(json!(way), json!(way.as_str()));
    }
    assert_eq!(Branches::parse("feature"), None);
    assert_eq!(Branches::default(), Branches::Shared);
    let mut read = workflow(json!({"branches": "x", "type": "direct"}));
    read.set_branches(Branches::Task);
    assert_eq!(text(&read), r#"{"type":"direct","branches":"task"}"#);
    let mut new = workflow(json!({"type": "direct"}));
    new.set_branches(Branches::Shared);
    assert_eq!(text(&new), r#"{"type":"direct","branches":"shared"}"#);
}

#[test]
fn a_base_that_isnt_one_is_refused_by_the_rule() {
    assert_eq!(
        super::base_refusal().to_string(),
        format!("meta.workflow.base must be {}", super::BASE_BRANCH_RULE)
    );
}
