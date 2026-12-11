//! A task's pull request, its merge, and the releases a merge completes (ATM-918), on the in-memory store.

use atm_common::{Instant, ReleaseId, TaskId};
use serde_json::{Value, json};

use super::super::test_support::{NOW, project, stored, tid};

fn release(id: &str) -> ReleaseId {
    ReleaseId::parse(id).unwrap()
}
use super::{MergeRecord, PendingRelease, record_merge, record_pr};
use crate::project::Project;

/// A time as the tests write it
fn at(text: &str) -> Instant {
    Instant::parse(text).expect("a time")
}

const URL: &str = "https://github.com/solo/atm/pull/7";

fn with(meta: Value, tasks: Value) -> Project {
    project(meta, tasks, json!([]), json!({}), "claude:me")
}

#[test]
fn a_pr_is_recorded_on_each_task_it_contains_and_a_merge_before_it_is_forgotten() {
    let mut p = with(
        json!({}),
        json!([
            {"id": "T-1", "status": "done", "merged_at": "2026-04-01T00:00:00Z"},
            {"id": "T-2", "status": "done"}
        ]),
    );
    let recorded = record_pr(&mut p, &[tid("T-1"), tid("T-2")], 7, URL).unwrap();
    assert_eq!(recorded, ["T-1", "T-2"]);
    let t1 = stored(&p, "T-1");
    assert_eq!(t1["pr"], json!({"number": 7, "url": URL}));
    assert_eq!(t1.get("merged_at"), None, "a new PR isn't merged yet");
    assert_eq!(t1["updated_at"], json!(NOW));
}

#[test]
fn a_pr_needs_a_positive_number_a_web_address_and_known_tasks() {
    let mut p = with(json!({}), json!([{"id": "T-1", "status": "done"}]));
    let refused = |p: &mut Project, ids: &[&str], number, url| {
        let ids: Vec<TaskId> = ids.iter().map(|i| tid(i)).collect();
        record_pr(p, &ids, number, url).unwrap_err().to_string()
    };
    for number in [0, -3] {
        assert_eq!(
            refused(&mut p, &["T-1"], number, URL),
            "--number must be a positive whole number"
        );
    }
    for url in ["javascript:alert(1)", "github.com/x", "https://a b"] {
        assert!(
            refused(&mut p, &["T-1"], 7, url)
                .starts_with("--url must be an http:// or https:// address"),
            "{url}"
        );
    }
    // One unknown task refuses them all: none recorded
    assert!(refused(&mut p, &["T-1", "T-9"], 7, URL).contains("T-9"));
    assert_eq!(stored(&p, "T-1").get("pr"), None);
}

#[test]
fn a_merge_is_recorded_once_on_each_task_of_its_pr() {
    let mut p = with(
        json!({}),
        json!([
            {"id": "T-1", "status": "done", "pr": {"number": 7, "url": URL}},
            {"id": "T-2", "status": "done", "pr": {"number": 7, "url": URL}, "merged_at": "2026-04-01T00:00:00Z"},
            {"id": "T-3", "status": "done", "pr": {"number": 8, "url": URL}}
        ]),
    );
    let merged = record_merge(&mut p, 7, Some(at("2026-04-30T12:00:00Z"))).unwrap();
    assert_eq!(
        merged,
        MergeRecord {
            pr: 7,
            tasks: vec![tid("T-1")],
            already: vec![tid("T-2")],
            released: vec![],
            pending: vec![],
        }
    );
    // Served with no release pending as an empty map
    assert_eq!(
        serde_json::to_value(&merged).unwrap(),
        json!({"pr": 7, "tasks": ["T-1"], "already": ["T-2"], "released": [], "pending": {}})
    );
    assert_eq!(
        stored(&p, "T-1")["merged_at"],
        json!("2026-04-30T12:00:00Z")
    );
    assert_eq!(
        stored(&p, "T-2")["merged_at"],
        json!("2026-04-01T00:00:00Z")
    );
    assert_eq!(stored(&p, "T-3").get("merged_at"), None);
    // Without a time: now, by the project's clock
    let mut later = with(
        json!({}),
        json!([{"id": "T-1", "status": "done", "pr": {"number": 7}}]),
    );
    record_merge(&mut later, 7, None).unwrap();
    assert_eq!(stored(&later, "T-1")["merged_at"], json!(NOW));
}

#[test]
fn a_merge_needs_a_task_in_its_pr() {
    let mut p = with(
        json!({}),
        json!([{"id": "T-1", "status": "done", "pr": {"number": 7}}]),
    );
    assert_eq!(
        record_merge(&mut p, 9, None).unwrap_err().to_string(),
        "no task records PR #9 (atm vcs pr records it)"
    );
}

#[test]
fn a_merge_releases_the_planned_releases_it_completes_when_their_last_task_was_merged() {
    let meta = json!({
        "releases": [{"id": "1.0"}, {"id": "2.0"}, {"id": "0.9", "state": "released"}, {"id": "10.0"}],
        "sprints": [{"id": "S1", "release": "2.0"}]
    });
    let mut p = with(
        meta,
        json!([
            // 1.0: this PR's task, one merged in a later PR recorded before, and a skipped one
            {"id": "T-1", "status": "done", "release": "1.0", "pr": {"number": 7, "url": URL}},
            {"id": "T-2", "status": "done", "release": "1.0", "merged_at": "2026-05-03T00:00:00Z"},
            {"id": "T-3", "status": "skipped", "release": "1.0"},
            // 2.0, by its sprint: one of its tasks isn't merged
            {"id": "T-4", "status": "done", "sprint": "S1", "pr": {"number": 7}},
            {"id": "T-5", "status": "in_progress", "sprint": "S1"},
            // 0.9 is released already: left as it is
            {"id": "T-6", "status": "done", "release": "0.9", "pr": {"number": 7}},
            // 10.0: two of its tasks aren't merged
            {"id": "T-7", "status": "done", "release": "10.0", "pr": {"number": 7}},
            {"id": "T-8", "status": "todo", "release": "10.0"},
            {"id": "T-9", "status": "in_review", "release": "10.0", "pr": {"number": 8}}
        ]),
    );
    let merged = record_merge(&mut p, 7, Some(at("2026-05-02T00:00:00Z"))).unwrap();
    assert_eq!(merged.released, ["1.0"]);
    assert_eq!(
        merged.pending,
        [
            PendingRelease {
                release: release("2.0"),
                waiting: vec![tid("T-5")]
            },
            PendingRelease {
                release: release("10.0"),
                waiting: vec![tid("T-8"), tid("T-9")]
            },
        ]
    );
    // Served as a map, in the releases' order
    let served = serde_json::to_value(&merged).unwrap();
    assert_eq!(
        served["pending"],
        json!({"2.0": ["T-5"], "10.0": ["T-8", "T-9"]})
    );
    assert_eq!(
        served["pending"]
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        ["2.0", "10.0"]
    );
    let stored = serde_json::to_value(p.store().record().unwrap()).unwrap();
    let releases = &stored["meta"]["releases"];
    assert_eq!(
        releases[0],
        json!({"id": "1.0", "state": "released", "pr": {"number": 7, "url": URL}, "released_at": "2026-05-03T00:00:00Z"})
    );
    assert_eq!(releases[1], json!({"id": "2.0"}));
    assert_eq!(releases[2], json!({"id": "0.9", "state": "released"}));
}

#[test]
fn a_release_completed_by_a_pr_without_an_address_records_only_its_number() {
    let mut p = with(
        json!({"releases": [{"id": "1.0"}]}),
        json!([{"id": "T-1", "status": "done", "release": "1.0", "pr": {"number": 7}}]),
    );
    record_merge(&mut p, 7, Some(at("2026-05-02T00:00:00Z"))).unwrap();
    assert_eq!(
        serde_json::to_value(p.store().record().unwrap()).unwrap()["meta"]["releases"][0],
        json!({"id": "1.0", "state": "released", "pr": {"number": 7}, "released_at": "2026-05-02T00:00:00Z"})
    );
}

#[test]
fn a_project_without_releases_releases_nothing() {
    let mut p = with(
        json!({}),
        json!([{"id": "T-1", "status": "done", "release": "1.0", "pr": {"number": 7}}]),
    );
    let merged = record_merge(&mut p, 7, None).unwrap();
    assert_eq!((merged.released, merged.pending), (vec![], vec![]));
}
