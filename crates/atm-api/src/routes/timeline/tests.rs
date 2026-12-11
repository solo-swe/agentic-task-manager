//! The timeline's rules (what each kind of event is, the window's edges, the buckets) are atm-lib's and its tests'.
//! Here, on fixtures: the window and bucket each query becomes, atm-lib's answer at the clock's minute, the `ETag`, and
//! All projects' read over the workspace's projects.

use std::sync::Arc;
use std::time::Duration;

use atm_common::{FixedClock, Instant};
use atm_lib::MemoryStore;
use atm_lib::runtime::MemoryRuntime;

use super::super::test_support::{
    Answer, NOW, add_task, answer, having, plain, project_with, query,
};
use super::*;
use serde_json::{Value, json};

/// [`NOW`] (08:00:30) to the minute: 08:00:00
const MINUTE: Instant = Instant::from_unix_seconds(1_777_622_400);
/// 2026-04-01T00:00:00Z
const APRIL: Instant = Instant::from_unix_seconds(1_775_001_600);

/// `n` seconds
fn seconds(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// `n` days
fn days(n: u64) -> Duration {
    seconds(n * 86_400)
}

#[test]
fn the_tests_times_are_the_ones_written() {
    assert_eq!(MINUTE, NOW - seconds(30));
    assert_eq!(MINUTE.to_string(), "2026-05-01T08:00:00Z");
    assert_eq!(APRIL.to_string(), "2026-04-01T00:00:00Z");
}

/// The task data of a project with the sprint `S1` going since April, the release `1.0` planned for May 10th, and a
/// task done this morning.
fn planned(key: &str) -> MemoryStore {
    project_with(
        &json!([{
            "id": format!("{key}-1"), "name": "One", "status": "done",
            "created_at": "2026-04-02T09:00:00Z", "completed_at": "2026-05-01T07:00:00Z",
        }]),
        &json!({
            "project": key, "key": key,
            "sprints": [{"id": "S1", "state": "active", "start": "2026-04-01T09:00:00Z", "due": "2026-05-15"}],
            "releases": [{"id": "1.0", "target": "2026-05-10"}],
        }),
    )
}

fn get(project: &Member, text: &str, request: &HeaderMap) -> Answer {
    answer(get_timeline(project, &query(text), request))
}

fn get_all(fixture: &MemoryRuntime, text: &str, request: &HeaderMap) -> Answer {
    let workspaces = fixture.workspaces();
    answer(get_all_timeline(
        &workspaces.default_workspace(),
        &query(text),
        request,
    ))
}

/// atm-lib's timeline of `project` for the window and bucket, at the clock's minute.
fn timeline_of(project: &Member, window: Window, bucket: Option<Bucket>) -> Value {
    json!(timeline::timeline(&project.project().unwrap(), window, bucket, MINUTE).unwrap())
}

#[test]
fn the_query_names_the_window_and_the_bucket_the_last_30_days_by_default() {
    let project = MemoryRuntime::of(planned("APP")).member("p1");
    for (text, from, to, bucket) in [
        ("", MINUTE - days(30), MINUTE, None),
        ("bucket=week", MINUTE - days(30), MINUTE, Some(Bucket::Week)),
        (
            "from=2026-04-01&to=2026-04-02&bucket=day",
            APRIL,
            APRIL + days(2) - seconds(1),
            Some(Bucket::Day),
        ),
        ("from=&to=&bucket=", MINUTE - days(30), MINUTE, None),
    ] {
        let got = get(&project, text, &plain());
        assert_eq!(got.status, StatusCode::OK, "{text}");
        assert_eq!(
            got.unstamped(),
            timeline_of(&project, Window { from, to }, bucket),
            "{text}"
        );
    }
}

#[test]
fn a_window_or_bucket_that_isnt_one_is_a_bad_request() {
    let project = MemoryRuntime::of(planned("APP")).member("p1");
    for text in [
        "from=yesterday",
        "to=2026-13-01",
        "from=2026-11-30&to=2026-11-01",
        "bucket=month",
    ] {
        let got = get(&project, text, &plain());
        assert_eq!(got.status, StatusCode::BAD_REQUEST, "{text}");
        assert_ne!(got.error(), "", "{text}");
        assert_eq!(got.tag(), "", "{text}");
    }
}

/// Tagged by what it holds: a poll of it unchanged is a 304, until the data or the minute changes (a sprint going
/// runs to now)
#[test]
fn the_timeline_is_a_304_until_its_data_or_the_minute_changes() {
    let fixture = MemoryRuntime::of(planned("APP"));
    let tag = get(&fixture.member("p1"), "", &plain()).tag();
    assert_ne!(tag, "");
    let again = get(&fixture.member("p1"), "", &having(&tag));
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    assert_eq!(again.body, b"");
    // Later in the same minute: the same
    let mut later = fixture.member("p1");
    later.runtime = later
        .runtime
        .clone()
        .with_clock(Arc::new(FixedClock::at(NOW + seconds(29))));
    assert_eq!(
        get(&later, "", &having(&tag)).status,
        StatusCode::NOT_MODIFIED
    );
    // The next minute: the sprint going is a minute longer
    let mut next = fixture.member("p1");
    next.runtime = next
        .runtime
        .clone()
        .with_clock(Arc::new(FixedClock::at(NOW + seconds(30))));
    let moved = get(&next, "", &having(&tag));
    assert_eq!(moved.status, StatusCode::OK);
    assert_ne!(moved.tag(), tag);
    // Another task done: another tag
    add_task(
        &fixture,
        &json!({"id": "APP-2", "name": "Two", "status": "done",
                "created_at": "2026-04-02T09:00:00Z", "completed_at": "2026-05-01T07:30:00Z"}),
    );
    let changed = get(&fixture.member("p1"), "", &having(&tag));
    assert_eq!(changed.status, StatusCode::OK);
    assert_ne!(changed.tag(), tag);
}

/// A workspace listing `p1` and `p2` (in memory), `gone` (its folder missing) and `broken` (a folder whose task file
/// isn't one)
fn workspace(dir: &atm_common::test_dir::TestDir) -> MemoryRuntime {
    dir.with_file(
        &format!("broken/{}/tasks.json", atm_common::TASK_DIR),
        "not JSON",
    );
    MemoryRuntime::default()
        .listing("default", "p1", planned("ONE"))
        .listing(
            "default",
            "p2",
            project_with(&json!([]), &json!({"project": "Two"})),
        )
        .listing_folder("default", "gone", &dir.path().join("gone"))
        .listing_folder("default", "broken", &dir.path().join("broken"))
}

#[test]
fn all_projects_have_each_listed_projects_sprints_and_releases_the_missing_and_unreadable_left_out()
{
    let dir = atm_common::test_dir::TestDir::new();
    let fixture = workspace(&dir);
    let text = "from=2026-04-01&to=2026-05-31";
    let got = get_all(&fixture, text, &plain());
    assert_eq!(got.status, StatusCode::OK);
    let body = got.unstamped();
    assert_eq!(body["from"], "2026-04-01T00:00:00Z");
    assert_eq!(body["to"], "2026-05-31T23:59:59Z");
    // Their sprints and releases only, each named as its workspace shows it
    let window = Window {
        from: APRIL,
        to: APRIL + days(61) - seconds(1),
    };
    let one = timeline_of(&fixture.member("p1"), window, None);
    assert_eq!(
        body["projects"],
        json!([
            {"id": "p1", "name": "ONE", "sprints": one["sprints"], "releases": one["releases"]},
            {"id": "p2", "name": "p2", "sprints": [], "releases": []},
        ])
    );
    assert_eq!(body["projects"][0]["sprints"][0]["id"], "S1");
    assert_eq!(body["projects"][0]["releases"][0]["id"], "1.0");
    // Tagged: a poll of it unchanged is a 304
    let again = get_all(&fixture, text, &having(&got.tag()));
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
}

#[test]
fn all_projects_take_no_bucket_and_a_bad_window_is_a_bad_request() {
    let fixture = MemoryRuntime::of(planned("APP"));
    for text in ["bucket=day", "bucket=month", "from=nope"] {
        let got = get_all(&fixture, text, &plain());
        assert_eq!(got.status, StatusCode::BAD_REQUEST, "{text}");
        assert_ne!(got.error(), "", "{text}");
    }
    assert_eq!(
        get_all(&fixture, "bucket=day", &plain()).error(),
        "All projects' timeline has no tasks to bucket"
    );
}

#[test]
fn all_projects_of_an_empty_workspace_are_none() {
    let got = get_all(&MemoryRuntime::default(), "", &plain());
    assert_eq!(got.status, StatusCode::OK);
    assert_eq!(got.unstamped()["projects"], json!([]));
}

#[test]
fn the_timeline_of_a_project_that_cant_be_opened_is_its_error_untagged() {
    let dir = atm_common::test_dir::TestDir::new();
    let broken = super::super::test_support::unopenable(&dir);
    let got = answer(get_timeline(&broken, &query(""), &plain()));
    assert_eq!(got.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(got.tag(), "");
}

#[test]
fn now_is_to_the_minute() {
    assert_eq!(to_the_minute(MINUTE + seconds(59)), MINUTE);
    assert_eq!(to_the_minute(MINUTE), MINUTE);
    assert_eq!(to_the_minute(MINUTE - seconds(1)), MINUTE - seconds(60));
}
