use atm_lib::tasks::{Dependency, TaskDetails};
use serde_json::{Value, json};

use super::{render_task, task_row};
use crate::output::Palette;

fn view(task: Value) -> TaskDetails {
    let Value::Object(task) = task else {
        panic!("not a task: {task}")
    };
    TaskDetails {
        task: task.into(),
        archived: false,
        priority: "P2".into(),
        started_by: None,
        dependencies: Vec::new(),
        related: Vec::new(),
        duplicated_by: Vec::new(),
    }
}

fn render(v: &TaskDetails) -> String {
    render_task(v, &Palette::default())
}

#[test]
fn a_listed_tasks_row_has_its_key_twice_with_task_keys_and_its_pr_only_with_one() {
    let keyed = atm_common::Task::from_value(json!({
        "id": "u1", "key": "ATM-1", "name": "One", "status": "done", "sprint": "S1", "labels": ["api"],
        "pr": {"number": 3}, "merged_at": "2026-05-01T08:00:00Z"
    }))
    .unwrap();
    assert_eq!(
        serde_json::to_string(&task_row(&keyed, Some(atm_common::Kind::Done), "P1")).unwrap(),
        r#"{"id":"u1","label":"ATM-1","status":"done","kind":"done","sprint":"S1","priority":"P1","labels":["api"],"name":"One","pr":{"number":3},"merged_at":"2026-05-01T08:00:00Z","key":"ATM-1"}"#
    );
    // Before task keys, an unknown status and no name: no label or key, and nulls and empties where it has nothing
    let bare = atm_common::Task::from_value(json!({"id": "T-1", "status": "odd"})).unwrap();
    assert_eq!(
        task_row(&bare, None, "P2"),
        json!({"id": "T-1", "status": "odd", "kind": null, "sprint": null, "priority": "P2", "labels": [], "name": ""})
    );
}

#[test]
fn a_task_in_full_its_facts_in_a_column_then_its_description_and_notes() {
    let mut v = view(json!({
        "id": "T-1", "name": "One", "type": "feature", "status": "done", "labels": ["api"],
        "description": "First line.\nSecond line.", "started_at": "2026-05-01T08:00:00Z",
        "completed_at": "2026-05-01T08:30:00Z", "completed_by": "alice", "commit": "abc1234", "files": ["src/a.ts"],
        "notes": [{"at": "2026-05-01T08:30:00Z", "by": "alice", "kind": "outcome", "text": "Shipped"}]
    }));
    v.priority = "P1".into();
    v.started_by = Some("alice".into());
    assert_eq!(
        render(&v),
        "T-1  One\n  done · backlog · feature · P1\n\n  labels     api\n  files      src/a.ts\n  started    \
         2026-05-01T08:00:00Z by alice\n  completed  2026-05-01T08:30:00Z by alice\n  commit     abc1234\n\n  \
         description\n    First line.\n    Second line.\n\n  notes\n    2026-05-01T08:30:00Z  outcome  alice\n      \
         Shipped"
    );
}

#[test]
fn dependencies_resolution_and_relations_one_per_line() {
    let mut v = view(
        json!({"id": "T-2", "name": "Two", "type": "feature", "status": "skipped",
        "resolution": "duplicate", "duplicate_of": "T-1", "sprint": "S"}),
    );
    v.dependencies = vec![
        Dependency {
            id: "T-1".into(),
            status: Some("done".into()),
            archived: false,
        },
        Dependency {
            id: "T-0".into(),
            status: Some("done".into()),
            archived: true,
        },
        Dependency {
            id: "T-9".into(),
            status: None,
            archived: false,
        },
        // One whose status isn't text reads as none too
        Dependency {
            id: "T-8".into(),
            status: None,
            archived: false,
        },
    ];
    v.related = vec!["T-4".into(), "T-1".into()];
    v.duplicated_by = vec!["T-5".into()];
    assert_eq!(
        render(&v),
        "T-2  Two\n  skipped · S · feature · P2\n\n  depends on     T-1 (done)\n                 T-0 (done, archived)\n  \
         \x20              T-9 (missing)\n                 T-8 (missing)\n  resolution     duplicate (of T-1)\n  \
         related        T-4\n                 T-1\n  duplicated by  T-5"
    );
}

#[test]
fn an_archived_task_says_so_and_missing_fields_show_as_none() {
    let mut v = view(json!({"id": "T-1"}));
    v.archived = true;
    assert_eq!(render(&v), "T-1  \n  None · backlog · archived · None · P2");
}

#[test]
fn an_old_failure_shows_when_there_are_no_notes() {
    let v = view(
        json!({"id": "T-1", "name": "x", "status": "todo", "type": "bugfix",
        "last_failure": {"at": "2026-01-01T00:00:00Z", "reason": "tests failed"}}),
    );
    assert!(render(&v).ends_with("\n\n  last failure: 2026-01-01T00:00:00Z: tests failed"));
}

#[test]
fn a_text_where_a_list_belongs_is_no_list() {
    let v =
        view(json!({"id": "T-1", "name": "x", "status": "todo", "type": "docs", "files": "ab"}));
    assert!(
        !render(&v).contains("files"),
        "atm doctor says what is wrong with it"
    );
}
