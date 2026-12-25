use atm_common::{CoordinationRecord, TaskId};
use serde_json::{Value, json};

use super::TaskScope;
use crate::changes::test_support::{held, project, project_read_by_name, tid};
use crate::project::Project;

fn task(id: &str, status: &str) -> Value {
    json!({"id": id, "name": id, "status": status})
}

fn by_name(tasks: &Value) -> Project {
    project_read_by_name(tasks, &json!([]), "claude:a", &json!({}))
}

fn held_ids(scope: &TaskScope) -> Vec<String> {
    let mut ids: Vec<String> = scope
        .record
        .tasks()
        .iter()
        .filter_map(|t| t.id().map(ToString::to_string))
        .collect();
    ids.sort();
    ids
}

fn read(p: &Project, named: &[&str]) -> TaskScope {
    let named: Vec<TaskId> = named.iter().map(|id| tid(id)).collect();
    TaskScope::read(p, &named, &p.local_record().read()).unwrap()
}

#[test]
fn a_change_to_one_task_reads_it_its_dependencies_and_the_tasks_naming_it_and_no_other() {
    let p = by_name(&json!([
        {"id": "T-1", "name": "a", "status": "todo", "dependencies": ["T-2"]},
        task("T-2", "done"),
        {"id": "T-3", "name": "c", "status": "todo", "dependencies": ["T-1"]},
        task("T-4", "todo"),
    ]));
    let scope = read(&p, &["T-1"]);
    assert_eq!(held_ids(&scope), ["T-1", "T-2", "T-3"]);
    assert!(!scope.is_whole());
}

#[test]
fn the_tasks_the_clones_record_names_are_read_too() {
    let p = project_read_by_name(
        &json!([
            task("T-1", "todo"),
            task("T-2", "in_progress"),
            task("T-3", "todo")
        ]),
        &json!([]),
        "claude:a",
        &json!({"T-2": held("T-2", "claude:b", "main", -10)}),
    );
    assert_eq!(held_ids(&read(&p, &["T-1"])), ["T-1", "T-2"]);
}

#[test]
fn a_named_task_only_in_the_archive_is_held_as_archived() {
    let p = project_read_by_name(
        &json!([task("T-1", "todo")]),
        &json!([task("T-9", "done")]),
        "claude:a",
        &json!({}),
    );
    let scope = read(&p, &["T-1", "T-9"]);
    assert_eq!(held_ids(&scope), ["T-1"]);
    assert!(scope.archive.task(&tid("T-9")).is_some());
}

#[test]
fn a_store_that_reads_every_task_at_once_gives_the_whole_record() {
    let p = project(
        &json!([
            task("T-1", "todo"),
            task("T-2", "todo"),
            task("T-3", "todo")
        ]),
        "claude:a",
    );
    let scope = read(&p, &["T-1"]);
    assert_eq!(held_ids(&scope), ["T-1", "T-2", "T-3"]);
    assert!(scope.is_whole());
}

#[test]
fn every_task_holds_them_all_and_says_so() {
    let p = by_name(&json!([
        task("T-1", "todo"),
        task("T-2", "todo"),
        task("T-3", "todo")
    ]));
    let scope = TaskScope::every_task(&p).unwrap();
    assert_eq!(held_ids(&scope), ["T-1", "T-2", "T-3"]);
    assert!(scope.is_whole());
}

#[test]
fn the_change_set_holds_the_touched_tasks_that_changed_each_from_its_value_in_the_scope() {
    let p = by_name(&json!([
        task("T-1", "todo"),
        task("T-2", "todo"),
        task("T-3", "todo")
    ]));
    let scope = TaskScope::every_task(&p).unwrap();
    let mut work = scope.change_data(CoordinationRecord::default());
    let at = work
        .record
        .tasks()
        .iter()
        .position(|t| t.id() == Some(&tid("T-1")))
        .unwrap();
    work.tasks()[at].set_name("renamed");
    let changes = scope.changes(&work.record, &[tid("T-1"), tid("T-2"), tid("T-7")]);
    let updates = changes.updates();
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].id(), Some(&tid("T-1")));
    assert_eq!(json!(updates[0].before)["name"], "T-1");
    assert_eq!(json!(updates[0].after)["name"], "renamed");
}

fn removals(changes: &atm_db::ChangeSet) -> Vec<(String, atm_db::TaskPlace, bool)> {
    changes
        .removals()
        .iter()
        .map(|r| {
            let id = r.before.id().map(ToString::to_string).unwrap_or_default();
            (id, r.from, r.into_other.is_some())
        })
        .collect()
}

#[test]
fn a_task_gone_from_its_place_is_removed_and_one_in_the_other_place_moved_in_the_order_it_lands() {
    use atm_db::TaskPlace::{Archive, Working};
    let p = crate::changes::test_support::project_with(
        &json!([
            task("T-1", "todo"),
            task("T-2", "done"),
            task("T-3", "todo")
        ]),
        &json!([
            task("T-7", "done"),
            task("T-8", "done"),
            task("T-9", "done"),
            task("T-9", "todo")
        ]),
        &json!({}),
        &json!({}),
        "claude:a",
        "main",
    );
    let scope = TaskScope::every_task(&p).unwrap();
    let mut work = scope.change_data(CoordinationRecord::default());
    let take = |tasks: &mut Vec<atm_common::Task>, id: &str| {
        let at = tasks.iter().position(|t| t.id() == Some(&tid(id))).unwrap();
        tasks.remove(at)
    };
    take(work.tasks(), "T-1");
    let archived = take(work.tasks(), "T-2");
    let archive = work.archive().unwrap();
    archive.tasks_mut().push(archived);
    let eight = take(archive.tasks_mut(), "T-8");
    let seven = take(archive.tasks_mut(), "T-7");
    archive.tasks_mut().retain(|t| t.id() != Some(&tid("T-9")));
    work.tasks().extend([eight, seven]);
    let changes = scope.changes_of(&work);
    assert_eq!(
        removals(&changes),
        [
            ("T-2".into(), Working, true),
            ("T-1".into(), Working, false),
            ("T-8".into(), Archive, true),
            ("T-7".into(), Archive, true),
            ("T-9".into(), Archive, false),
        ]
    );
    assert!(changes.updates().is_empty() && changes.archived_updates().is_empty());
}
