//! The project's task data in one snapshot: what it holds, filtered as asked, and the archive hint only for the
//! working tasks.

use atm_common::Task;
use atm_common::task_page::{ListCount, PageSize, TaskOrder, TaskPage};
use atm_db::MemoryStore;
use serde_json::{Map, Value, json};

use super::TaskSnapshot;
use crate::project::Project;
use crate::query::Filters;
use crate::runtime::MemoryRuntime;

/// The snapshot of `project` the filters keep, as it is served
fn task_snapshot(project: &Project, filters: &Filters) -> atm_common::Result<Value> {
    super::task_snapshot(project, filters).map(|s| json!(s))
}

#[test]
fn a_snapshot_is_served_in_its_order_the_hint_last_and_only_with_one() {
    let p = project(&json!([]), &json!([]), &json!({}));
    let snapshot = task_snapshot(&p, &Filters::default()).unwrap();
    let keys: Vec<&String> = snapshot.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "collection",
            "features",
            "archive",
            "meta",
            "vocabulary",
            "bytes",
            "tasks",
            "total",
            "kinds",
            "problems"
        ]
    );
}

#[test]
fn the_default_snapshot_is_an_empty_projects() {
    let empty = project(&json!([]), &json!([]), &json!({}));
    let mut expected = task_snapshot(&empty, &Filters::default()).unwrap();
    // An empty project's task data still has a size
    expected["bytes"] = json!(0);
    assert_eq!(json!(TaskSnapshot::default()), expected);
}

fn tasks_of(tasks: &Value) -> Vec<Task> {
    tasks
        .as_array()
        .unwrap()
        .iter()
        .map(|t| serde_json::from_value::<atm_common::Task>(t.clone()).unwrap())
        .collect()
}

fn project(tasks: &Value, archived: &Value, meta: &Value) -> Project {
    let store = MemoryStore::new(
        tasks_of(tasks),
        tasks_of(archived),
        meta.as_object().unwrap_or(&Map::new()),
    )
    .unwrap();
    MemoryRuntime::of(store)
        .at_iso("2026-05-01T08:00:00Z")
        .open("p1")
}

fn ids(snapshot: &Value) -> Vec<Value> {
    snapshot["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["task"]["id"].clone())
        .collect()
}

#[test]
fn a_snapshot_holds_the_meta_vocabulary_tasks_and_problems() {
    let meta = json!({"project": "atm", "sprints": [{"id": "S1"}], "releases": [{"id": "1.0"}]});
    let p = project(
        &json!([{"id": "T-1", "name": "a", "type": "feature", "status": "todo", "sprint": "S1"}]),
        &json!([]),
        &meta,
    );
    let snapshot = task_snapshot(&p, &Filters::default()).unwrap();
    assert_eq!(snapshot["meta"]["project"], json!("atm"));
    assert!(snapshot["vocabulary"]["statuses"].is_array());
    assert_eq!(ids(&snapshot), [json!("T-1")]);
    assert_eq!(snapshot["tasks"][0]["derived"]["kind"], json!("todo"));
    assert_eq!(snapshot["problems"], json!([]));
    assert!(snapshot["bytes"].is_u64());
    assert_eq!(snapshot.get("archive_hint"), None);
}

/// A store that reads its settings apart from its tasks (sidedb, ATM-1257) gives the same snapshot: its meta and
/// vocabulary from its settings, its page from the page's tasks
#[test]
fn a_store_reading_its_settings_apart_gives_the_same_snapshot() {
    let meta = json!({
        "project": "atm",
        "labels": [{"id": "ui"}],
        "sprints": [{"id": "S1", "state": "active"}]
    });
    let tasks = json!([
        {"id": "T-1", "name": "a", "type": "feature", "status": "todo", "sprint": "S1", "labels": ["ui"]},
        {"id": "T-2", "name": "b", "type": "bugfix", "status": "done", "sprint": "S1"}
    ]);
    let store = |lazy: bool| {
        let store =
            MemoryStore::new(tasks_of(&tasks), Vec::new(), meta.as_object().unwrap()).unwrap();
        let store = if lazy { store.reading_lazily() } else { store };
        MemoryRuntime::of(store)
            .at_iso("2026-05-01T08:00:00Z")
            .open("p1")
    };
    let page = Filters {
        page: TaskPage {
            order: Some(TaskOrder::Key),
            start: ListCount::new(0),
            size: Some(PageSize::new(1).unwrap()),
        },
        ..Filters::default()
    };
    for filters in [Filters::default(), page] {
        let lazily = task_snapshot(&store(true), &filters).unwrap();
        assert_eq!(lazily, task_snapshot(&store(false), &filters).unwrap());
        assert_eq!(lazily["meta"]["project"], json!("atm"));
        assert_eq!(lazily["vocabulary"]["labels"][0]["id"], json!("ui"));
    }
}

/// `atm task list --json --all` prints the snapshot with the sprints and releases, which the REST API serves apart
/// (ATM-1256), and without its size
#[test]
fn a_listed_snapshot_holds_the_sprints_and_releases_and_no_size() {
    let meta = json!({"project": "atm", "sprints": [{"id": "S1"}], "releases": [{"id": "1.0"}]});
    let p = project(
        &json!([{"id": "T-1", "name": "a", "type": "feature", "status": "todo", "sprint": "S1"}]),
        &json!([]),
        &meta,
    );
    let listed = json!(super::listed_snapshot(&p, &Filters::default()).unwrap());
    let keys: Vec<&String> = listed.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "meta",
            "vocabulary",
            "sprints",
            "releases",
            "tasks",
            "problems"
        ]
    );
    assert_eq!(listed["sprints"]["sprints"][0]["id"], json!("S1"));
    assert_eq!(listed["sprints"]["backlog"], json!(0));
    assert_eq!(listed["releases"][0]["id"], json!("1.0"));
    assert_eq!(ids(&listed), [json!("T-1")]);
}

/// The snapshot names its collection and the features its policy turns on: every one for the tasks, none for the inbox
#[test]
fn a_snapshot_names_its_collection_and_what_its_policy_turns_on() {
    let p = project(&json!([]), &json!([]), &json!({}));
    let tasks = task_snapshot(&p, &Filters::default()).unwrap();
    assert_eq!(tasks["collection"], json!("tasks"));
    assert_eq!(
        tasks["features"],
        json!(["claims", "sprints", "reviews", "types_and_priorities"])
    );
    let inbox = p.on_collection(atm_common::Collection::Inbox).unwrap();
    let items = task_snapshot(&inbox, &Filters::default()).unwrap();
    assert_eq!(items["collection"], json!("inbox"));
    assert_eq!(items["features"], json!([]));
}

#[test]
fn an_empty_meta_is_an_empty_object() {
    let snapshot = task_snapshot(
        &project(&json!([]), &json!([]), &json!({})),
        &Filters::default(),
    )
    .unwrap();
    assert_eq!(snapshot["meta"], json!({}));
    assert_eq!(snapshot["tasks"], json!([]));
}

#[test]
fn the_tasks_are_filtered_as_asked_and_the_archive_is_one_filter() {
    let p = project(
        &json!([
            {"id": "T-1", "name": "a", "type": "feature", "status": "todo"},
            {"id": "T-2", "name": "b", "type": "feature", "status": "done"}
        ]),
        &json!([{"id": "T-0", "name": "old", "type": "feature", "status": "done"}]),
        &json!({}),
    );
    let todo = Filters {
        status: vec!["todo".into()],
        ..Filters::default()
    };
    assert_eq!(ids(&task_snapshot(&p, &todo).unwrap()), [json!("T-1")]);
    let archived = Filters {
        archived: true,
        ..Filters::default()
    };
    assert_eq!(ids(&task_snapshot(&p, &archived).unwrap()), [json!("T-0")]);
    let unknown = Filters {
        sprint: vec!["nope".into()],
        ..Filters::default()
    };
    assert_eq!(task_snapshot(&p, &unknown).unwrap_err().code(), 2);
}

/// ATM-1220: the page is cut after the filters, in its order, and the total counts what the filters keep
#[test]
fn a_page_of_what_the_filters_keep_comes_with_their_total() {
    let p = project(
        &json!([
            {"id": "T-3", "number": 3, "name": "c", "type": "feature", "status": "todo",
                "updated_at": "2026-04-03T00:00:00Z"},
            {"id": "T-1", "number": 1, "name": "a", "type": "feature", "status": "todo",
                "updated_at": "2026-04-09T00:00:00Z"},
            {"id": "T-2", "number": 2, "name": "b", "type": "feature", "status": "done"},
            {"id": "T-4", "number": 4, "name": "d", "type": "feature", "status": "todo",
                "updated_at": "2026-04-05T00:00:00Z"}
        ]),
        &json!([]),
        &json!({}),
    );
    let page = |order, start, size: Option<u32>| Filters {
        status: vec!["todo".into()],
        page: TaskPage {
            order,
            start: ListCount::new(start),
            size: size.map(|s| PageSize::new(s).unwrap()),
        },
        ..Filters::default()
    };
    for (filters, expected) in [
        (Filters::default(), vec!["T-3", "T-1", "T-2", "T-4"]),
        (page(None, 0, None), vec!["T-3", "T-1", "T-4"]),
        (page(Some(TaskOrder::Key), 0, Some(2)), vec!["T-1", "T-3"]),
        (page(Some(TaskOrder::Key), 2, Some(2)), vec!["T-4"]),
        (
            page(Some(TaskOrder::RecentlyUpdated), 0, Some(2)),
            vec!["T-1", "T-4"],
        ),
        (page(Some(TaskOrder::Key), 3, Some(2)), vec![]),
    ] {
        let snapshot = task_snapshot(&p, &filters).unwrap();
        assert_eq!(ids(&snapshot), expected, "{:?}", filters.page);
        let total = if filters.status.is_empty() { 4 } else { 3 };
        assert_eq!(snapshot["total"], json!(total), "{:?}", filters.page);
    }
}

#[test]
fn the_archive_hint_comes_with_the_working_tasks_only_when_atm_suggests_archiving() {
    // Every finished task is worth archiving at once
    let meta = json!({"archive": {"threshold_tasks": 0, "keep_days": 0}});
    let p = project(
        &json!([{"id": "T-1", "name": "a", "type": "feature", "status": "done", "completed_at": "2026-01-01T00:00:00Z"}]),
        &json!([]),
        &meta,
    );
    let working = task_snapshot(&p, &Filters::default()).unwrap();
    assert!(
        working["archive_hint"]["text"]
            .as_str()
            .unwrap()
            .contains("atm db archive")
    );
    let archived = Filters {
        archived: true,
        ..Filters::default()
    };
    assert_eq!(
        task_snapshot(&p, &archived).unwrap().get("archive_hint"),
        None
    );
}

/// ATM-1083: a project whose store needs no archive is never told to archive, however many tasks are finished
#[test]
fn a_project_needing_no_archive_has_no_archive_hint() {
    let meta = json!({"archive": {"threshold_tasks": 0, "keep_days": 0}});
    let store = MemoryStore::new(
        tasks_of(
            &json!([{"id": "T-1", "name": "a", "type": "feature", "status": "done",
                          "completed_at": "2026-01-01T00:00:00Z"}]),
        ),
        Vec::new(),
        meta.as_object().unwrap(),
    )
    .unwrap()
    .with_archive_support(atm_db::ArchiveSupport::NotNeeded("none"));
    let p = MemoryRuntime::of(store)
        .at_iso("2026-05-01T08:00:00Z")
        .open("p1");
    let working = task_snapshot(&p, &Filters::default()).unwrap();
    assert_eq!(working.get("archive_hint"), None);
    // The page is told there is no archive to show (ATM-1216)
    assert_eq!(working["archive"], json!("not_needed"));
    let report = json!(
        crate::status::status_report(&p, &Filters::default())
            .unwrap()
            .report
    );
    assert_eq!(report.get("suggest"), None);
}
