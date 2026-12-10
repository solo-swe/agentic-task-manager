//! A project's working copies on the in-memory store playing a clone's main one: each other copy's tasks that differ
//! from the main one's, as views worked out there, a copy of a task decided elsewhere left out, and which copy the
//! board shows each task from.

use atm_common::Task;
use atm_db::MemoryStore;
use serde_json::{Map, Value, json};

use super::{working_copies, worktree_copies};
use crate::project::Project;

fn store(tasks: &Value) -> MemoryStore {
    let tasks: Vec<Task> = tasks
        .as_array()
        .unwrap()
        .iter()
        .map(|t| atm_common::Task::from_value(t.clone()).unwrap())
        .collect();
    MemoryStore::new(tasks, Vec::new(), &Map::new()).unwrap()
}

fn task(id: &str, status: &str) -> Value {
    json!({"id": id, "name": id, "status": status, "type": "feature"})
}

/// The main copy in `/repo` with `main`, and the other copies, each `(folder, tasks)`.
fn project(main: &Value, others: &[(&str, Value)]) -> Project {
    let mut store = store(main).with_here("/repo", "main");
    for (folder, tasks) in others {
        store = store.with_copy(
            folder,
            Some(folder.trim_start_matches("/wt/")),
            self::store(tasks),
        );
    }
    Project::new(Box::new(store))
}

fn task_ids(copy: &Value) -> Vec<&str> {
    copy["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["task"]["id"].as_str().unwrap())
        .collect()
}

#[test]
fn a_store_without_working_copies_lists_none() {
    let project = Project::new(Box::new(store(&json!([task("T-1", "todo")]))));
    assert_eq!(working_copies(&project), Vec::<Value>::new());
    assert_eq!(worktree_copies(&project), Vec::<Value>::new());
}

#[test]
fn a_copy_lists_only_the_tasks_that_differ_from_the_main_ones_as_views_from_there() {
    let main = json!([task("T-1", "todo"), task("T-2", "todo")]);
    let project = project(
        &main,
        &[(
            "/wt/a",
            json!([
                task("T-1", "todo"),
                task("T-2", "in_progress"),
                task("T-3", "todo")
            ]),
        )],
    );
    assert_eq!(working_copies(&project).len(), 2);
    let listed = worktree_copies(&project);
    assert_eq!(listed[0]["main"], true);
    assert_eq!(
        listed[0].get("tasks"),
        None,
        "the main copy's tasks are the board's own"
    );
    assert_eq!(
        task_ids(&listed[1]),
        ["T-2", "T-3"],
        "T-1 is the same in both"
    );
    let view = &listed[1]["tasks"][0];
    assert_eq!(view["task"]["status"], "in_progress");
    assert!(
        view["derived"].as_object().is_some_and(|d| !d.is_empty()),
        "worked out there: {view}"
    );
}

#[test]
fn a_copy_the_same_as_the_main_one_lists_nothing() {
    let main = json!([task("T-1", "todo")]);
    let listed = worktree_copies(&project(&main, &[("/wt/a", main.clone())]));
    assert_eq!(
        (&listed[1]["tasks"], &listed[1]["shown"]),
        (&json!([]), &json!([]))
    );
}

#[test]
fn a_task_is_shown_from_the_copy_where_it_got_furthest_main_and_the_first_winning_ties() {
    let main = json!([
        task("T-1", "in_progress"),
        task("T-2", "todo"),
        task("T-3", "todo")
    ]);
    let project = project(
        &main,
        &[
            // T-1 behind main's; T-2 further; T-4 only in the copies
            (
                "/wt/a",
                json!([
                    task("T-1", "todo"),
                    task("T-2", "in_progress"),
                    task("T-4", "todo")
                ]),
            ),
            // T-2 further still; T-3 as far as main's, with another name; T-4 tied with the first copy's
            (
                "/wt/b",
                json!([task("T-2", "done"), {"id": "T-3", "name": "renamed", "status": "todo", "type": "feature"}, task("T-4", "todo")]),
            ),
        ],
    );
    let listed = worktree_copies(&project);
    assert_eq!(task_ids(&listed[1]), ["T-1", "T-2", "T-4"]);
    assert_eq!(
        listed[1]["shown"],
        json!(["T-4"]),
        "T-4 first listed here; T-1 is main's"
    );
    assert_eq!(
        listed[2]["shown"],
        json!(["T-2"]),
        "T-3 ties with main's, which wins"
    );
}

#[test]
fn a_copy_of_a_task_decided_in_another_working_copy_is_left_out() {
    let main = json!([task("T-1", "done")]);
    let other = json!([task("T-1", "in_progress"), task("T-2", "todo")]);
    let mut resolved = Map::new();
    resolved.insert("T-1".into(), json!({"worktree": "/wt/a"}));
    let mut claims: Map<String, Value> = ["claims", "completed", "waiting", "hints"]
        .into_iter()
        .map(|k| (k.to_string(), json!({})))
        .collect();
    claims.insert("resolved".into(), Value::Object(resolved));
    let store = store(&main)
        .with_here("/repo", "main")
        .with_claims(&claims)
        .with_copy("/wt/a", Some("a"), store(&other))
        .with_copy("/wt/b", Some("b"), store(&other));
    let listed = worktree_copies(&Project::new(Box::new(store)));
    assert_eq!(
        task_ids(&listed[1]),
        ["T-2"],
        "stale in /wt/a until atm loop next runs there"
    );
    assert_eq!(
        task_ids(&listed[2]),
        ["T-1", "T-2"],
        "decided for /wt/a only"
    );
}
