//! The timeline's rules (what each kind of event is, the window's edges, the buckets) are atm-lib's and its tests'.
//! Here: the window and bucket each query becomes, the status each answer becomes, the `ETag`, and All projects' read
//! over the workspace's projects.

use atm_common::Error;
use atm_lib::timeline::{ReleaseMark, SprintSpan, TaskEvent, TaskEventKind, TaskEvents, Timeline};

use super::super::test_support::{
    Call, Fake, FakeProject, answer, bound, having, listed as listed_project, plain, refusals,
};
use super::*;

fn sprint(id: &str) -> SprintSpan {
    SprintSpan {
        id: id.into(),
        name: id.into(),
        state: "active",
        start: NOVEMBER,
        end: NOW,
        due: None,
        release: None,
    }
}

fn release(id: &str) -> ReleaseMark {
    ReleaseMark {
        id: id.into(),
        name: id.into(),
        state: "planned",
        at: NOW,
        planned: true,
    }
}

/// A timeline with these sprints and releases, and a task's event
fn timeline(sprints: Vec<SprintSpan>, releases: Vec<ReleaseMark>) -> Timeline {
    Timeline {
        sprints,
        releases,
        tasks: TaskEvents::Each(vec![TaskEvent {
            at: NOW,
            kind: TaskEventKind::Done,
            key: "A-1".into(),
            name: "One".into(),
        }]),
        ..Timeline::default()
    }
}

/// Now: 2026-11-20T12:00:00Z, a minute's start
const NOW: i64 = NOVEMBER + 19 * DAY + 12 * 3_600;
const DAY: i64 = 86_400;
/// 2026-11-01T00:00:00Z
const NOVEMBER: i64 = 1_793_491_200;

#[test]
fn the_query_names_the_window_and_the_bucket_the_last_30_days_by_default() {
    for (query, from, to, bucket) in [
        ("", NOW - 30 * DAY, NOW, None),
        ("bucket=week", NOW - 30 * DAY, NOW, Some(Bucket::Week)),
        (
            "from=2026-11-01&to=2026-11-02&bucket=day",
            NOVEMBER,
            NOVEMBER + 2 * DAY - 1,
            Some(Bucket::Day),
        ),
        ("from=&to=&bucket=", NOW - 30 * DAY, NOW, None),
    ] {
        let (project, calls) = bound(FakeProject::default());
        let got = answer(get_timeline_at(project.as_ref(), query, &plain(), NOW));
        assert_eq!(got.status, StatusCode::OK, "{query}");
        assert_eq!(
            calls.taken(),
            [Call::Timeline(
                "p1".into(),
                Window { from, to },
                bucket,
                NOW
            )],
            "{query}"
        );
    }
}

#[test]
fn a_window_or_bucket_that_isnt_one_is_a_bad_request_before_atm_lib_is_asked() {
    for query in [
        "from=yesterday",
        "to=2026-13-01",
        "from=2026-11-30&to=2026-11-01",
        "bucket=month",
    ] {
        let (project, calls) = bound(FakeProject::default());
        let got = answer(get_timeline_at(project.as_ref(), query, &plain(), NOW));
        assert_eq!(got.status, StatusCode::BAD_REQUEST, "{query}");
        assert_eq!(calls.taken(), Vec::<Call>::new(), "{query}");
    }
}

#[test]
fn the_timeline_is_atm_libs_answer_with_an_etag_a_poll_of_it_unchanged_is_a_304() {
    let timeline = timeline(vec![sprint("S1")], Vec::new());
    let (project, _) = bound(FakeProject {
        timeline: Ok(timeline.clone()),
        ..FakeProject::default()
    });
    let got = answer(get_timeline_at(project.as_ref(), "", &plain(), NOW));
    assert_eq!(got.unstamped(), json!(timeline));
    let tag = got.tag();
    assert_eq!(
        answer(get_timeline_at(project.as_ref(), "", &having(&tag), NOW)).status,
        StatusCode::NOT_MODIFIED
    );
    // Another answer, another tag
    let (changed, _) = bound(FakeProject::default());
    assert_eq!(
        answer(get_timeline_at(changed.as_ref(), "", &having(&tag), NOW)).status,
        StatusCode::OK
    );
}

#[test]
fn each_refusal_of_the_timeline_is_its_status() {
    for (error, status) in refusals() {
        let (project, _) = bound(FakeProject {
            timeline: Err(error.clone()),
            ..FakeProject::default()
        });
        let got = answer(get_timeline_at(project.as_ref(), "", &plain(), NOW));
        assert_eq!(got.status, status, "{error}");
        assert_eq!(got.json(), json!({"error": error.to_string()}));
    }
}

/// A workspace listing `p1`, `p2`, `gone` (missing) and `broken` (refused to open), each shown by its name upper-cased
/// (which name a project is shown by is atm-lib's rule: `ProjectListEntry::shown_name`)
fn workspace() -> Fake {
    let one = FakeProject {
        timeline: Ok(timeline(vec![sprint("S1")], Vec::new())),
        ..FakeProject::default()
    };
    let mut fake = Fake::with(one.clone());
    let listed = &mut fake.workspaces[0].1;
    listed.projects = vec![
        listed_project("p1", "/p1", false),
        listed_project("p2", "/p2", false),
        listed_project("gone", "/gone", true),
        listed_project("broken", "/broken", false),
    ];
    listed.members = vec![
        ("p1".into(), Ok(one.clone())),
        (
            "p2".into(),
            Ok(FakeProject {
                timeline: Ok(timeline(Vec::new(), vec![release("1.0")])),
                ..FakeProject::default()
            }),
        ),
        ("broken".into(), Err(Error::Refused("unreadable".into()))),
    ];
    fake
}

#[test]
fn all_projects_have_each_listed_project_s_sprints_and_releases_the_missing_and_unreadable_left_out()
 {
    let (projects, calls) = workspace().projects();
    let default = projects.source.default_workspace();
    let got = answer(get_all_timeline_at(
        default.as_ref(),
        "from=2026-11-01&to=2026-11-30",
        &plain(),
        NOW,
    ));
    assert_eq!(got.status, StatusCode::OK);
    let body = got.unstamped();
    assert_eq!(body["from"], "2026-11-01T00:00:00Z");
    // Their sprints and releases only, each named
    assert_eq!(
        body["projects"],
        json!([
            {"id": "p1", "name": "P1", "sprints": [sprint("S1")], "releases": []},
            {"id": "p2", "name": "P2", "sprints": [], "releases": [release("1.0")]},
        ])
    );
    // Each project asked for the window, without a bucket
    let window = Window {
        from: NOVEMBER,
        to: NOVEMBER + 30 * DAY - 1,
    };
    let asked: Vec<Call> = calls
        .taken()
        .into_iter()
        .filter(|c| matches!(c, Call::Timeline(..)))
        .collect();
    assert_eq!(
        asked,
        [
            Call::Timeline("p1".into(), window, None, NOW),
            Call::Timeline("p2".into(), window, None, NOW)
        ]
    );
    // Tagged: a poll of it unchanged is a 304
    let tag = got.tag();
    assert_eq!(
        answer(get_all_timeline_at(
            default.as_ref(),
            "from=2026-11-01&to=2026-11-30",
            &having(&tag),
            NOW
        ))
        .status,
        StatusCode::NOT_MODIFIED
    );
}

#[test]
fn all_projects_take_no_bucket_and_a_bad_window_is_a_bad_request() {
    let (projects, _) = workspace().projects();
    let default = projects.source.default_workspace();
    for query in ["bucket=day", "from=nope"] {
        let got = answer(get_all_timeline_at(default.as_ref(), query, &plain(), NOW));
        assert_eq!(got.status, StatusCode::BAD_REQUEST, "{query}");
    }
}

#[test]
fn now_is_the_sources_to_the_minute() {
    assert_eq!(to_the_minute(NOW + 59), NOW);
    assert_eq!(to_the_minute(NOW), NOW);
    // A project's timeline asks for it at its clock's minute: 08:00:30 is 08:00
    let (project, calls) = bound(FakeProject::default());
    let got = answer(get_timeline(project.as_ref(), "", &plain()));
    assert_eq!(got.status, StatusCode::OK);
    let minute = super::super::test_support::FAKE_NOW - 30;
    assert!(matches!(&calls.taken()[..], [Call::Timeline(_, _, None, at)] if *at == minute));
    // All projects' at the workspace's
    let (projects, calls) = Fake::with(FakeProject::default()).projects();
    let default = projects.source.default_workspace();
    calls.taken();
    answer(get_all_timeline(default.as_ref(), "", &plain()));
    assert!(
        calls
            .taken()
            .iter()
            .any(|c| matches!(c, Call::Timeline(_, _, None, at) if *at == minute))
    );
}
