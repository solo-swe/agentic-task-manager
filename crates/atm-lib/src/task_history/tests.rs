use atm_common::Task;
use atm_db::MemoryStore;
use serde_json::{Value, json};

use super::task_history;
use crate::runtime::MemoryRuntime;

fn tasks(list: &Value) -> Vec<Task> {
    serde_json::from_value(list.clone()).expect("tasks")
}

fn history(working: &Value, archive: &Value) -> Value {
    let store = MemoryStore::new(
        tasks(working),
        tasks(archive),
        json!({}).as_object().expect("meta"),
    )
    .expect("a store");
    json!(task_history(&MemoryRuntime::of(store).open("p1")).expect("its history"))
}

#[test]
fn the_digest_tells_the_history_the_tasks_read_whole_tell() {
    let p = crate::task_digest::fixture::project_of_every_kind_of_task();
    let digest = crate::task_digest::TaskDigest::read(&p).expect("its digest");
    assert_eq!(
        json!(super::task_history_of(&p, &digest).expect("from the digest")),
        json!(super::task_history_read(&p).expect("read whole"))
    );
}

#[test]
fn an_empty_project_has_no_history() {
    assert_eq!(
        history(&json!([]), &json!([])),
        json!({"working": [], "archived": []})
    );
}

#[test]
fn each_task_is_its_node_and_what_its_history_counts() {
    let h = history(
        &json!([
            {"id": "T-1", "name": "One", "status": "done", "type": "feature",
             "created_at": "2026-01-01T09:00:00Z", "started_at": "2026-01-01T10:00:00Z",
             "review_requested_at": "2026-01-01T10:20:00Z", "completed_at": "2026-01-01T10:30:00Z",
             "updated_at": "2026-01-01T10:30:00Z", "completed_by": "hakan", "with": "user",
             "started_by": "claude:a", "description": "Long text",
             "reviews": [{"from": "2026-01-01T10:20:00Z", "to": "2026-01-01T10:25:00Z"}],
             "notes": [{"at": "2026-01-01T10:00:00Z", "text": "a note"}]},
            {"id": "T-2", "name": "Two", "status": "todo", "created_at": "2026-01-02T09:00:00Z"}
        ]),
        &json!([{"id": "T-0", "name": "Old", "status": "skipped", "skipped_at": "2025-12-01T10:00:00Z"}]),
    );
    let one = &h["working"][0];
    assert_eq!(
        (
            &one["created_at"],
            &one["started_at"],
            &one["review_requested_at"],
            &one["completed_at"]
        ),
        (
            &json!("2026-01-01T09:00:00Z"),
            &json!("2026-01-01T10:00:00Z"),
            &json!("2026-01-01T10:20:00Z"),
            &json!("2026-01-01T10:30:00Z")
        )
    );
    assert_eq!(one["completed_by"], "hakan");
    assert_eq!(one["with_user"], true);
    assert_eq!(one["resolution"], "done");
    assert_eq!(one["kind"], "done");
    assert_eq!(one["agent"], "claude:a");
    assert_eq!(one["reviews"].as_array().map(Vec::len), Some(1));
    assert!(one["work"]["minutes"].as_f64().is_some());
    assert_eq!(one["agent_work"], false, "done: no agent work left");
    assert_eq!(
        h["working"][1]["agent_work"], true,
        "to do: agent work left"
    );
    assert_eq!(one.get("description"), None);
    assert_eq!(one.get("notes"), None);
    let two = &h["working"][1];
    for field in [
        "started_at",
        "completed_at",
        "completed_by",
        "with_user",
        "work",
        "reviews",
        "blocks",
    ] {
        assert_eq!(two.get(field), None, "{field}");
    }
    assert_eq!(h["archived"][0]["id"], "T-0");
    assert_eq!(h["archived"][0]["skipped_at"], "2025-12-01T10:00:00Z");
}
