//! A project's working copies on the in-memory store playing a clone's main one: each other copy's tasks that differ
//! from the main one's, as views worked out there, a copy of a task decided elsewhere left out, and which copy the
//! board shows each task from.

use atm_common::Task;
use atm_db::MemoryStore;
use serde_json::{Map, Value, json};

use super::{CopyBoard, CopyTask, WorktreeCopy, working_copies, worktree_copies};
use crate::project::Project;
use crate::runtime::MemoryRuntime;

fn store(tasks: &Value) -> MemoryStore {
    let tasks: Vec<Task> = tasks
        .as_array()
        .unwrap()
        .iter()
        .map(|t| serde_json::from_value::<atm_common::Task>(t.clone()).unwrap())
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
    in_memory(store)
}

/// The project of `store`, opened in an atm in memory
fn in_memory(store: MemoryStore) -> Project {
    MemoryRuntime::of(store).open("p1")
}

fn board(copy: &WorktreeCopy) -> &CopyBoard {
    copy.board.as_ref().expect("a copy other than the main one")
}

fn task_ids(copy: &WorktreeCopy) -> Vec<&str> {
    board(copy)
        .tasks
        .iter()
        .map(|t| t.task.id().unwrap().as_str())
        .collect()
}

#[test]
fn a_store_without_working_copies_lists_none() {
    let project = in_memory(store(&json!([task("T-1", "todo")])));
    assert_eq!(working_copies(&project), Vec::new());
    assert_eq!(worktree_copies(&project), Vec::new());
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
    assert!(listed[0].copy.main);
    assert_eq!(
        listed[0].board, None,
        "the main copy's tasks are the board's own"
    );
    assert_eq!(
        task_ids(&listed[1]),
        ["T-2", "T-3"],
        "T-1 is the same in both"
    );
    let listed_task = &board(&listed[1]).tasks[0];
    assert_eq!(listed_task.task.status().unwrap(), "in_progress");
    let derived = listed_task.derived.as_ref().expect("worked out there");
    assert_eq!(derived.kind, Some(atm_common::Kind::Active));
    // As served: the main copy as it is, the others with their tasks and those shown from them
    let served = json!(listed);
    assert_eq!(
        served[0],
        json!({"path": "/repo", "branch": "main", "main": true})
    );
    assert_eq!(
        served[1].as_object().unwrap().keys().collect::<Vec<_>>(),
        ["path", "branch", "main", "tasks", "shown"]
    );
    assert_eq!(served[1]["tasks"][0]["derived"]["kind"], "active");
}

#[test]
fn a_task_in_a_copy_that_cant_be_read_as_a_project_is_listed_with_nothing_derived() {
    let listed = CopyTask {
        task: serde_json::from_value::<Task>(task("T-1", "todo")).unwrap(),
        derived: None,
    };
    assert_eq!(
        json!(listed),
        json!({"task": task("T-1", "todo"), "derived": {}})
    );
}

/// A task without an ID in a copy: listed with nothing derived (no view is its), and shown from nowhere
#[test]
fn a_task_without_an_id_in_a_copy_is_listed_with_nothing_derived() {
    let main = store(&json!([task("T-1", "todo")])).with_here("/repo", "main");
    let copy = store(&json!([task("T-1", "in_progress"), {"name": "no id"}]));
    let listed = worktree_copies(&in_memory(main.with_copy("/wt/a", Some("a"), copy)));
    let listed = board(&listed[1]);
    let derived: Vec<bool> = listed.tasks.iter().map(|t| t.derived.is_some()).collect();
    assert_eq!(derived, [true, false]);
    assert_eq!(listed.shown, [atm_common::TaskId::parse("T-1").unwrap()]);
}

#[test]
fn a_copy_the_same_as_the_main_one_lists_nothing() {
    let main = json!([task("T-1", "todo")]);
    let listed = worktree_copies(&project(&main, &[("/wt/a", main.clone())]));
    assert_eq!(
        board(&listed[1]),
        &CopyBoard {
            tasks: Vec::new(),
            shown: Vec::new()
        }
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
        board(&listed[1]).shown,
        ["T-4"],
        "T-4 first listed here; T-1 is main's"
    );
    assert_eq!(
        board(&listed[2]).shown,
        ["T-2"],
        "T-3 ties with main's, which wins"
    );
}

/// ATM-1242: the tasks route lists the board's tasks: each shown from where it got furthest, its view worked out there
/// and saying where it is from, one only the copies have after the main one's; filtered, counted, paged and tallied
/// as the main one's
#[test]
fn the_tasks_route_lists_each_task_from_where_it_got_furthest() {
    let main = json!([
        task("T-1", "in_progress"),
        task("T-2", "todo"),
        task("T-3", "todo")
    ]);
    let project = project(
        &main,
        &[
            ("/wt/a", json!([task("T-1", "todo"), task("T-4", "todo")])),
            ("/wt/b", json!([task("T-2", "done")])),
        ],
    );
    let page = |filters: crate::query::Filters| {
        crate::query::task_page(&project, &filters).expect("a page")
    };
    let all = page(crate::query::Filters::default());
    let listed: Vec<(String, Option<String>, Option<String>)> = all
        .tasks
        .iter()
        .map(|v| {
            (
                v.id().unwrap().to_string(),
                v.task.status().map(ToString::to_string),
                v.derived.from_worktree.clone(),
            )
        })
        .collect();
    let row = |id: &str, status: &str, from: Option<&str>| {
        (
            id.to_string(),
            Some(status.to_string()),
            from.map(str::to_string),
        )
    };
    assert_eq!(
        listed,
        [
            row("T-1", "in_progress", None),
            row("T-2", "done", Some("b")),
            row("T-3", "todo", None),
            row("T-4", "todo", Some("a")),
        ]
    );
    assert_eq!(all.kinds.done.get(), 1);
    let done = page(crate::query::Filters {
        status: vec!["done".into()],
        ..crate::query::Filters::default()
    });
    assert_eq!((done.tasks.len(), done.total.get()), (1, 1));
    let first = page(crate::query::Filters {
        page: atm_common::task_page::TaskPage {
            size: Some(atm_common::task_page::PageSize::parse("2").unwrap()),
            ..atm_common::task_page::TaskPage::default()
        },
        ..crate::query::Filters::default()
    });
    assert_eq!((first.tasks.len(), first.total.get()), (2, 4));
    let facets =
        json!(crate::tally::filter_facets(&project, &crate::query::Filters::default()).unwrap());
    assert_eq!(
        facets["status"]["values"],
        json!([{"value": "done", "tasks": 1}, {"value": "in_progress", "tasks": 1}, {"value": "todo", "tasks": 2}])
    );
    // The archive's list takes in no copy
    let archived = page(crate::query::Filters {
        archived: true,
        ..crate::query::Filters::default()
    });
    assert_eq!(archived.total.get(), 0);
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
        .with_copy("/wt/a", Some("a"), store(&other))
        .with_copy("/wt/b", Some("b"), store(&other));
    let project = MemoryRuntime::of(store)
        .with_claims("p1", &claims)
        .open("p1");
    let listed = worktree_copies(&project);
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
