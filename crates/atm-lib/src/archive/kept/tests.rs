//! Why a finished task stays when the others are archived, each reason in the order it is asked, and the days kept
//! as Python writes them.

use serde_json::{Value, json};

use super::super::test_support::{OLD, RECENT, project, project_with};
use super::super::{ArchiveRequest, KeptTask, archive_finished};
use super::days_text;

fn kept(tasks: &Value, request: &ArchiveRequest) -> Vec<Value> {
    let mut p = project(tasks, &json!([]));
    archive_finished(
        &mut p,
        &ArchiveRequest {
            dry_run: true,
            ..request.clone()
        },
    )
    .unwrap()
    .kept
    .iter()
    .map(|k| json!(k))
    .collect()
}

#[test]
fn each_reason_a_finished_task_stays_is_named() {
    let tasks = json!([
        {"id": "T-1", "status": "done", "completed_at": OLD},
        {"id": "T-2", "status": "done", "completed_at": OLD, "pr": {"number": 7}},
        {"id": "T-3", "status": "done", "completed_at": OLD, "sprint_review": "pending"},
        {"id": "T-4", "status": "skipped", "skipped_at": RECENT},
        {"id": "T-5", "status": "todo"}
    ]);
    assert_eq!(
        kept(&tasks, &ArchiveRequest::default()),
        [
            json!({"id": "T-2", "reason": "in open PR #7"}),
            json!({"id": "T-3", "reason": "waiting for its sprint's review"}),
            json!({"id": "T-4", "reason": "finished in the last 14 days"}),
        ]
    );
}

#[test]
fn a_merged_pr_or_a_reviewed_sprint_no_longer_keeps_it() {
    let tasks = json!([
        {"id": "T-1", "status": "done", "completed_at": OLD, "pr": {"number": 7}, "merged_at": OLD},
        {"id": "T-2", "status": "done", "completed_at": OLD, "sprint_review": "reviewed"}
    ]);
    assert_eq!(
        kept(&tasks, &ArchiveRequest::default()),
        Vec::<Value>::new()
    );
}

#[test]
fn the_first_reason_that_holds_is_the_one_named() {
    let tasks = json!([{"id": "T-1", "status": "done", "completed_at": RECENT, "pr": {"number": 7}, "sprint_review": "pending"}]);
    assert_eq!(
        kept(&tasks, &ArchiveRequest::default()),
        [json!({"id": "T-1", "reason": "in open PR #7"})]
    );
}

#[test]
fn a_finished_task_without_a_finish_time_isnt_before_anything() {
    let request = ArchiveRequest {
        before: Some("2026-04-01".into()),
        keep_days: Some(0.0),
        ..ArchiveRequest::default()
    };
    assert_eq!(
        kept(&json!([{"id": "T-1", "status": "done"}]), &request),
        [json!({"id": "T-1", "reason": "finished on or after 2026-04-01"})]
    );
}

#[test]
fn the_days_kept_are_the_projects_or_those_asked_for() {
    let mut p = project_with(
        &json!([{"id": "T-1", "status": "done", "completed_at": "2026-04-25T00:00:00Z"}]),
        &json!([]),
        &json!({"archive": {"keep_days": 30}}),
    );
    let report = archive_finished(
        &mut p,
        &ArchiveRequest {
            dry_run: true,
            ..ArchiveRequest::default()
        },
    )
    .unwrap();
    assert_eq!(
        report.kept,
        [KeptTask {
            id: Some(super::super::test_support::task_id("T-1")),
            reason: "finished in the last 30 days".into()
        }]
    );
    let asked = ArchiveRequest {
        keep_days: Some(10.0),
        ..ArchiveRequest::default()
    };
    assert_eq!(
        kept(
            &json!([{"id": "T-1", "status": "done", "completed_at": "2026-04-25T00:00:00Z"}]),
            &asked
        ),
        [json!({"id": "T-1", "reason": "finished in the last 10.0 days"})]
    );
}

#[test]
fn the_days_kept_are_written_as_python_writes_them() {
    let days = |stored: Value, keep: Option<f64>| {
        days_text(
            &serde_json::from_value::<atm_common::ProjectRecord>(stored).unwrap(),
            keep,
        )
    };
    let none = || json!({"meta": {}});
    assert_eq!(days(none(), Some(3.0)), "3.0");
    assert_eq!(days(none(), Some(2.5)), "2.5");
    assert_eq!(
        days(json!({"meta": {"archive": {"keep_days": 7}}}), None),
        "7"
    );
    assert_eq!(
        days(json!({"meta": {"archive": {"keep_days": 1.5}}}), None),
        "1.5"
    );
    // The default, and a negative or missing setting: the default
    assert_eq!(days(none(), None), "14");
    assert_eq!(
        days(json!({"meta": {"archive": {"keep_days": -1}}}), None),
        "14"
    );
    assert_eq!(
        days(json!({"meta": {"archive": {"keep_days": "7"}}}), None),
        "14"
    );
}
