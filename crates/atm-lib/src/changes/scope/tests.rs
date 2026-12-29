use atm_common::{ProjectRecord, Task, TaskId};
use serde_json::{Value, json};

use super::tasks_named;
use crate::changes::test_support::{held, project, project_read_by_name, tid};
use crate::project::Project;

fn task(id: &str, status: &str) -> Value {
    json!({"id": id, "name": id, "status": status})
}

fn by_name(tasks: &Value) -> Project {
    project_read_by_name(tasks, &json!([]), "claude:a", &json!({}))
}

fn ids(tasks: &[Task]) -> Vec<String> {
    let mut ids: Vec<String> = tasks
        .iter()
        .filter_map(|t| t.id().map(ToString::to_string))
        .collect();
    ids.sort();
    ids
}

fn read(p: &Project, named: &[&str]) -> (ProjectRecord, Vec<Task>) {
    let named: Vec<TaskId> = named.iter().map(|id| tid(id)).collect();
    tasks_named(p, &named, &p.local_record().read()).unwrap()
}

#[test]
fn a_change_to_one_task_reads_it_its_dependencies_and_the_tasks_naming_it_and_no_other() {
    let p = by_name(&json!([
        {"id": "T-1", "name": "a", "status": "todo", "dependencies": ["T-2"]},
        task("T-2", "done"),
        {"id": "T-3", "name": "c", "status": "todo", "dependencies": ["T-1"]},
        task("T-4", "todo"),
    ]));
    let (record, _) = read(&p, &["T-1"]);
    assert_eq!(ids(record.tasks()), ["T-1", "T-2", "T-3"]);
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
    assert_eq!(ids(read(&p, &["T-1"]).0.tasks()), ["T-1", "T-2"]);
}

#[test]
fn a_named_task_only_in_the_archive_is_read_as_archived() {
    let p = project_read_by_name(
        &json!([task("T-1", "todo")]),
        &json!([task("T-9", "done")]),
        "claude:a",
        &json!({}),
    );
    let (record, archived) = read(&p, &["T-1", "T-9"]);
    assert_eq!(ids(record.tasks()), ["T-1"]);
    assert_eq!(ids(&archived), ["T-9"]);
}

#[test]
fn a_store_keeping_an_archive_gives_every_task() {
    let p = project(
        &json!([
            task("T-1", "todo"),
            task("T-2", "todo"),
            task("T-3", "todo")
        ]),
        "claude:a",
    );
    assert_eq!(ids(read(&p, &["T-1"]).0.tasks()), ["T-1", "T-2", "T-3"]);
}
