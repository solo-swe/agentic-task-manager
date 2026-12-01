use atm_common::Task;
use serde_json::{Value, json};

use super::*;

fn task(v: Value) -> Task {
    match v {
        Value::Object(m) => m,
        other => panic!("not a task: {other}"),
    }
}

fn t(iso: &str) -> i64 {
    parse_iso(iso).unwrap()
}

/// November 2026, the whole month
fn november() -> Window {
    Window::new(t("2026-11-01T00:00:00Z"), t("2026-11-30T23:59:59Z")).unwrap()
}

const NOW: &str = "2026-11-20T12:00:00Z";

/// The status's kind as a project with the default statuses has it
fn kind(task: &Task) -> Option<Kind> {
    match task.get("status").and_then(Value::as_str) {
        Some("done") => Some(Kind::Done),
        Some("skipped") => Some(Kind::Skipped),
        Some("in_progress") => Some(Kind::Active),
        Some("todo") => Some(Kind::Todo),
        _ => None,
    }
}

fn key(task: &Task) -> String {
    task.get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn events(sources: &Sources, window: Window, bucket: Option<Bucket>) -> Value {
    events_in(sources, &kind, &key, window, bucket, t(NOW))
}

#[test]
fn a_window_starts_before_it_ends_and_holds_both_its_edges() {
    assert!(Window::new(5, 4).is_err());
    let w = Window::new(5, 9).unwrap();
    for (at, held) in [(4, false), (5, true), (9, true), (10, false)] {
        assert_eq!(w.holds(at), held, "{at}");
    }
    assert!(Window::new(5, 5).is_ok(), "an instant is a window");
}

#[test]
fn buckets_start_at_midnight_utc_and_on_monday() {
    // 2026-11-25 is a Wednesday
    let wednesday = t("2026-11-25T15:30:00Z");
    assert_eq!(
        format_iso(Bucket::Day.start_of(wednesday)),
        "2026-11-25T00:00:00Z"
    );
    assert_eq!(
        format_iso(Bucket::Week.start_of(wednesday)),
        "2026-11-23T00:00:00Z"
    );
    // A Monday and a Sunday: the same week
    for day in ["2026-11-23T00:00:00Z", "2026-11-29T23:59:59Z"] {
        assert_eq!(
            format_iso(Bucket::Week.start_of(t(day))),
            "2026-11-23T00:00:00Z",
            "{day}"
        );
    }
    assert!(Bucket::parse("month").is_err());
    assert_eq!(Bucket::parse("week").unwrap(), Bucket::Week);
}

#[test]
fn tasks_started_and_done_in_the_window_the_archives_too_never_the_other_changes() {
    let tasks = [
        // Started in the window, still going
        task(
            json!({"id": "T-1", "name": "One", "status": "in_progress", "started_at": "2026-11-02T09:00:00Z"}),
        ),
        // Started before, done in it
        task(json!({"id": "T-2", "name": "Two", "status": "done",
            "started_at": "2026-10-30T09:00:00Z", "completed_at": "2026-11-03T09:00:00Z"})),
        // Skipped: its completed_at is no done
        task(
            json!({"id": "T-3", "name": "Three", "status": "skipped", "completed_at": "2026-11-04T09:00:00Z"}),
        ),
        // At the window's last second: in
        task(
            json!({"id": "T-4", "name": "Four", "status": "in_progress", "started_at": "2026-11-30T23:59:59Z"}),
        ),
        // After it: out
        task(
            json!({"id": "T-5", "name": "Five", "status": "in_progress", "started_at": "2026-12-01T00:00:00Z"}),
        ),
    ];
    let archived = [
        // Archived: done, though its status is another vocabulary's
        task(
            json!({"id": "T-0", "name": "Old", "status": "finished", "completed_at": "2026-11-05T09:00:00Z"}),
        ),
        task(
            json!({"id": "T-9", "name": "Dropped", "status": "skipped", "completed_at": "2026-11-05T10:00:00Z"}),
        ),
    ];
    let sources = Sources {
        tasks: tasks
            .iter()
            .map(|t| (t, false))
            .chain(archived.iter().map(|t| (t, true)))
            .collect(),
        ..Sources::default()
    };
    let timeline = events(&sources, november(), None);
    let seen: Vec<(String, String)> = timeline["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["key"].as_str().unwrap().into(),
                e["kind"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("T-1".into(), "started".into()),
            ("T-2".into(), "done".into()),
            ("T-0".into(), "done".into()),
            ("T-4".into(), "started".into()),
        ],
        "oldest first"
    );
    assert_eq!(timeline["tasks"][0]["name"], "One");
    // Per week (from Monday 2 November): counts, a bucket only where something happened
    let weekly = events(&sources, november(), Some(Bucket::Week));
    assert_eq!(weekly["bucket"], "week");
    assert_eq!(
        weekly["tasks"],
        json!([
            {"start": "2026-11-02T00:00:00Z", "started": 1, "done": 2},
            {"start": "2026-11-30T00:00:00Z", "started": 1, "done": 0},
        ])
    );
    let daily = events(&sources, november(), Some(Bucket::Day));
    assert_eq!(daily["tasks"].as_array().unwrap().len(), 4);
}

#[test]
fn sprints_overlapping_the_window_one_going_runs_to_now_a_planned_one_only_with_dates() {
    let sources = Sources {
        sprints: vec![
            json!({"id": "S1", "name": "Before", "state": "closed",
                "started_at": "2026-10-01T09:00:00Z", "closed_at": "2026-10-20T09:00:00Z"}),
            json!({"id": "S2", "name": "Across", "state": "closed",
                "started_at": "2026-10-25T09:00:00Z", "closed_at": "2026-11-05T09:00:00Z"}),
            json!({"id": "S3", "state": "active", "started_at": "2026-11-10T09:00:00Z", "due": "2026-11-24"}),
            json!({"id": "S4", "name": "Planned", "state": "planned", "due": "2026-11-28", "release": "1.0"}),
            json!({"id": "S5", "name": "Undated", "state": "planned"}),
            json!({"id": "S6", "name": "Later", "state": "planned", "due": "2026-12-15"}),
        ],
        ..Sources::default()
    };
    let timeline = events(&sources, november(), None);
    let ids: Vec<&str> = timeline["sprints"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["S2", "S3", "S4"]);
    assert_eq!(
        timeline["sprints"][1]["name"], "S3",
        "named by its id without a name"
    );
    assert_eq!(timeline["sprints"][1]["end"], NOW, "still going: to now");
    assert_eq!(timeline["sprints"][2]["start"], "2026-11-28T00:00:00Z");
    assert_eq!(timeline["sprints"][2]["release"], "1.0");
}

#[test]
fn releases_made_or_planned_in_the_window() {
    let sources = Sources {
        releases: vec![
            json!({"id": "0.44.0", "state": "released", "released_at": "2026-11-24T09:00:00Z"}),
            json!({"id": "0.45.0", "state": "planned", "target": "2026-11-30"}),
            json!({"id": "0.43.0", "state": "released", "released_at": "2026-10-23T09:00:00Z"}),
            json!({"id": "1.0", "state": "planned"}),
        ],
        ..Sources::default()
    };
    let timeline = events(&sources, november(), None);
    assert_eq!(
        timeline["releases"],
        json!([
            {"id": "0.44.0", "name": "0.44.0", "state": "released", "at": "2026-11-24T09:00:00Z", "planned": false},
            {"id": "0.45.0", "name": "0.45.0", "state": "planned", "at": "2026-11-30T00:00:00Z", "planned": true},
        ])
    );
}

#[test]
fn reviews_open_in_the_window_with_their_rounds_in_it_and_a_decision_when_decided() {
    let review = |reference: &str, status: &str, created: &str, updated: &str, rounds: &[&str]| {
        ReviewDates {
            reference: reference.into(),
            title: format!("{reference} title"),
            status: status.into(),
            created: created.into(),
            updated: updated.into(),
            rounds: rounds.iter().map(|r| (*r).to_string()).collect(),
        }
    };
    let sources = Sources {
        reviews: vec![
            review(
                "CR-1",
                "approved",
                "2026-10-28T09:00:00Z",
                "2026-11-02T09:00:00Z",
                &["2026-10-28T09:00:00Z", "2026-11-01T09:00:00Z"],
            ),
            review(
                "CR-2",
                "waiting",
                "2026-11-10T09:00:00Z",
                "2026-11-10T09:00:00Z",
                &["2026-11-10T09:00:00Z"],
            ),
            review(
                "CR-3",
                "closed",
                "2026-10-01T09:00:00Z",
                "2026-10-05T09:00:00Z",
                &[],
            ),
            // Waiting since before the window: still open across it
            review(
                "CR-4",
                "changes_requested",
                "2026-10-20T09:00:00Z",
                "2026-11-25T09:00:00Z",
                &[],
            ),
        ],
        ..Sources::default()
    };
    let timeline = events(&sources, november(), None);
    let reviews = timeline["reviews"].as_array().unwrap();
    let refs: Vec<&str> = reviews
        .iter()
        .map(|r| r["reference"].as_str().unwrap())
        .collect();
    assert_eq!(refs, ["CR-1", "CR-2", "CR-4"]);
    assert_eq!(reviews[0]["decided"], "2026-11-02T09:00:00Z");
    assert_eq!(
        reviews[0]["rounds"],
        json!(["2026-11-01T09:00:00Z"]),
        "only the window's"
    );
    assert_eq!(reviews[1]["decided"], Value::Null);
    assert_eq!(
        reviews[2]["decided"],
        Value::Null,
        "changes asked is no decision"
    );
}

#[test]
fn inbox_items_added_and_decided_in_the_window_the_archives_too() {
    let sources = Sources {
        inbox: vec![
            json!({"id": "IN-1", "state": "created", "created_at": "2026-11-03T09:00:00Z"}),
            json!({"id": "IN-2", "state": "injected", "created_at": "2026-10-30T09:00:00Z", "decided_at": "2026-11-04T09:00:00Z"}),
            json!({"id": "IN-3", "state": "discarded", "created_at": "2026-11-05T09:00:00Z", "decided_at": "2026-11-05T10:00:00Z"}),
            json!({"id": "IN-4", "state": "created", "created_at": "2026-12-02T09:00:00Z"}),
            // Restored: once decided, open again, its decision gone
            json!({"id": "IN-5", "state": "created", "created_at": "2026-10-01T09:00:00Z"}),
        ],
        ..Sources::default()
    };
    let timeline = events(&sources, november(), None);
    assert_eq!(
        timeline["inbox"],
        json!([
            {"at": "2026-11-03T09:00:00Z", "kind": "added", "id": "IN-1"},
            {"at": "2026-11-04T09:00:00Z", "kind": "injected", "id": "IN-2"},
            {"at": "2026-11-05T09:00:00Z", "kind": "added", "id": "IN-3"},
            {"at": "2026-11-05T10:00:00Z", "kind": "discarded", "id": "IN-3"},
        ])
    );
}

#[test]
fn an_empty_project_has_an_empty_timeline_with_its_window() {
    let timeline = events(&Sources::default(), november(), Some(Bucket::Day));
    assert_eq!(
        timeline,
        json!({
            "from": "2026-11-01T00:00:00Z", "to": "2026-11-30T23:59:59Z", "bucket": "day",
            "sprints": [], "releases": [], "tasks": [], "reviews": [], "inbox": [],
        })
    );
}

#[test]
fn a_project_s_timeline_reads_its_store_the_archive_included() {
    let store = atm_db::MemoryStore::new(
        vec![task(json!({"id": "T-1", "name": "One", "status": "done",
            "started_at": "2026-11-02T09:00:00Z", "completed_at": "2026-11-03T09:00:00Z"}))],
        vec![task(json!({"id": "T-0", "name": "Old", "status": "done", "completed_at": "2026-11-01T09:00:00Z"}))],
        &serde_json::Map::new(),
    )
    .unwrap()
    .with_inbox(
        json!({"version": 1, "next": 2, "items": [{"id": "IN-1", "state": "created", "created_at": "2026-11-04T09:00:00Z"}]}),
        atm_common::inbox::empty_inbox(),
    );
    let project = Project::new(Box::new(store));
    let timeline = timeline(&project, november(), None, t(NOW)).unwrap();
    assert_eq!(timeline["tasks"].as_array().unwrap().len(), 3);
    assert_eq!(timeline["inbox"][0]["id"], "IN-1");
    assert_eq!(timeline["reviews"], json!([]), "no folder: no reviews");
}
