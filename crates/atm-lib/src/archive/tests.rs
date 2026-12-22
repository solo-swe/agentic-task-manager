//! An archive: which finished tasks move, narrowed by sprint, date and days kept, what it writes in both files, a dry
//! run, and tasks found in both files. Why the others stay is `kept`'s.

use atm_common::Error;
use serde_json::json;

use super::test_support::{
    OLD, RECENT, archived_ids, ids, meta, project, project_needing_no_archive, project_with,
    task_id, working_ids,
};

fn sprint(name: &str) -> atm_common::SprintId {
    atm_common::SprintId::parse(name).unwrap()
}
use super::{ArchiveRequest, archive_finished, parse_before};

fn dry() -> ArchiveRequest {
    ArchiveRequest {
        dry_run: true,
        ..ArchiveRequest::default()
    }
}

#[test]
fn finished_old_tasks_move_with_the_next_id_and_the_count_written() {
    let mut p = project(
        &json!([
            {"id": "T-001", "status": "done", "completed_at": OLD},
            {"id": "T-002", "status": "skipped", "skipped_at": OLD},
            {"id": "T-003", "status": "done", "completed_at": RECENT},
            {"id": "T-004", "status": "todo"}
        ]),
        &json!([{"id": "T-000", "status": "done"}]),
    );
    let done = archive_finished(&mut p, &ArchiveRequest::default()).unwrap();
    assert_eq!(done.moved, ids(&["T-001", "T-002"]));
    assert_eq!(working_ids(&p), ids(&["T-003", "T-004"]));
    assert_eq!(archived_ids(&p), ids(&["T-000", "T-001", "T-002"]));
    let meta = meta(&p);
    // New IDs never come back to an archived one
    assert_eq!(meta["next_id"], json!(5));
    assert_eq!(meta["archived"], json!(3));
}

#[test]
fn a_dry_run_says_what_would_move_and_changes_nothing() {
    let mut p = project(
        &json!([{"id": "T-1", "status": "done", "completed_at": OLD}, {"id": "T-2", "status": "todo"}]),
        &json!([{"id": "T-2", "status": "done"}]),
    );
    let before = p.store().record().unwrap().clone();
    let report = archive_finished(&mut p, &dry()).unwrap();
    assert_eq!(report.moved, ids(&["T-1"]));
    assert_eq!(report.duplicates_dropped, ids(&["T-2"]));
    assert_eq!(p.store().record().unwrap(), &before);
    assert_eq!(archived_ids(&p), ids(&["T-2"]));
}

/// ATM-1083: a project whose store needs no archive refuses to archive or unarchive, dry run too, saying why, and
/// nothing changes
#[test]
fn a_project_needing_no_archive_refuses_both_saying_why() {
    let mut p = project_needing_no_archive(&json!([
        {"id": "T-1", "status": "done", "completed_at": OLD},
        {"id": "T-2", "status": "todo"}
    ]));
    let before = p.store().record().unwrap().clone();
    for request in [dry(), ArchiveRequest::default()] {
        let refused = archive_finished(&mut p, &request).unwrap_err();
        assert_eq!(refused.to_string(), "no archive here");
    }
    let refused = super::unarchive_tasks(&mut p, &[task_id("T-1")]).unwrap_err();
    assert_eq!(refused.to_string(), "no archive here");
    assert_eq!(p.store().record().unwrap(), &before);
}

#[test]
fn nothing_to_archive_changes_nothing() {
    let mut p = project(&json!([{"id": "T-1", "status": "todo"}]), &json!([]));
    let before = p.store().record().unwrap().clone();
    let result = archive_finished(&mut p, &ArchiveRequest::default()).unwrap();
    assert_eq!(
        (result.moved, result.duplicates_dropped, result.kept),
        (vec![], vec![], vec![])
    );
    assert_eq!(p.store().record().unwrap(), &before);
}

#[test]
fn a_task_in_both_files_keeps_its_working_copy() {
    let mut p = project(
        &json!([{"id": "T-1", "status": "todo", "name": "working"}]),
        &json!([{"id": "T-1", "status": "done", "name": "archived"}, {"id": "T-0", "status": "done"}]),
    );
    let result = archive_finished(&mut p, &ArchiveRequest::default()).unwrap();
    assert_eq!(
        (result.moved, result.duplicates_dropped),
        (vec![], ids(&["T-1"]))
    );
    assert_eq!(archived_ids(&p), ids(&["T-0"]));
    assert_eq!(
        p.store().get_task(&task_id("T-1")).unwrap().unwrap().name(),
        Some("working")
    );
    assert_eq!(meta(&p)["archived"], json!(1));
}

#[test]
fn sprint_narrows_the_archive_to_the_sprints_chosen_by_name_in_any_case() {
    let mut p = project_with(
        &json!([
            {"id": "T-1", "status": "done", "completed_at": OLD, "sprint": "A"},
            {"id": "T-2", "status": "done", "completed_at": OLD, "sprint": "B"},
            {"id": "T-3", "status": "done", "completed_at": OLD},
            {"id": "T-4", "status": "done", "completed_at": OLD, "sprint": "C"}
        ]),
        &json!([]),
        &json!({"sprints": [{"id": "A", "state": "closed"}, {"id": "B"}, {"id": "C"}]}),
    );
    let request = ArchiveRequest {
        sprints: vec![sprint("a"), sprint("C")],
        ..ArchiveRequest::default()
    };
    let result = archive_finished(&mut p, &request).unwrap();
    assert_eq!(result.moved, ids(&["T-1", "T-4"]));
    assert_eq!(
        json!(result.kept),
        json!([
            {"id": "T-2", "reason": "not in the sprints chosen"},
            {"id": "T-3", "reason": "not in the sprints chosen"}
        ])
    );
    let unknown = ArchiveRequest {
        sprints: vec![sprint("Z")],
        ..ArchiveRequest::default()
    };
    let error = archive_finished(&mut p, &unknown).unwrap_err();
    assert_eq!(
        (error.to_string(), error.code()),
        ("no sprint 'Z'".into(), 2)
    );
}

#[test]
fn before_and_keep_days_narrow_it_and_a_bad_date_is_refused() {
    let mut p = project(
        &json!([
            {"id": "T-1", "status": "done", "completed_at": "2026-03-01T00:00:00Z"},
            {"id": "T-2", "status": "done", "completed_at": "2026-04-20T00:00:00Z"}
        ]),
        &json!([]),
    );
    let request = ArchiveRequest {
        before: Some("2026-04-01".into()),
        keep_days: Some(0.0),
        dry_run: true,
        ..ArchiveRequest::default()
    };
    let result = archive_finished(&mut p, &request).unwrap();
    assert_eq!(result.moved, ids(&["T-1"]));
    // Without --before, keeping no days: both
    let all = ArchiveRequest {
        keep_days: Some(0.0),
        dry_run: true,
        ..ArchiveRequest::default()
    };
    assert_eq!(
        archive_finished(&mut p, &all).unwrap().moved,
        ids(&["T-1", "T-2"])
    );
    let bad = ArchiveRequest {
        before: Some("April".into()),
        ..ArchiveRequest::default()
    };
    assert_eq!(
        archive_finished(&mut p, &bad).unwrap_err(),
        Error::Invalid("--before April: use a date like 2026-05-01".into())
    );
}

#[test]
fn in_a_keys_file_the_next_number_never_comes_back_to_an_archived_one() {
    let uuid = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8091";
    let mut p = project_with(
        &json!([{"id": uuid, "number": 9, "key_final": true, "status": "done", "completed_at": OLD}]),
        &json!([]),
        &json!({"format": 2, "key": "ATM", "next_number": 3}),
    );
    archive_finished(&mut p, &ArchiveRequest::default()).unwrap();
    let meta = meta(&p);
    assert_eq!(meta["next_number"], json!(10));
    assert_eq!(meta.get("next_id"), None);
}

#[test]
fn a_task_stored_without_an_id_is_reported_as_none() {
    // The schema refuses one, but a file edited by hand can hold it: it moves, and is reported without an ID
    let mut p = project(
        &json!([{"status": "done", "completed_at": OLD}, {"id": "T-2", "status": "todo"}]),
        &json!([]),
    );
    let report = archive_finished(&mut p, &dry()).unwrap();
    assert_eq!(report.moved, [None]);
}

#[test]
fn before_is_a_date_or_a_full_time() {
    assert_eq!(parse_before(None).unwrap(), None);
    assert_eq!(parse_before(Some("")).unwrap(), None);
    assert_eq!(
        parse_before(Some("2026-04-01")).unwrap(),
        parse_before(Some("2026-04-01T00:00:00Z")).unwrap()
    );
    assert_eq!(
        parse_before(Some("2026-04-01T12:00:00Z")).unwrap(),
        atm_common::Instant::parse("2026-04-01T12:00:00Z")
    );
    for bad in ["2026-13-01", "2026-04-01Tnoon", "yesterday"] {
        assert!(
            matches!(parse_before(Some(bad)), Err(Error::Invalid(_))),
            "{bad}"
        );
    }
}
