use atm_common::Task;
use atm_common::inbox::Inbox;
use serde_json::{Value, json};

use super::*;

fn task(v: Value) -> Task {
    serde_json::from_value::<Task>(v).expect("a task is an object")
}

fn t(iso: &str) -> Instant {
    Instant::parse(iso).unwrap()
}

fn s(seconds: i64) -> Instant {
    Instant::from_unix_seconds(seconds)
}

fn november() -> Window {
    Window::new(t("2026-11-01T00:00:00Z"), t("2026-11-30T23:59:59Z")).unwrap()
}

const NOW: &str = "2026-11-20T12:00:00Z";

fn kind(task: &Task) -> Option<Kind> {
    match task.status().map(atm_common::StatusId::as_str) {
        Some("done") => Some(Kind::Done),
        Some("skipped") => Some(Kind::Skipped),
        Some("in_progress") => Some(Kind::Active),
        Some("todo") => Some(Kind::Todo),
        _ => None,
    }
}

fn key(task: &Task) -> String {
    task.id().map(ToString::to_string).unwrap_or_default()
}

fn events(sources: &Sources, window: Window, bucket: Option<Bucket>) -> Value {
    json!(events_in(sources, &kind, &key, window, bucket, t(NOW)))
}

#[test]
fn a_window_starts_before_it_ends_and_holds_both_its_edges() {
    assert!(Window::new(s(5), s(4)).is_err());
    let w = Window::new(s(5), s(9)).unwrap();
    for (at, held) in [(4, false), (5, true), (9, true), (10, false)] {
        assert_eq!(w.holds(s(at)), held, "{at}");
    }
    assert!(Window::new(s(5), s(5)).is_ok(), "an instant is a window");
}

#[test]
fn buckets_start_at_midnight_utc_and_on_monday() {
    let wednesday = t("2026-11-25T15:30:00Z");
    assert_eq!(
        Bucket::Day.start_of(wednesday).to_string(),
        "2026-11-25T00:00:00Z"
    );
    assert_eq!(
        Bucket::Week.start_of(wednesday).to_string(),
        "2026-11-23T00:00:00Z"
    );
    for day in ["2026-11-23T00:00:00Z", "2026-11-29T23:59:59Z"] {
        assert_eq!(
            Bucket::Week.start_of(t(day)).to_string(),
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
        task(
            json!({"id": "T-1", "name": "One", "status": "in_progress", "started_at": "2026-11-02T09:00:00Z"}),
        ),
        task(json!({"id": "T-2", "name": "Two", "status": "done",
            "started_at": "2026-10-30T09:00:00Z", "completed_at": "2026-11-03T09:00:00Z"})),
        task(
            json!({"id": "T-3", "name": "Three", "status": "skipped", "completed_at": "2026-11-04T09:00:00Z"}),
        ),
        task(
            json!({"id": "T-4", "name": "Four", "status": "in_progress", "started_at": "2026-11-30T23:59:59Z"}),
        ),
        task(
            json!({"id": "T-5", "name": "Five", "status": "in_progress", "started_at": "2026-12-01T00:00:00Z"}),
        ),
    ];
    let archived = [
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

fn spans(timeline: &Value) -> Vec<(String, String, String)> {
    timeline["sprints"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            let field = |k: &str| s[k].as_str().unwrap().to_owned();
            (field("id"), field("start"), field("end"))
        })
        .collect()
}

#[test]
fn sprints_overlapping_the_window_by_their_start_and_end_one_going_runs_to_now() {
    let sources = Sources {
        sprints: sprints(json!([
            {"id": "S1", "state": "closed", "start": "2026-10-01T09:00:00Z", "end": "2026-10-20T09:00:00Z"},
            {"id": "S2", "state": "closed", "start": "2026-10-25T09:00:00Z", "end": "2026-11-05T09:00:00Z"},
            {"id": "S3", "name": "Third", "state": "active", "start": "2026-11-10T09:00:00Z", "due": "2026-11-24"},
            {"id": "S4", "state": "planned", "due": "2026-11-28", "release": "1.0"},
            {"id": "S5", "state": "planned"},
            {"id": "S6", "due": "2026-12-15"},
        ])),
        ..Sources::default()
    };
    let timeline = events(&sources, november(), None);
    let span = |id: &str, start: &str, end: &str| (id.to_owned(), start.to_owned(), end.to_owned());
    assert_eq!(
        spans(&timeline),
        [
            span("S2", "2026-10-25T09:00:00Z", "2026-11-05T09:00:00Z"),
            span("S3", "2026-11-10T09:00:00Z", NOW),
            span("S4", NOW, "2026-11-28T23:59:59Z"),
            span("S6", "2026-11-28T23:59:59Z", "2026-12-15T23:59:59Z"),
        ]
    );
    assert_eq!(
        timeline["sprints"][1],
        json!({
            "id": "S3", "name": "S3", "state": "active", "start": "2026-11-10T09:00:00Z", "end": NOW,
            "due": "2026-11-24", "release": null,
        }),
        "a sprint's name is its id, the only name a sprint has"
    );
    assert_eq!(timeline["sprints"][2]["release"], "1.0");
    assert_eq!(
        timeline["sprints"][3]["state"], "planned",
        "its state said, when the file leaves it out"
    );
}

fn sprints(stored: Value) -> Vec<atm_common::Sprint> {
    let mut meta = json!({"releases": [{"id": "1.0"}]});
    meta["sprints"] = stored;
    atm_common::Vocabulary::of_record(&serde_json::from_value(json!({ "meta": meta })).unwrap())
        .expect("sprints the vocabulary takes")
        .sprints
}

fn releases(stored: Value) -> Vec<atm_common::Release> {
    let mut meta = json!({});
    meta["releases"] = stored;
    atm_common::Vocabulary::of_record(&serde_json::from_value(json!({ "meta": meta })).unwrap())
        .expect("releases the vocabulary takes")
        .releases
}

#[test]
fn a_sprint_without_a_start_runs_from_the_one_before_it_to_its_due_date() {
    let sources = Sources {
        sprints: sprints(json!([
            {"id": "Old", "state": "closed", "due": "2026-11-02"},
            {"id": "Older", "state": "closed", "due": "2026-11-06"},
            {"id": "Kept", "state": "closed", "start": "2026-11-07T09:00:00Z", "due": "2026-11-09"},
            {"id": "Overdue", "state": "planned", "due": "2026-11-03"},
            {"id": "Next", "state": "planned", "due": "2026-11-27"},
        ])),
        ..Sources::default()
    };
    let timeline = events(&sources, november(), None);
    let span = |id: &str, start: &str, end: &str| (id.to_owned(), start.to_owned(), end.to_owned());
    assert_eq!(
        spans(&timeline),
        [
            span("Old", "2026-11-02T00:00:00Z", "2026-11-02T23:59:59Z"),
            span("Older", "2026-11-02T23:59:59Z", "2026-11-06T23:59:59Z"),
            span("Kept", "2026-11-07T09:00:00Z", "2026-11-09T23:59:59Z"),
            span("Overdue", "2026-11-03T00:00:00Z", "2026-11-03T23:59:59Z"),
            span("Next", NOW, "2026-11-27T23:59:59Z"),
        ]
    );
}

#[test]
fn releases_made_or_planned_in_the_window() {
    let sources = Sources {
        releases: releases(json!([
            {"id": "0.44.0", "name": "Autumn", "state": "released", "released_at": "2026-11-24T09:00:00Z"},
            {"id": "0.45.0", "target": "2026-11-30"},
            {"id": "0.43.0", "state": "released", "released_at": "2026-10-23T09:00:00Z"},
            {"id": "1.0", "state": "planned"},
        ])),
        ..Sources::default()
    };
    let timeline = events(&sources, november(), None);
    assert_eq!(
        timeline["releases"],
        json!([
            {"id": "0.44.0", "name": "Autumn", "state": "released", "at": "2026-11-24T09:00:00Z", "planned": false},
            {"id": "0.45.0", "name": "0.45.0", "state": "planned", "at": "2026-11-30T00:00:00Z", "planned": true},
        ]),
        "named by its id without a name, its state said when the file leaves it out"
    );
}

#[test]
fn reviews_open_in_the_window_with_their_rounds_in_it_and_a_decision_when_decided() {
    let review = |reference: &str, status: &str, created: &str, updated: &str, rounds: &[&str]| {
        ReviewOutline {
            reference: crate::reviews::ReviewRef(reference.into()),
            title: format!("{reference} title"),
            status: serde_json::from_value(serde_json::json!(status)).unwrap(),
            created: t(created),
            updated: t(updated),
            rounds: rounds.iter().map(|r| t(r)).collect(),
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
    let items = json!([
        {"id": "IN-1", "state": "created", "created_at": "2026-11-03T09:00:00Z"},
        {"id": "IN-2", "state": "injected", "created_at": "2026-10-30T09:00:00Z", "decided_at": "2026-11-04T09:00:00Z"},
        {"id": "IN-3", "state": "discarded", "created_at": "2026-11-05T09:00:00Z", "decided_at": "2026-11-05T10:00:00Z"},
        {"id": "IN-4", "state": "created", "created_at": "2026-12-02T09:00:00Z"},
        {"id": "IN-5", "state": "created", "created_at": "2026-10-01T09:00:00Z"},
    ]);
    let mut sources = Sources {
        inbox: inbox_of(items).items().to_vec(),
        ..Sources::default()
    };
    let timeline = events(&sources, november(), None);
    assert_eq!(
        timeline["inbox"],
        json!([
            {"at": "2026-11-03T09:00:00Z", "kind": "added", "id": "IN-1", "key": "IN-1"},
            {"at": "2026-11-04T09:00:00Z", "kind": "injected", "id": "IN-2", "key": "IN-2"},
            {"at": "2026-11-05T09:00:00Z", "kind": "added", "id": "IN-3", "key": "IN-3"},
            {"at": "2026-11-05T10:00:00Z", "kind": "discarded", "id": "IN-3", "key": "IN-3"},
        ])
    );
    sources.project_key = Some(atm_common::ProjectKey::parse("ATM").unwrap());
    let named = events(&sources, november(), None);
    assert_eq!(
        (&named["inbox"][0]["id"], &named["inbox"][0]["key"]),
        (&json!("IN-1"), &json!("ATM-IN-1"))
    );
}

fn inbox_of(items: Value) -> Inbox {
    let mut stored = serde_json::Map::new();
    stored.insert("items".into(), items);
    Inbox::read(Value::Object(stored)).expect("an inbox")
}

#[test]
fn an_empty_project_has_an_empty_timeline_with_its_window() {
    let timeline = events(&Sources::default(), november(), Some(Bucket::Day));
    assert_eq!(
        timeline.to_string(),
        r#"{"from":"2026-11-01T00:00:00Z","to":"2026-11-30T23:59:59Z","bucket":"day","sprints":[],"releases":[],"tasks":[],"reviews":[],"inbox":[]}"#
    );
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
        inbox_of(json!([{"id": "IN-1", "state": "created", "created_at": "2026-11-04T09:00:00Z"}])),
        Inbox::empty(),
    );
    let project = crate::runtime::MemoryRuntime::of(store).open("p1");
    let timeline = timeline(&project, november(), None, t(NOW)).unwrap();
    assert!(matches!(&timeline.tasks, TaskEvents::Each(events) if events.len() == 3));
    assert_eq!(timeline.inbox[0].id, "IN-1");
    assert_eq!(
        timeline.reviews,
        [],
        "its review store holds none: no reviews"
    );
}

#[test]
fn a_project_s_timeline_has_the_reviews_of_its_store() {
    use crate::reviews::test_support::{AGENT, in_progress, new_review, project_at, round, tasks};
    let runtime = crate::runtime::MemoryRuntime::default().at_iso("2026-11-05T09:00:00Z");
    let mut p = project_at(&tasks(&[in_progress("T-1")]), &json!({}), AGENT, runtime);
    crate::reviews::create(
        &mut p,
        new_review(&["T-1"], crate::reviews::Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    let timeline = timeline(&p, november(), None, t(NOW)).unwrap();
    let reviews = json!(timeline.reviews);
    assert_eq!(reviews[0]["reference"], "CR-1");
    assert_eq!(reviews[0]["rounds"], json!(["2026-11-05T09:00:00Z"]));
}

#[test]
fn the_reviews_asked_for_are_those_listing_every_review_would_show() {
    use crate::reviews::Status;
    use crate::reviews::test_support::{AGENT, in_progress, new_review, project_at, round, tasks};
    let runtime = crate::runtime::MemoryRuntime::default().at_iso("2026-10-01T09:00:00Z");
    let clock = std::sync::Arc::clone(runtime.clock());
    let working: Vec<Value> = (1..=6).map(|n| in_progress(&format!("T-{n}"))).collect();
    let mut p = project_at(&tasks(&working), &json!({}), AGENT, runtime);
    for (n, (opened, closed)) in [
        ("2026-10-01T09:00:00Z", None),
        ("2026-10-02T09:00:00Z", Some("2026-10-02T10:00:00Z")),
        ("2026-10-03T09:00:00Z", Some("2026-10-05T09:00:00Z")),
        ("2026-10-20T09:00:00Z", Some("2026-11-10T09:00:00Z")),
        ("2026-11-12T09:00:00Z", None),
        ("2026-12-15T09:00:00Z", None),
    ]
    .into_iter()
    .enumerate()
    {
        clock.set(t(opened));
        let task = format!("T-{}", n + 1);
        crate::reviews::create(
            &mut p,
            new_review(&[&task], Status::Waiting, Some(AGENT)),
            &round(AGENT),
        )
        .unwrap();
        if let Some(closed) = closed {
            clock.set(t(closed));
            let review = crate::reviews::ReviewRef(format!("CR-{}", n + 1));
            crate::reviews::close(&mut p, &review, "replaced", false).unwrap();
        }
    }
    let every: Vec<ReviewOutline> = crate::reviews::store(&p)
        .unwrap()
        .list(&ReviewFilter::default())
        .unwrap()
        .iter()
        .map(ReviewOutline::of)
        .collect();
    let references = |spans: Vec<ReviewSpan>| {
        let mut shown: Vec<String> = spans.into_iter().map(|r| r.reference).collect();
        shown.sort();
        shown
    };
    let shown = references(timeline(&p, november(), None, t(NOW)).unwrap().reviews);
    assert_eq!(shown, references(reviews_in(&every, november(), t(NOW))));
    assert_eq!(
        shown,
        ["CR-1", "CR-4", "CR-5"],
        "the one open since before, and those of the window; neither decided before it nor opened after"
    );
}

#[test]
fn the_digest_gives_the_timeline_the_tasks_read_whole_give() {
    let p = crate::task_digest::fixture::project_of_every_kind_of_task();
    let digest = crate::task_digest::TaskDigest::read(&p).unwrap();
    let year = Window::new(t("2025-01-01T00:00:00Z"), t("2027-12-31T23:59:59Z")).unwrap();
    for bucket in [None, Some(Bucket::Week)] {
        let of_digest = json!(timeline_of(&p, &digest, year, bucket, t(NOW)).unwrap());
        assert_eq!(
            of_digest,
            json!(timeline(&p, year, bucket, t(NOW)).unwrap()),
            "{bucket:?}"
        );
    }
}

#[test]
fn a_requests_window_dates_or_times_the_last_30_days_by_default() {
    let now = t(NOW);
    let window = |from: Option<&str>, to: Option<&str>| window_of(from, to, now);
    let days = |n: u64| std::time::Duration::from_secs(n * 86_400);
    assert_eq!(
        window(None, None).unwrap(),
        Window {
            from: now - days(30),
            to: now
        }
    );
    assert_eq!(
        window(Some(" "), Some("")).unwrap(),
        window(None, None).unwrap()
    );
    assert_eq!(
        window(Some("2026-11-01"), Some("2026-11-30")).unwrap(),
        Window {
            from: t("2026-11-01T00:00:00Z"),
            to: t("2026-11-30T23:59:59Z")
        }
    );
    assert_eq!(
        window(Some("2026-11-01T08:00:00Z"), None).unwrap(),
        Window {
            from: t("2026-11-01T08:00:00Z"),
            to: now
        }
    );
    assert_eq!(
        window(None, Some("2026-11-30")).unwrap().from,
        t("2026-11-30T23:59:59Z") - days(30)
    );
    let one = window(Some("2026-11-05"), Some("2026-11-05")).unwrap();
    assert_eq!(
        one.to.duration_since(one.from),
        Some(std::time::Duration::from_secs(86_399))
    );
    for (from, to) in [
        (Some("yesterday"), None),
        (None, Some("2026-13-40")),
        (Some("2026-11-30"), Some("2026-11-01")),
    ] {
        assert!(
            matches!(window(from, to), Err(Error::Invalid(_))),
            "{from:?} {to:?}"
        );
    }
}

#[test]
fn all_projects_have_their_sprints_and_releases_only_each_named() {
    let one = Timeline {
        sprints: vec![span(
            "S1",
            "active",
            "2026-11-02T09:00:00Z",
            "2026-11-20T12:00:00Z",
        )],
        releases: vec![mark("1.0", "2026-11-28T00:00:00Z", true)],
        tasks: TaskEvents::Each(vec![task_event(
            "2026-11-03T10:00:00Z",
            TaskEventKind::Started,
        )]),
        reviews: vec![review_span(None, &[])],
        inbox: vec![inbox_event("2026-11-06T08:00:00Z", "IN-1", "")],
        ..Timeline::default()
    };
    let all = json!(across(
        november(),
        vec![
            (
                atm_common::ProjectId::parse("a").unwrap(),
                "ATM".into(),
                one.clone(),
            ),
            (
                atm_common::ProjectId::parse("b").unwrap(),
                "LFB".into(),
                Timeline::default(),
            ),
        ],
    ));
    assert_eq!(all["from"], "2026-11-01T00:00:00Z");
    assert_eq!(
        all["projects"],
        json!([
            {"id": "a", "name": "ATM", "sprints": one.sprints, "releases": one.releases},
            {"id": "b", "name": "LFB", "sprints": [], "releases": []},
        ])
    );
    assert_eq!(across(november(), Vec::new()).projects, []);
}

fn span(name: &str, state: &'static str, start: &str, end: &str) -> SprintSpan {
    SprintSpan {
        id: name.into(),
        name: name.into(),
        state,
        start: t(start),
        end: t(end),
        due: None,
        release: None,
    }
}

fn mark(name: &str, at: &str, planned: bool) -> ReleaseMark {
    ReleaseMark {
        id: name.into(),
        name: name.into(),
        state: if planned { "planned" } else { "released" },
        at: t(at),
        planned,
    }
}

fn task_event(at: &str, kind: TaskEventKind) -> TaskEvent {
    TaskEvent {
        at: t(at),
        kind,
        key: "A-1".into(),
        name: "Do it".into(),
    }
}

fn review_span(decided: Option<&str>, rounds: &[&str]) -> ReviewSpan {
    ReviewSpan {
        reference: "CR-7".into(),
        title: "Look".into(),
        status: if decided.is_some() {
            "approved"
        } else {
            "waiting"
        }
        .into(),
        opened: t("2026-11-04T11:00:00Z"),
        decided: decided.map(t),
        rounds: rounds.iter().map(|r| t(r)).collect(),
    }
}

fn inbox_event(at: &str, id: &str, key: &str) -> InboxEvent {
    InboxEvent {
        at: t(at),
        kind: "added",
        id: atm_common::ItemId::parse(id).unwrap(),
        key: key.into(),
    }
}

#[test]
fn the_plain_list_has_each_event_in_words_oldest_first() {
    let mut planned = span(
        "Three",
        "planned",
        "2026-11-25T00:00:00Z",
        "2026-11-25T23:59:59Z",
    );
    planned.due = Some("2026-11-25".into());
    let timeline = Timeline {
        from: november().from,
        to: november().to,
        bucket: None,
        sprints: vec![
            span(
                "One",
                "closed",
                "2026-11-02T09:00:00Z",
                "2026-11-09T09:00:00Z",
            ),
            span(
                "Two",
                "active",
                "2026-11-10T09:00:00Z",
                "2026-11-20T12:00:00Z",
            ),
            planned,
        ],
        releases: vec![
            mark("0.45.0", "2026-11-09T10:00:00Z", false),
            mark("0.46.0", "2026-11-28T00:00:00Z", true),
        ],
        tasks: TaskEvents::Each(vec![
            task_event("2026-11-03T10:00:00Z", TaskEventKind::Started),
            task_event("2026-11-04T10:00:00Z", TaskEventKind::Done),
        ]),
        reviews: vec![review_span(
            Some("2026-11-05T11:00:00Z"),
            &["2026-11-04T11:00:00Z"],
        )],
        inbox: vec![inbox_event("2026-11-06T08:00:00Z", "IN-3", "")],
    };
    let listed: Vec<String> = lines(&timeline)
        .into_iter()
        .map(|(at, what)| format!("{at} {what}"))
        .collect();
    assert_eq!(
        listed,
        [
            "2026-11-02T09:00:00Z sprint started: One",
            "2026-11-03T10:00:00Z task started: A-1 Do it",
            "2026-11-04T10:00:00Z task done: A-1 Do it",
            "2026-11-04T11:00:00Z review opened: CR-7 Look",
            "2026-11-04T11:00:00Z review round: CR-7",
            "2026-11-05T11:00:00Z review approved: CR-7",
            "2026-11-06T08:00:00Z inbox added: IN-3",
            "2026-11-09T09:00:00Z sprint closed: One",
            "2026-11-09T10:00:00Z released: 0.45.0",
            "2026-11-10T09:00:00Z sprint started: Two",
            "2026-11-25T00:00:00Z sprint planned: Three (due 2026-11-25)",
            "2026-11-28T00:00:00Z release planned: 0.46.0",
        ]
    );
}

#[test]
fn the_plain_list_has_a_line_per_bucket_and_only_the_windows_own_events() {
    let weekly = Timeline {
        from: november().from,
        to: november().to,
        bucket: Some(Bucket::Week),
        tasks: TaskEvents::Counted(vec![TaskCount {
            start: t("2026-11-02T00:00:00Z"),
            started: 3,
            done: 2,
        }]),
        inbox: vec![inbox_event("2026-11-06T08:00:00Z", "IN-3", "ATM-IN-3")],
        ..Timeline::default()
    };
    assert_eq!(
        lines(&weekly),
        [
            (
                t("2026-11-02T00:00:00Z"),
                "tasks this week: 3 started, 2 done".to_owned()
            ),
            (
                t("2026-11-06T08:00:00Z"),
                "inbox added: ATM-IN-3".to_owned()
            )
        ]
    );
    assert_eq!(lines(&Timeline::default()), Vec::<(Instant, String)>::new());
    let mut long = review_span(None, &["2026-11-12T00:00:00Z"]);
    long.opened = t("2026-10-01T00:00:00Z");
    let across_it = Timeline {
        from: t("2026-11-10T00:00:00Z"),
        to: t("2026-11-20T23:59:59Z"),
        reviews: vec![long],
        sprints: vec![span(
            "Long",
            "closed",
            "2026-10-20T00:00:00Z",
            "2026-11-25T00:00:00Z",
        )],
        ..Timeline::default()
    };
    assert_eq!(
        lines(&across_it),
        [(t("2026-11-12T00:00:00Z"), "review round: CR-7".to_owned())]
    );
}
