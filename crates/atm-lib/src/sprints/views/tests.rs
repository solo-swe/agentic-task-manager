use std::time::Duration;

use atm_common::{Instant, SprintState, Task};
use atm_db::MemoryStore;
use serde_json::{Value, json};

use super::{SprintDetails, SprintViews, sprint_views};
use crate::project::Project;
use crate::runtime::MemoryRuntime;

fn tid(id: &str) -> atm_common::TaskId {
    atm_common::TaskId::parse(id).unwrap()
}

const NOW: Instant = Instant::from_unix_seconds(1_777_622_400);

#[test]
fn the_tests_now_is_the_one_written() {
    assert_eq!(NOW.to_string(), "2026-05-01T08:00:00Z");
}

#[test]
fn a_sprint_is_served_as_its_entry_with_its_state_said_once() {
    let served = |entry: &str| {
        let sprint = serde_json::from_str(entry).unwrap();
        serde_json::to_string(&SprintDetails::of(sprint)).unwrap()
    };
    for (entry, text) in [
        (
            r#"{"id":"A","goal":"g"}"#,
            r#"{"id":"A","goal":"g","state":"planned"}"#,
        ),
        (
            r#"{"state":"closed","id":"A"}"#,
            r#"{"id":"A","state":"closed"}"#,
        ),
        (r#"{"id":"A","state":5}"#, r#"{"id":"A","state":"planned"}"#),
    ] {
        assert_eq!(served(entry), text, "{entry}");
    }
}

fn local_day(at: Instant) -> String {
    let (year, month, day, _, _) = at.local_civil();
    format!("{year:04}-{month:02}-{day:02}")
}

fn tasks(v: Value) -> Vec<Task> {
    let Value::Array(items) = v else {
        panic!("a list of tasks")
    };
    items
        .into_iter()
        .map(|t| serde_json::from_value::<Task>(t).expect("a task is an object"))
        .collect()
}

fn views(working: Value, archive: Value, meta: &Value) -> SprintViews {
    let store =
        MemoryStore::new(tasks(working), tasks(archive), meta.as_object().unwrap()).unwrap();
    sprint_views(&in_memory(store)).unwrap()
}

fn in_memory(store: MemoryStore) -> Project {
    MemoryRuntime::of(store).at(NOW).open("p1")
}

fn day(by: i64) -> String {
    local_day(Instant::from_unix_seconds(NOW.unix_seconds() + by * 86_400))
}

fn t(id: &str, status: &str, sprint: Option<&str>, history: Value) -> Value {
    let mut task = json!({"id": id, "name": id, "type": "feature", "status": status});
    task["sprint_history"] = history;
    if let Some(sprint) = sprint {
        task["sprint"] = json!(sprint);
    }
    task
}

#[test]
fn each_sprint_in_order_with_its_figures_by_one_rule() {
    let start = "2026-04-01T08:00:00Z";
    let meta = json!({"sprints": [
        {"id": "Old", "state": "closed", "start": "2026-03-01T08:00:00Z", "end": start, "due": day(-3),
         "report": {"done": ["T-9"], "carried": ["T-2"]}},
        {"id": "Now", "state": "active", "start": start, "due": day(0), "goal": "Ship"},
        {"id": "Next", "state": "planned", "due": day(-1)},
        {"id": "Empty", "state": "planned"}
    ]});
    let at = |s: &str, from: &str| json!({"sprint": s, "from": from});
    let mut reviewed = t(
        "T-4",
        "done",
        Some("Now"),
        json!([at("Now", "2026-04-02T00:00:00Z")]),
    );
    reviewed["sprint_review"] = json!("pending");
    let working = Value::Array(vec![
        t("T-1", "done", Some("Now"), json!([at("Now", start)])),
        t(
            "T-2",
            "todo",
            Some("now"),
            json!([at("Old", "2026-03-02T00:00:00Z"), at("Now", start)]),
        ),
        t(
            "T-3",
            "skipped",
            Some("Now"),
            json!([at("Now", "2026-04-03T00:00:00Z")]),
        ),
        reviewed,
        t("T-5", "todo", None, json!([])),
        t("T-6", "done", None, json!([])),
    ]);
    let archive = json!([t(
        "T-9",
        "done",
        Some("Old"),
        json!([at("Old", "2026-03-01T08:00:00Z")])
    )]);
    let v = views(working, archive, &meta);
    let figures: Vec<_> = v
        .sprints
        .iter()
        .map(|s| {
            (
                s.sprint.sprint().id().as_str(),
                s.progress.done,
                s.progress.total,
                s.progress.percent,
                s.added,
                s.carried,
                s.review_pending,
                s.deadline.days_left,
            )
        })
        .collect();
    assert_eq!(
        figures,
        [
            ("Old", 1, 1, 100, 0, 0, 0, None),
            ("Now", 2, 3, 67, 2, 1, 1, Some(0)),
            ("Next", 0, 0, 100, 0, 0, 0, Some(-1)),
            ("Empty", 0, 0, 100, 0, 0, 0, None)
        ]
    );
    assert_eq!(v.backlog, 1);
    let served = serde_json::to_value(&v).unwrap();
    assert_eq!(served["sprints"][1]["goal"], json!("Ship"));
    assert_eq!(served["sprints"][0]["report"]["done"], json!(["T-9"]));
    assert_eq!(
        served["sprints"][3],
        json!({"id": "Empty", "state": "planned", "done": 0, "total": 0, "percent": 100,
               "added": 0, "carried": 0, "review_pending": 0})
    );
}

#[test]
fn the_digest_gives_the_sprints_the_tasks_read_whole_give() {
    let p = crate::task_digest::fixture::project_of_every_kind_of_task();
    let digest = crate::task_digest::TaskDigest::read(&p).expect("its digest");
    assert_eq!(
        json!(super::sprint_views_of(&p, &digest).expect("from the digest")),
        json!(super::sprint_views_read(&p).expect("read whole"))
    );
}

#[test]
fn an_open_sprints_due_date_ends_at_its_last_local_second() {
    let v = views(
        json!([]),
        json!([]),
        &json!({"sprints": [{"id": "A", "state": "active", "due": day(2)}]}),
    );
    let deadline = &v.sprints[0].deadline;
    let end = deadline.due_end.unwrap();
    assert_eq!(local_day(end), day(2));
    let next = local_day(end + Duration::from_secs(1));
    assert_eq!(next, day(3));
    assert_eq!(deadline.days_left, Some(2));
}

#[test]
fn an_unmigrated_projects_phases_are_the_sprints_the_migration_would_make() {
    let phased = |id: &str, status: &str, phase: i64| json!({"id": id, "name": id, "type": "feature", "status": status, "phase": phase});
    let working = json!([phased("T-1", "done", 0), phased("T-2", "todo", 1), {"id": "T-3", "name": "c", "status": "todo"}]);
    let meta = json!({"phases": [{"id": 1, "name": "Core"}]});
    let v = views(working.clone(), json!([]), &meta);
    let sprints: Vec<_> = v
        .sprints
        .iter()
        .map(|s| {
            (
                s.sprint.sprint().id().as_str(),
                s.sprint.sprint().state(),
                s.progress.done,
                s.progress.total,
            )
        })
        .collect();
    assert_eq!(
        sprints,
        [
            ("Phase 0", SprintState::Closed, 1, 1),
            ("Core", SprintState::Planned, 0, 1)
        ]
    );
    assert_eq!(v.backlog, 1);
    let store = MemoryStore::new(tasks(working), Vec::new(), meta.as_object().unwrap()).unwrap();
    let by_task = super::task_sprints(&in_memory(store)).unwrap();
    let sprint = |id: &str| by_task.get(&tid(id)).map(|p| p.sprint.as_str());
    assert_eq!(sprint("T-1"), Some("Phase 0"));
    assert_eq!(sprint("T-2"), Some("Core"));
    assert_eq!(sprint("T-3"), None);
    assert!(v.from_phases);
}

#[test]
fn a_tasks_sprint_is_its_sprints_name_as_the_project_writes_it_with_how_often_it_was_carried() {
    let at = |s: &str, from: &str| json!({"sprint": s, "from": from});
    let history = json!([
        at("A", "2026-01-01T00:00:00Z"),
        at("B", "2026-02-01T00:00:00Z"),
        at("A", "2026-02-15T00:00:00Z"),
        at("Now", "2026-03-01T00:00:00Z")
    ]);
    let working = json!([
        t("T-1", "todo", Some("now"), history),
        t("T-2", "todo", Some("Gone"), json!([]))
    ]);
    let meta = json!({"sprints": [{"id": "A"}, {"id": "B"}, {"id": "Now"}]});
    let store = MemoryStore::new(tasks(working), Vec::new(), meta.as_object().unwrap()).unwrap();
    let by_task = super::task_sprints(&in_memory(store)).unwrap();
    assert_eq!(
        by_task.get(&tid("T-1")),
        Some(&super::TaskSprint {
            sprint: atm_common::SprintId::parse("Now").unwrap(),
            carried: 2,
            closed: false
        })
    );
    assert_eq!(by_task.get(&tid("T-2")), None);
}

#[test]
fn a_project_without_sprints_has_none_and_everything_open_in_the_backlog() {
    let v = views(
        json!([t("T-1", "todo", None, json!([]))]),
        json!([]),
        &json!({}),
    );
    assert_eq!(
        serde_json::to_value(&v).unwrap(),
        json!({"sprints": [], "backlog": 1, "from_phases": false})
    );
}
