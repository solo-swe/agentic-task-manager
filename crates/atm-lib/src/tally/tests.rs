use atm_common::Task;
use atm_db::MemoryStore;
use serde_json::{Value, json};

use super::task_tallies;
use crate::runtime::MemoryRuntime;

fn tasks(list: &Value) -> Vec<Task> {
    serde_json::from_value(list.clone()).expect("tasks")
}

fn tallies(working: &Value, archive: &Value, meta: &Value) -> Value {
    let store = MemoryStore::new(
        tasks(working),
        tasks(archive),
        meta.as_object().expect("meta"),
    )
    .expect("a store");
    json!(task_tallies(&MemoryRuntime::of(store).open("p1")).expect("tallies"))
}

/// No tasks: nothing counted and nothing offered, the archive's too
#[test]
fn an_empty_project_tallies_nothing() {
    let empty = json!({
        "tasks": 0, "sprints": [],
        "values": {"release": [], "component": [], "type": [], "status": [], "priority": [], "label": [],
                   "agent": [], "stage": []}
    });
    assert_eq!(
        tallies(&json!([]), &json!([]), &json!({})),
        json!({"working": empty, "archived": empty})
    );
}

/// Each sprint's tasks by kind, the backlog last, a closed sprint's open ones as its leftovers; the archive apart
#[test]
fn the_tasks_are_counted_by_sprint_and_kind_and_the_archive_apart() {
    let t = tallies(
        &json!([
            {"id": "T-1", "status": "todo", "sprint": "Now"},
            {"id": "T-2", "status": "in_progress", "sprint": "Now"},
            {"id": "T-3", "status": "done", "sprint": "Now"},
            {"id": "T-4", "status": "todo", "sprint": "Old"},
            {"id": "T-5", "status": "done", "sprint": "Old"},
            {"id": "T-6", "status": "todo"},
            {"id": "T-7", "status": "nonsense"}
        ]),
        &json!([{"id": "T-0", "status": "done", "sprint": "Old"}]),
        &json!({"sprints": [{"id": "Old", "state": "closed"}, {"id": "Now", "state": "active"}]}),
    );
    let sprint = |list: &str, i: usize| t[list]["sprints"][i].clone();
    let kinds = |todo: u32, active: u32, done: u32| json!({"todo": todo, "active": active, "review": 0, "blocked": 0, "done": done, "skipped": 0});
    assert_eq!(t["working"]["tasks"], 7);
    assert_eq!(
        sprint("working", 0),
        json!({"sprint": "Now", "tasks": 3, "open_in_closed": 0, "kinds": kinds(1, 1, 1)})
    );
    assert_eq!(
        sprint("working", 1),
        json!({"sprint": "Old", "tasks": 2, "open_in_closed": 1, "kinds": kinds(1, 0, 1)})
    );
    // A status without a kind counts as to do
    assert_eq!(
        sprint("working", 2),
        json!({"sprint": null, "tasks": 2, "open_in_closed": 0, "kinds": kinds(2, 0, 0)})
    );
    assert_eq!(t["working"]["sprints"].as_array().map(Vec::len), Some(3));
    assert_eq!(t["archived"]["tasks"], 1);
    assert_eq!(
        t["archived"]["sprints"],
        json!([{"sprint": "Old", "tasks": 1, "open_in_closed": 0, "kinds": kinds(0, 0, 1)}])
    );
}

/// Each filter's values once, by name: effective release and priority, who worked on it, its stage
#[test]
fn the_values_in_use_are_each_filters_once_as_the_views_say_them() {
    let t = tallies(
        &json!([
            {"id": "T-1", "status": "todo", "type": "bugfix", "priority": "P1", "labels": ["ui", "mac"],
             "components": ["app"], "release": "1.0"},
            {"id": "T-2", "status": "done", "type": "feature", "labels": ["ui"], "components": ["api", "app"],
             "sprint": "S", "started_by": "claude:a", "completed_at": "2026-01-01T00:00:00Z"},
            {"id": "T-3", "status": "in_progress", "type": "feature", "priority": "nonsense", "agent": "claude:b"}
        ]),
        &json!([]),
        &json!({"sprints": [{"id": "S", "state": "active", "release": "2.0"}]}),
    );
    let values = &t["working"]["values"];
    assert_eq!(values["release"], json!(["1.0", "2.0"]));
    assert_eq!(values["component"], json!(["api", "app"]));
    assert_eq!(values["type"], json!(["bugfix", "feature"]));
    assert_eq!(values["status"], json!(["done", "in_progress", "todo"]));
    // An unknown priority is the default one
    assert_eq!(values["priority"], json!(["P1", "P2"]));
    assert_eq!(values["label"], json!(["mac", "ui"]));
    assert_eq!(values["agent"], json!(["claude:a", "claude:b"]));
    assert_eq!(values["stage"], json!(["done"]));
}
