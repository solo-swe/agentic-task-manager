use atm_common::Task;
use atm_db::MemoryStore;
use serde_json::{Value, json};

use super::task_tallies;
use crate::query::Filters;
use crate::runtime::MemoryRuntime;

fn tasks(list: &Value) -> Vec<Task> {
    serde_json::from_value(list.clone()).expect("tasks")
}

fn tallies(working: &Value, archive: &Value, meta: &Value) -> Value {
    filtered(working, archive, meta, &Filters::default())
}

fn filtered(working: &Value, archive: &Value, meta: &Value, filters: &Filters) -> Value {
    let store = MemoryStore::new(
        tasks(working),
        tasks(archive),
        meta.as_object().expect("meta"),
    )
    .expect("a store");
    json!(task_tallies(&MemoryRuntime::of(store).open("p1"), filters).expect("tallies"))
}

/// No tasks: nothing counted and nothing offered, the archive's too
#[test]
fn an_empty_project_tallies_nothing() {
    let none = json!({"tasks": 0, "values": [], "none": 0});
    let empty = json!({
        "tasks": 0, "sprints": [],
        "values": {"release": [], "component": [], "type": [], "status": [], "priority": [], "label": [],
                   "agent": [], "stage": []},
        "problems": 0,
        "resolutions": [],
        "facets": {"matching": 0, "sprint": none, "release": none, "component": none, "type": none, "status": none,
                   "priority": none, "stage": none, "label": none, "agent": none}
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

/// When each list's first task was created (none without a time), and the problems a tolerant read found in its tasks
#[test]
fn the_first_creation_and_the_problems_are_each_lists() {
    let t = tallies(
        &json!([
            {"id": "T-1", "status": "todo", "created_at": "2026-03-02T00:00:00Z"},
            {"id": "T-2", "status": "todo", "created_at": "2026-01-05T00:00:00Z"},
            {"id": "T-3", "status": "todo"}
        ]),
        &json!([{"id": "T-0", "status": "done"}]),
        &json!({}),
    );
    assert_eq!(t["working"]["first_created"], "2026-01-05T00:00:00Z");
    assert_eq!(t["archived"].get("first_created"), None);
    assert_eq!(t["working"]["problems"], 0);
    // The problems a tolerant read reported on the views (the JSON store's: T-377), each counted
    let store = MemoryStore::new(
        tasks(&json!([{"id": "T-1", "status": "todo"}, {"id": "T-2", "status": "todo"}])),
        Vec::new(),
        &serde_json::Map::new(),
    )
    .expect("a store");
    let project = MemoryRuntime::of(store).open("p1");
    let mut views =
        crate::query::task_views(&project, &crate::query::Filters::default()).expect("views");
    views[0].derived.problems = Some(vec![
        "priority: not one".into(),
        "labels: not a list".into(),
    ]);
    views[1].derived.problems = Some(vec!["status: not one".into()]);
    assert_eq!(super::tally(&views).problems.get(), 3);
}

/// Each filter's values once, by name, with how many tasks have it: effective release and priority, who worked on
/// it, its stage; a task with a label twice counts once
#[test]
fn the_values_in_use_are_each_filters_once_with_their_tasks_as_the_views_say_them() {
    let t = tallies(
        &json!([
            {"id": "T-1", "status": "todo", "type": "bugfix", "priority": "P1", "labels": ["ui", "mac", "ui"],
             "components": ["app"], "release": "1.0"},
            {"id": "T-2", "status": "done", "type": "feature", "labels": ["ui"], "components": ["api", "app"],
             "sprint": "S", "started_by": "claude:a", "completed_at": "2026-01-01T00:00:00Z"},
            {"id": "T-3", "status": "in_progress", "type": "feature", "priority": "nonsense", "agent": "claude:b"}
        ]),
        &json!([]),
        &json!({"sprints": [{"id": "S", "state": "active", "release": "2.0"}]}),
    );
    let values = &t["working"]["values"];
    let counted = |group: &str| -> Vec<(String, u64)> {
        values[group]
            .as_array()
            .expect(group)
            .iter()
            .map(|u| {
                (
                    u["value"].as_str().expect("value").to_owned(),
                    u["tasks"].as_u64().expect("tasks"),
                )
            })
            .collect()
    };
    let pairs = |list: &[(&str, u64)]| -> Vec<(String, u64)> {
        list.iter().map(|(v, n)| ((*v).to_owned(), *n)).collect()
    };
    assert_eq!(counted("release"), pairs(&[("1.0", 1), ("2.0", 1)]));
    assert_eq!(counted("component"), pairs(&[("api", 1), ("app", 2)]));
    assert_eq!(counted("type"), pairs(&[("bugfix", 1), ("feature", 2)]));
    assert_eq!(
        counted("status"),
        pairs(&[("done", 1), ("in_progress", 1), ("todo", 1)])
    );
    // An unknown priority is the default one
    assert_eq!(counted("priority"), pairs(&[("P1", 1), ("P2", 2)]));
    assert_eq!(counted("label"), pairs(&[("mac", 1), ("ui", 2)]));
    assert_eq!(counted("agent"), pairs(&[("claude:a", 1), ("claude:b", 1)]));
    assert_eq!(counted("stage"), pairs(&[("done", 1)]));
}

/// One facet as (value, tasks) pairs, a missing value as "-", and how many tasks it counted among
fn facet(t: &Value, list: &str, group: &str) -> (u64, Vec<(String, u64)>) {
    let facet = &t[list]["facets"][group];
    let none = facet["none"].as_u64().expect("none");
    let values = (none > 0)
        .then(|| ("-".to_owned(), none))
        .into_iter()
        .chain(facet["values"].as_array().expect(group).iter().map(|u| {
            (
                u["value"].as_str().expect("a value").to_owned(),
                u["tasks"].as_u64().expect("tasks"),
            )
        }))
        .collect();
    (facet["tasks"].as_u64().expect("tasks"), values)
}

fn counts(tasks: u64, list: &[(&str, u64)]) -> (u64, Vec<(String, u64)>) {
    (
        tasks,
        list.iter().map(|(v, n)| ((*v).to_owned(), *n)).collect(),
    )
}

const FACETED: &str = r#"[
    {"id": "T-1", "status": "todo", "type": "bug", "labels": ["ui"], "sprint": "S", "priority": "P1"},
    {"id": "T-2", "status": "todo", "type": "feature", "labels": ["api"], "sprint": "S"},
    {"id": "T-3", "status": "done", "type": "feature", "labels": ["ui", "api"]},
    {"id": "T-4", "status": "in_progress", "type": "bug", "sprint": "Gone"}
]"#;

/// Without filters each facet counts every task of its list: the sprint's none is the backlog, a sprint the project
/// doesn't have among it
#[test]
fn without_filters_the_facets_count_every_task() {
    let working: Value = serde_json::from_str(FACETED).expect("tasks");
    let t = tallies(
        &working,
        &json!([{"id": "T-0", "status": "done", "type": "bug"}]),
        &json!({"sprints": [{"id": "S", "state": "active"}]}),
    );
    assert_eq!(
        facet(&t, "working", "sprint"),
        counts(4, &[("-", 2), ("S", 2)])
    );
    assert_eq!(
        facet(&t, "working", "type"),
        counts(4, &[("bug", 2), ("feature", 2)])
    );
    assert_eq!(
        facet(&t, "working", "label"),
        counts(4, &[("-", 1), ("api", 2), ("ui", 2)])
    );
    assert_eq!(
        facet(&t, "working", "priority"),
        counts(4, &[("P1", 1), ("P2", 3)])
    );
    assert_eq!(
        facet(&t, "working", "stage"),
        counts(4, &[("-", 3), ("done", 1)])
    );
    assert_eq!(t["working"]["facets"]["matching"], 4);
    assert_eq!(facet(&t, "archived", "type"), counts(1, &[("bug", 1)]));
}

/// A task every group keeps counts in each facet, one a single group doesn't keep in that group's alone, one two
/// groups don't keep in none; the archive's by the same filters
#[test]
fn each_facet_counts_the_tasks_the_other_groups_keep() {
    let working: Value = serde_json::from_str(FACETED).expect("tasks");
    let t = filtered(
        &working,
        &json!([{"id": "T-0", "status": "done", "type": "bug"}]),
        &json!({"sprints": [{"id": "S", "state": "active"}]}),
        &Filters {
            type_: vec!["feature".into()],
            label: vec!["ui".into()],
            ..Filters::default()
        },
    );
    // T-3 is kept; T-1 only the type misses, T-2 only the label; T-4 both
    assert_eq!(
        facet(&t, "working", "type"),
        counts(2, &[("bug", 1), ("feature", 1)])
    );
    assert_eq!(
        facet(&t, "working", "label"),
        counts(2, &[("api", 2), ("ui", 1)])
    );
    assert_eq!(facet(&t, "working", "status"), counts(1, &[("done", 1)]));
    assert_eq!(facet(&t, "working", "sprint"), counts(1, &[("-", 1)]));
    assert_eq!(facet(&t, "archived", "type"), counts(0, &[]));
    assert_eq!(t["working"]["facets"]["matching"], 1);
    // The totals stay the whole list's
    assert_eq!(t["working"]["tasks"], 4);
    // What isn't a group narrows every facet: the search's, the flags'
    let t = filtered(
        &working,
        &json!([]),
        &json!({"sprints": [{"id": "S", "state": "active"}]}),
        &Filters {
            type_: vec!["feature".into()],
            with_user: true,
            ..Filters::default()
        },
    );
    assert_eq!(facet(&t, "working", "type"), counts(0, &[]));
}

/// A filter naming no such sprint or release is refused, as the tasks route refuses it
#[test]
fn the_facets_refuse_an_unknown_sprint() {
    let store = MemoryStore::new(Vec::new(), Vec::new(), &serde_json::Map::new()).expect("a store");
    let refused = task_tallies(
        &MemoryRuntime::of(store).open("p1"),
        &Filters {
            sprint: vec!["Nope".into()],
            ..Filters::default()
        },
    );
    assert_eq!(refused.map(|_| ()).unwrap_err().code(), 2);
}

/// The finished tasks by how they ended, each resolution as atm says it (a done task's default, a skipped one's), in
/// the order first met; the archive's apart
#[test]
fn the_finished_tasks_are_counted_by_resolution() {
    let t = tallies(
        &json!([
            {"id": "T-1", "status": "done"},
            {"id": "T-2", "status": "skipped"},
            {"id": "T-3", "status": "skipped", "resolution": "duplicate"},
            {"id": "T-4", "status": "skipped"},
            {"id": "T-5", "status": "todo"}
        ]),
        &json!([{"id": "T-0", "status": "skipped", "resolution": "obsolete"}]),
        &json!({}),
    );
    assert_eq!(
        t["working"]["resolutions"],
        json!([{"value": "done", "tasks": 1}, {"value": "wont_do", "tasks": 2}, {"value": "duplicate", "tasks": 1}])
    );
    assert_eq!(
        t["archived"]["resolutions"],
        json!([{"value": "obsolete", "tasks": 1}])
    );
}
