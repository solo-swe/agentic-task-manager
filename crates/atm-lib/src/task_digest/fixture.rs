use atm_common::Task;
use atm_db::MemoryStore;
use serde_json::{Value, json};

use crate::project::Project;
use crate::runtime::MemoryRuntime;

fn tasks(list: Value) -> Vec<Task> {
    serde_json::from_value(list).expect("tasks")
}

pub(crate) fn project_of_every_kind_of_task() -> Project {
    MemoryRuntime::of(store_of_every_kind_of_task()).open("p1")
}

pub(crate) fn store_of_every_kind_of_task() -> MemoryStore {
    let working = json!([
        {"id": "T-1", "number": 1, "name": "Done", "status": "done", "type": "feature", "priority": "P1",
         "labels": ["ui"], "components": ["app"], "sprint": "S1", "started_by": "claude:a",
         "created_at": "2026-12-01T09:00:00Z", "started_at": "2026-12-02T09:00:00Z",
         "review_requested_at": "2026-12-03T09:00:00Z", "completed_at": "2026-12-04T09:00:00Z",
         "sprint_history": [{"sprint": "S1", "from": "2026-12-01T09:00:00Z"}],
         "notes": [{"at": "2026-12-04T10:00:00Z", "text": "a note"}], "description": "long"},
        {"id": "T-2", "number": 2, "name": "Skipped", "status": "skipped", "sprint": "S1",
         "created_at": "2026-12-01T09:00:00Z", "skipped_at": "2026-12-05T09:00:00Z"},
        {"id": "T-3", "number": 3, "name": "Working", "status": "in_progress", "sprint": "S2",
         "dependencies": ["T-1"], "started_by": "claude:b", "created_at": "2026-12-06T09:00:00Z",
         "started_at": "2026-12-07T09:00:00Z"},
        {"id": "T-4", "number": 4, "name": "In review", "status": "in_review", "sprint": "S2",
         "release": "2.0", "created_at": "2026-12-06T09:00:00Z", "started_at": "2026-12-07T09:00:00Z",
         "review_requested_at": "2026-12-08T09:00:00Z", "review_rounds": 2},
        {"id": "T-5", "number": 5, "name": "Blocked", "status": "blocked", "sprint": "S2",
         "created_at": "2026-12-06T09:00:00Z", "blocked_at": "2026-12-09T09:00:00Z",
         "waiting_on": "user"},
        {"id": "T-6", "number": 6, "name": "Ready", "status": "todo", "sprint": "S2", "priority": "P0",
         "dependencies": ["T-1", "A-1"], "created_at": "2026-12-06T09:00:00Z"},
        {"id": "T-7", "number": 7, "name": "Waiting", "status": "todo", "sprint": "S3",
         "dependencies": ["T-3"], "created_at": "2026-12-06T09:00:00Z", "with": "user"},
        {"id": "T-8", "number": 8, "name": "Backlog", "status": "todo", "labels": ["api"],
         "created_at": "2026-12-06T09:00:00Z"},
        {"id": "T-9", "number": 9, "name": "Odd status", "status": "nonsense", "sprint": "S2"},
        {"id": "LEGACY-A", "name": "No number either", "status": "done", "sprint": "S1",
         "completed_at": "2026-12-04T12:00:00Z"},
        {"id": "LEGACY-B", "name": "No number", "status": "todo", "sprint": "S2"}
    ]);
    let archive = json!([
        {"id": "A-1", "number": 100, "name": "Old", "status": "done", "sprint": "S0",
         "completed_at": "2026-11-01T09:00:00Z"},
        {"id": "A-2", "number": 101, "name": "Old skipped", "status": "skipped",
         "skipped_at": "2026-11-02T09:00:00Z"}
    ]);
    let meta = json!({
        "key": "ATM",
        "format": 2,
        "sprints": [
            {"id": "S0", "state": "closed", "release": "1.0"},
            {"id": "S1", "state": "closed", "release": "1.0", "started_at": "2026-12-01T00:00:00Z",
             "closed_at": "2026-12-05T23:00:00Z"},
            {"id": "S2", "state": "active", "release": "2.0", "started_at": "2026-12-06T00:00:00Z"},
            {"id": "S3", "state": "planned"}
        ],
        "releases": [{"id": "1.0", "state": "released"}, {"id": "2.0"}]
    });
    MemoryStore::new(
        tasks(working),
        tasks(archive),
        meta.as_object().expect("meta"),
    )
    .expect("a store")
}
