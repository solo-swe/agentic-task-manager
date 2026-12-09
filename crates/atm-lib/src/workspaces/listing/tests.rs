//! A workspace's projects as the dashboard lists them (each with its parts, a missing one as missing, the summaries
//! kept while nothing changed), read side by side, and search across them.

use serde_json::{Value, json};

use super::super::test_support::{a_project_with, listing_in_default};
use super::super::{SEARCH_QUERY_CAP, Workspaces};
use super::par_map;
use crate::test_dir::TestDir;

#[test]
fn par_map_keeps_the_order_for_none_one_and_more_than_the_threads() {
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    for n in [0, 1, 2, threads, threads * 3 + 1] {
        let items: Vec<usize> = (0..n).collect();
        assert_eq!(
            par_map(&items, |i| i * 2),
            (0..n).map(|i| i * 2).collect::<Vec<_>>(),
            "{n} items"
        );
    }
}

#[test]
fn par_map_passes_a_panic_on_to_its_caller() {
    let items: Vec<usize> = (0..8).collect();
    let result = std::panic::catch_unwind(|| {
        par_map(&items, |&i| {
            assert!(i != 5, "item five");
            i
        })
    });
    assert!(result.is_err());
}

#[test]
fn a_missing_project_is_listed_as_missing_and_never_searched() {
    let home = TestDir::new();
    let nowhere = home.path().join("nowhere");
    listing_in_default(
        home.path(),
        &json!([{"id": "gone", "name": "Gone", "path": nowhere.to_string_lossy()}]),
    );
    let workspace = Workspaces::at(home.path()).default_workspace();
    let projects = workspace.listing().projects();
    assert_eq!(projects.len(), 1);
    assert_eq!(
        (
            &projects[0]["missing"],
            &projects[0]["worktrees"],
            &projects[0]["logo"]
        ),
        (&json!(true), &json!([]), &Value::Null)
    );
    assert!(workspace.search("anything").is_empty());
    assert!(workspace.find("gone").is_some() && workspace.find("x").is_none());
    assert_eq!(workspace.members()[0]["missing"], json!(true));
}

#[test]
fn a_listing_of_several_projects_read_side_by_side_keeps_each_ones_parts_with_it() {
    let home = TestDir::new();
    let mut entries = Vec::new();
    // Project i has i + 1 tasks; the third is missing
    for i in 0..5usize {
        let name = format!("p{i}");
        let folder = if i == 2 {
            home.path().join(&name)
        } else {
            let tasks: Vec<Value> = (0..=i)
                .map(|t| json!({"id": format!("T-{}", t + 1), "name": format!("Task {t}")}))
                .collect();
            a_project_with(home.path(), &name, &Value::Array(tasks))
        };
        entries.push(
            json!({"id": name, "name": name.to_uppercase(), "path": folder.to_string_lossy()}),
        );
    }
    listing_in_default(home.path(), &Value::Array(entries));
    let workspace = Workspaces::at(home.path()).default_workspace();
    let listing = workspace.listing();
    let projects = listing.projects();
    let seen: Vec<(Value, Value, Value)> = projects
        .iter()
        .map(|p| {
            (
                p["id"].clone(),
                p["missing"].clone(),
                p["summary"]["total"].clone(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        vec![
            (json!("p0"), json!(false), json!(1)),
            (json!("p1"), json!(false), json!(2)),
            (json!("p2"), json!(true), Value::Null),
            (json!("p3"), json!(false), json!(4)),
            (json!("p4"), json!(false), json!(5)),
        ]
    );
    // Asked again with nothing changed: the same list and stamp, from the summaries kept
    let again = workspace.listing();
    assert_eq!((again.projects(), &again.stamp), (projects, &listing.stamp));
}

#[test]
fn a_projects_summary_is_worked_out_again_once_its_task_data_changed() {
    let home = TestDir::new();
    let folder = a_project_with(home.path(), "app", &json!([{"id": "T-1", "name": "One"}]));
    listing_in_default(
        home.path(),
        &json!([{"id": "app", "name": "App", "path": folder.to_string_lossy()}]),
    );
    let workspace = Workspaces::at(home.path()).default_workspace();
    assert_eq!(
        workspace.listing().projects()[0]["summary"]["total"],
        json!(1)
    );
    let tasks = json!([{"id": "T-1", "name": "One"}, {"id": "T-2", "name": "Two"}]);
    std::fs::write(
        folder.join(atm_common::TASK_DIR).join("tasks.json"),
        json!({"meta": {"id": "app-id", "project": "app"}, "tasks": tasks}).to_string(),
    )
    .unwrap();
    assert_eq!(
        workspace.listing().projects()[0]["summary"]["total"],
        json!(2)
    );
}

#[test]
fn a_workspace_search_finds_each_projects_tasks_and_ignores_a_blank_query() {
    let home = TestDir::new();
    let folder = a_project_with(
        home.path(),
        "one",
        &json!([{"id": "T-1", "name": "Parse config"}, {"id": "T-2", "name": "Other"}]),
    );
    let workspaces = Workspaces::at(home.path());
    let workspace = workspaces.default_workspace();
    workspace
        .add_project(Some(&folder.to_string_lossy()), home.path())
        .unwrap();
    assert_eq!(
        Value::Object(workspace.search("CONFIG")),
        json!({"one-id": ["T-1"]})
    );
    assert!(workspace.search("   ").is_empty());
    assert!(workspace.search("nothing-matches").is_empty());
    // Past the query's cap, the rest doesn't count
    let long = format!("config{}", " ".repeat(SEARCH_QUERY_CAP)) + "nothing-matches";
    assert_eq!(
        Value::Object(workspace.search(&long)),
        json!({"one-id": ["T-1"]})
    );
    // The project's name counts as part of every task's text
    assert_eq!(
        Value::Object(workspace.search("one other")),
        json!({"one-id": ["T-2"]})
    );
}
