use atm_common::Task;
use atm_db::MemoryStore;
use serde_json::{Value, json};

use super::task_graph;
use crate::runtime::MemoryRuntime;

fn tasks(list: &Value) -> Vec<Task> {
    serde_json::from_value(list.clone()).expect("tasks")
}

fn graph(working: &Value, archive: &Value, meta: &Value) -> Value {
    let store = MemoryStore::new(
        tasks(working),
        tasks(archive),
        meta.as_object().expect("meta"),
    )
    .expect("a store");
    json!(task_graph(&MemoryRuntime::of(store).open("p1")).expect("its graph"))
}

#[test]
fn an_empty_project_has_no_nodes() {
    assert_eq!(
        graph(&json!([]), &json!([]), &json!({})),
        json!({"working": [], "archived": []})
    );
}

#[test]
fn the_digest_draws_the_graph_the_tasks_read_whole_draw() {
    let p = crate::task_digest::fixture::project_of_every_kind_of_task();
    let digest = crate::task_digest::TaskDigest::read(&p).expect("its digest");
    assert_eq!(
        json!(super::task_graph_of(&p, &digest).expect("from the digest")),
        json!(super::task_graph_read(&p).expect("read whole"))
    );
}

#[test]
fn a_node_is_what_the_graph_and_its_filters_read_of_the_view() {
    let g = graph(
        &json!([
            {"id": "T-1", "name": "One", "status": "done", "type": "feature", "priority": "P1",
             "labels": ["ui"], "components": ["app"], "sprint": "S", "started_by": "claude:a",
             "description": "Long text", "notes": [{"at": "2026-01-01T00:00:00Z", "text": "a note"}],
             "completed_at": "2026-01-01T00:00:00Z"},
            {"id": "T-2", "name": "Two", "status": "nonsense",
             "dependencies": ["T-1", "3f2a9c1e:0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8b01"]}
        ]),
        &json!([{"id": "T-0", "name": "Old", "status": "done"}]),
        &json!({"sprints": [{"id": "S", "state": "active", "release": "2.0"}]}),
    );
    assert_eq!(
        g["working"][0],
        json!({"id": "T-1", "name": "One", "type": "feature", "status": "done", "kind": "done",
               "priority": "P1", "sprint": "S", "release": "2.0", "stage": "done", "labels": ["ui"],
               "components": ["app"], "agent": "claude:a", "dependencies": []})
    );
    assert_eq!(
        g["working"][1],
        json!({"id": "T-2", "name": "Two", "status": "nonsense", "priority": "P2", "labels": [],
               "components": [], "dependencies": ["T-1"]})
    );
    assert_eq!(g["archived"].as_array().map(Vec::len), Some(1));
    assert_eq!(g["archived"][0]["id"], "T-0");
}
