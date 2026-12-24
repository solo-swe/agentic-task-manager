use atm_db::MemoryStore;
use serde_json::{Map, Value, json};

use super::*;
use crate::runtime::MemoryRuntime;

fn task(value: Value) -> Task {
    serde_json::from_value::<Task>(value).expect("a task is an object")
}

fn project(tasks: Value, archive: Value) -> Project {
    let list = |v: Value| {
        v.as_array()
            .unwrap()
            .iter()
            .map(|t| task(t.clone()))
            .collect()
    };
    let store = MemoryStore::new(list(tasks), list(archive), &Map::new()).unwrap();
    MemoryRuntime::of(store).open("p1")
}

fn ids(list: &[&str]) -> Vec<TaskId> {
    list.iter().map(|id| TaskId::parse(id).unwrap()).collect()
}

#[test]
fn tasks_are_shown_in_the_order_asked_for_archived_ones_too() {
    let p = project(
        json!([{"id": "T-2"}, {"id": "T-3"}]),
        json!([{"id": "T-1", "status": "done"}]),
    );
    let views = show_tasks(&p, &ids(&["T-3", "T-1", "T-2"])).unwrap();
    assert_eq!(
        views.iter().map(|v| json!(v.task.id())).collect::<Vec<_>>(),
        [json!("T-3"), json!("T-1"), json!("T-2")]
    );
    assert_eq!(
        views.iter().map(|v| v.archived).collect::<Vec<_>>(),
        [false, true, false]
    );
}

#[test]
fn an_unknown_task_is_not_found() {
    let p = project(json!([]), json!([]));
    assert_eq!(
        show_tasks(&p, &ids(&["T-9"])).unwrap_err(),
        Error::NotFound("no task T-9".into())
    );
}

/// ATM-1245: a task's history is its store's, newest first and as many as asked; none from a store that keeps none
#[test]
fn a_tasks_history_is_its_stores_and_none_where_it_keeps_none() {
    use atm_common::revision_history::{RevisionName, TaskRevision};
    let revision = |name: &str, by: &str| TaskRevision {
        name: RevisionName::of(name),
        author: Some(Actor::named(by)),
        at: None,
        changed: None,
    };
    let tasks = vec![task(json!({"id": "T-1"}))];
    let store = MemoryStore::new(tasks.clone(), Vec::new(), &Map::new())
        .unwrap()
        .with_history([(
            TaskId::parse("T-1").unwrap(),
            vec![revision("2", "claude:0f56a916"), revision("1", "Ada")],
        )]);
    let p = MemoryRuntime::of(store).open("p1");
    let t1 = TaskId::parse("T-1").unwrap();
    let all = task_history(&p, &t1, std::num::NonZeroU32::new(5).unwrap())
        .unwrap()
        .unwrap();
    let authors: Vec<String> = all
        .revisions
        .iter()
        .map(|r| r.author.as_ref().unwrap().to_string())
        .collect();
    assert_eq!(authors, ["claude:0f56a916", "Ada"]);
    assert!(!all.more);
    let missing = task_history(
        &p,
        &TaskId::parse("T-9").unwrap(),
        std::num::NonZeroU32::MIN,
    );
    assert_eq!(missing.unwrap_err(), Error::NotFound("no task T-9".into()));
    let plain = project(json!([{"id": "T-1"}]), json!([]));
    assert_eq!(
        task_history(&plain, &t1, std::num::NonZeroU32::MIN),
        Ok(None)
    );
}

#[test]
fn dependencies_have_their_status_where_they_are() {
    let p = project(
        json!([{"id": "T-3", "dependencies": ["T-2", "T-1", "T-9"]}, {"id": "T-2", "status": "todo"}]),
        json!([{"id": "T-1", "status": "done"}]),
    );
    let view = &show_tasks(&p, &ids(&["T-3"])).unwrap()[0];
    assert_eq!(
        view.dependencies,
        [
            Dependency {
                id: "T-2".into(),
                status: Some(StatusId::parse("todo").unwrap()),
                archived: false
            },
            Dependency {
                id: "T-1".into(),
                status: Some(StatusId::parse("done").unwrap()),
                archived: true
            },
            Dependency {
                id: "T-9".into(),
                status: None,
                archived: false
            },
        ]
    );
}

/// Another project's task, as its project says (ADR-007 §7), or none when it can't be had; a task with no ID has no
/// links pointing at it
#[test]
fn another_projects_dependency_has_its_status_there() {
    const THERE: &str = "b-id:0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a01";
    const GONE: &str = "c-id:0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a02";
    let t = task(json!({"dependencies": [THERE, GONE]}));
    let other = task(json!({"id": "T-2", "related": ["T-1"]}));
    let foreign = |reference: &ForeignReference| {
        (reference.to_string() == THERE).then(|| ForeignDependency {
            met: false,
            status: Some(StatusId::parse("in_progress").unwrap()),
        })
    };
    let vocab = Vocabulary::default();
    let view = view_task(&t, false, &[&t, &other], &|_| Ok(None), &foreign, &vocab).unwrap();
    let statuses: Vec<(&str, Option<&str>)> = view
        .dependencies
        .iter()
        .map(|d| (d.id.as_str(), d.status.as_ref().map(StatusId::as_str)))
        .collect();
    assert_eq!(statuses, [(THERE, Some("in_progress")), (GONE, None)]);
    assert_eq!(view.related, Vec::<String>::new());
}

/// With task keys (ADR-007 §1): a task is shown with its key, and the tasks it names by their keys, archived ones
/// too; one the project doesn't have as written
#[test]
fn with_task_keys_the_tasks_named_are_shown_by_their_keys() {
    let uuid = |n: u32| format!("0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8{n:03}");
    let list = vec![
        task(
            json!({"id": uuid(1), "number": 1, "dependencies": [uuid(2), uuid(9)], "related": [uuid(3)]}),
        ),
        task(json!({"id": uuid(3), "number": 3})),
        task(json!({"id": uuid(4), "number": 4, "duplicate_of": uuid(1)})),
    ];
    let mut list = list;
    list.push(task(
        json!({"id": uuid(5), "number": 5, "from": [uuid(1), "IN-7"]}),
    ));
    let archive = vec![task(json!({"id": uuid(2), "number": 2, "status": "done"}))];
    let meta = json!({"format": 2, "key": "ATM", "next_number": 6});
    let store = MemoryStore::new(list, archive, meta.as_object().unwrap()).unwrap();
    let p = MemoryRuntime::of(store).open("p1");
    let view = &show_tasks(&p, &ids(&[&uuid(1)])).unwrap()[0];
    let dependencies: Vec<&str> = view.dependencies.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(dependencies, ["ATM-2", uuid(9).as_str()]);
    assert_eq!(view.related, ["ATM-3"]);
    assert_eq!(view.duplicated_by, ["ATM-4"]);
    assert_eq!(view.made_into, ["ATM-5"]);
    assert_eq!(json!(view.task)["key"], "ATM-1");
    let made = &show_tasks(&p, &ids(&[&uuid(5)])).unwrap()[0];
    assert_eq!(made.made_from, ["ATM-1", "IN-7"]);
}

/// `from` read from both ends (docs/inbox-as-tasks-design.md §4.2): what a task was made from is its own, what was
/// made from it is read from the others; an inbox item's ID is shown as it is
#[test]
fn what_a_task_was_made_from_and_what_was_made_from_it() {
    let p = project(
        json!([
            {"id": "T-1"},
            {"id": "T-2", "from": ["T-1", "IN-3"]},
            {"id": "T-3", "from": ["T-1", "T-3"]}
        ]),
        json!([]),
    );
    let views = show_tasks(&p, &ids(&["T-1", "T-2", "T-3"])).unwrap();
    assert_eq!(views[0].made_into, ["T-2", "T-3"]);
    assert_eq!(views[0].made_from, Vec::<String>::new());
    assert_eq!(views[1].made_from, ["T-1", "IN-3"]);
    assert_eq!(views[2].made_into, Vec::<String>::new(), "never itself");
}

#[test]
fn related_tasks_on_both_sides_and_duplicates() {
    let p = project(
        json!([
            {"id": "T-1", "related": ["T-3"]},
            {"id": "T-2", "duplicate_of": "T-1"},
            {"id": "T-3", "related": ["T-4", "T-3"]},
            {"id": "T-4"}
        ]),
        json!([]),
    );
    let views = show_tasks(&p, &ids(&["T-1", "T-3"])).unwrap();
    assert_eq!(views[0].related, ["T-3"]);
    assert_eq!(views[0].duplicated_by, ["T-2"]);
    // Its own first, then those that name it; never itself twice
    assert_eq!(views[1].related, ["T-4", "T-3", "T-1"]);
}

#[test]
fn the_priority_and_who_started_it() {
    let p = project(
        json!([{"id": "T-1", "priority": "P0", "agent": "old"}, {"id": "T-2", "priority": "x"}]),
        json!([]),
    );
    let views = show_tasks(&p, &ids(&["T-1", "T-2"])).unwrap();
    assert_eq!(views[0].priority, "P0");
    assert_eq!(views[0].started_by, Some(atm_common::Actor::named("old")));
    assert_eq!(views[1].priority, "P2");
    assert_eq!(views[1].started_by, None);
}

#[test]
fn a_status_or_a_starter_that_isnt_text_is_none() {
    let p = project(
        json!([
            {"id": "T-1", "dependencies": ["T-2", "T-3"], "started_by": {"name": "x"}},
            {"id": "T-2", "status": 5},
            {"id": "T-3", "status": "not a status"}
        ]),
        json!([]),
    );
    let view = &show_tasks(&p, &ids(&["T-1"])).unwrap()[0];
    assert_eq!(view.dependencies[0].status, None);
    assert_eq!(
        view.dependencies[1].status, None,
        "one that can't be a status's ID"
    );
    assert_eq!(view.started_by, None);
}
