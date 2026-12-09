//! Tasks brought back from the archive: once each, in the order asked, the archive's count, those the next archive
//! would move straight back, and the two mistakes told apart.

use serde_json::json;

use super::super::test_support::{OLD, RECENT, archived_ids, meta, project, working_ids};
use super::unarchive_tasks;

#[test]
fn tasks_come_back_in_the_order_asked_and_the_old_finished_ones_are_named() {
    let mut p = project(
        &json!([{"id": "T-3", "status": "todo"}]),
        &json!([
            {"id": "T-1", "status": "done", "completed_at": OLD},
            {"id": "T-2", "status": "todo"},
            {"id": "T-4", "status": "done", "completed_at": RECENT},
            {"id": "T-5", "status": "done", "completed_at": OLD}
        ]),
    );
    let back = unarchive_tasks(&mut p, &["T-4".into(), "T-1".into(), "T-2".into()]).unwrap();
    assert_eq!(back.restored, ["T-4", "T-1", "T-2"]);
    // T-1 is finished and old: the next archive takes it back. T-4 is recent, T-2 open
    assert_eq!(back.moves_back, [json!("T-1")]);
    assert_eq!(
        working_ids(&p),
        [json!("T-3"), json!("T-4"), json!("T-1"), json!("T-2")]
    );
    assert_eq!(archived_ids(&p), [json!("T-5")]);
    assert_eq!(meta(&p)["archived"], json!(1));
}

#[test]
fn a_task_named_twice_comes_back_once() {
    let mut p = project(&json!([]), &json!([{"id": "T-1", "status": "todo"}]));
    let back = unarchive_tasks(&mut p, &["T-1".into(), "T-1".into()]).unwrap();
    assert_eq!(back.restored, ["T-1"]);
    assert_eq!(working_ids(&p), [json!("T-1")]);
    assert_eq!(meta(&p)["archived"], json!(0));
}

#[test]
fn the_last_archived_copy_of_a_task_comes_back_and_the_others_go() {
    let mut p = project(
        &json!([]),
        &json!([{"id": "T-1", "status": "done", "name": "first"}, {"id": "T-1", "status": "todo", "name": "last"}]),
    );
    unarchive_tasks(&mut p, &["T-1".into()]).unwrap();
    assert_eq!(
        p.store().get_task("T-1").unwrap().unwrap()["name"],
        json!("last")
    );
    assert_eq!(archived_ids(&p), Vec::<serde_json::Value>::new());
    assert_eq!(meta(&p)["archived"], json!(0));
}

#[test]
fn a_task_already_back_and_one_never_there_are_told_apart_and_nothing_changes() {
    let mut p = project(
        &json!([{"id": "T-3", "status": "todo"}]),
        &json!([{"id": "T-1", "status": "done"}]),
    );
    let error = unarchive_tasks(
        &mut p,
        &["T-1".into(), "T-3".into(), "T-9".into(), "T-8".into()],
    )
    .unwrap_err();
    assert_eq!(
        error.to_string(),
        "not in the archive: T-3 (already in tasks.json); T-9, T-8 (no such task)"
    );
    assert_eq!(working_ids(&p), [json!("T-3")]);
    assert_eq!(archived_ids(&p), [json!("T-1")]);
    let only_unknown = unarchive_tasks(&mut p, &["T-9".into()]).unwrap_err();
    assert_eq!(
        only_unknown.to_string(),
        "not in the archive: T-9 (no such task)"
    );
}

#[test]
fn a_task_in_both_files_is_already_back() {
    let mut p = project(
        &json!([{"id": "T-1", "status": "todo"}]),
        &json!([{"id": "T-1", "status": "done"}]),
    );
    assert_eq!(
        unarchive_tasks(&mut p, &["T-1".into()])
            .unwrap_err()
            .to_string(),
        "not in the archive: T-1 (already in tasks.json)"
    );
}
