use atm_common::Task;
use atm_db::MemoryStore;
use serde_json::{Value, json};

use super::agent_work;
use crate::runtime::MemoryRuntime;

fn tasks(list: &Value) -> Vec<Task> {
    serde_json::from_value(list.clone()).expect("tasks")
}

fn work(working: &Value, archive: &Value) -> Value {
    let store = MemoryStore::new(
        tasks(working),
        tasks(archive),
        json!({}).as_object().expect("meta"),
    )
    .expect("a store");
    json!(agent_work(&MemoryRuntime::of(store).open("p1")).expect("its work"))
}

/// No tasks: no work, the archive's neither
#[test]
fn an_empty_project_has_no_work() {
    assert_eq!(
        work(&json!([]), &json!([])),
        json!({"working": [], "archived": []})
    );
}

/// Each task that holds work is its graph node with its work as its view says it and who finished it; a task never
/// started holds none and isn't there; the archive's apart
#[test]
fn each_task_with_work_is_its_node_its_work_and_who_finished_it() {
    let w = work(
        &json!([
            {"id": "T-1", "name": "One", "status": "done", "type": "feature", "labels": ["ui"],
             "started_by": "claude:a", "started_at": "2026-01-01T10:00:00Z",
             "completed_by": "hakan", "completed_at": "2026-01-01T10:30:00Z",
             "description": "Long text"},
            {"id": "T-2", "name": "Two", "status": "todo"}
        ]),
        &json!([
            {"id": "T-0", "name": "Old", "status": "done", "started_at": "2025-12-01T10:00:00Z",
             "completed_at": "2025-12-01T11:00:00Z"}
        ]),
    );
    assert_eq!(
        w["working"],
        json!([{"id": "T-1", "name": "One", "type": "feature", "status": "done", "kind": "done",
                "priority": "P2", "stage": "done", "labels": ["ui"], "components": [],
                "agent": "claude:a", "dependencies": [],
                "work": {"minutes": 30.0, "live": false,
                         "spans": [{"from": "2026-01-01T10:00:00Z", "to": "2026-01-01T10:30:00Z",
                                    "by": "claude:a"}]},
                "completed_by": "hakan"}])
    );
    assert_eq!(w["archived"].as_array().map(Vec::len), Some(1));
    assert_eq!(w["archived"][0]["id"], "T-0");
    assert_eq!(w["archived"][0]["work"]["minutes"], 60.0);
    assert_eq!(w["archived"][0].get("completed_by"), None);
}
