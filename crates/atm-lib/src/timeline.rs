//! A project's timeline (docs/timeline-design.md §2, §4; ATM-815): what happened in a window of time, and what is
//! planned in it, gathered in one place for the CLI, the routes and the app.
//!
//! - **Sprints:** each overlapping the window, from its start to its close (or to now); a planned one only when it has
//!   dates (a start or a due date).
//! - **Releases:** made in the window (`released_at`), or planned in it (`target`).
//! - **Tasks:** started and done (not the other status changes), the archive's too; with a bucket, counts per day or
//!   week instead of each event.
//! - **Reviews:** opened, each round, and decided (approved or closed) in the window.
//! - **Inbox:** items added, injected and discarded in the window, the archive's too.
//!
//! Read only. The routes cache the answer by the files' versions (their `ETag`s), as they do the stats.

use atm_common::inbox::state_of;
use atm_common::time::{format_iso, parse_iso};
use atm_common::vocabulary::Kind;
use atm_common::{Error, Result, Task};
use serde_json::{Value, json};

use crate::project::Project;

/// How task events are summed: per UTC day, or per week from Monday.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bucket {
    Day,
    Week,
}

impl Bucket {
    /// The bucket a name means (`day`, `week`), or why not.
    ///
    /// # Errors
    /// `Invalid` for another name.
    pub fn parse(name: &str) -> Result<Self> {
        match name {
            "day" => Ok(Self::Day),
            "week" => Ok(Self::Week),
            other => Err(Error::Invalid(format!(
                "{other:?}: a bucket is day or week"
            ))),
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
        }
    }

    /// The start of the bucket `at` falls in, in seconds since 1970 (UTC).
    #[must_use]
    pub fn start_of(self, at: i64) -> i64 {
        const DAY: i64 = 86_400;
        let day = at.div_euclid(DAY);
        match self {
            Self::Day => day * DAY,
            // 1970-01-01 was a Thursday: Monday is 3 days before it
            Self::Week => (day - (day + 3).rem_euclid(7)) * DAY,
        }
    }
}

/// The window of a timeline, in seconds since 1970: from `from` to `to`, both included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub from: i64,
    pub to: i64,
}

impl Window {
    /// A window, or why not: `from` after `to`.
    ///
    /// # Errors
    /// `Invalid`.
    pub fn new(from: i64, to: i64) -> Result<Self> {
        if from > to {
            return Err(Error::Invalid(
                "a timeline's window starts before it ends".into(),
            ));
        }
        Ok(Self { from, to })
    }

    fn holds(self, at: i64) -> bool {
        (self.from..=self.to).contains(&at)
    }

    /// Whether a span from `start` to `end` (none: still going) overlaps it
    fn overlaps(self, start: i64, end: Option<i64>) -> bool {
        start <= self.to && end.is_none_or(|e| e >= self.from)
    }
}

/// A review as the timeline reads it: its reference, title and status, when it was opened, its rounds' times, and its
/// last change (a decided review's decision).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewDates {
    pub reference: String,
    pub title: String,
    pub status: String,
    pub created: String,
    pub updated: String,
    pub rounds: Vec<String>,
}

/// What a timeline is made from, read from a project ([`timeline`]) or given (the tests).
#[derive(Debug, Clone, Default)]
pub struct Sources<'a> {
    /// The working tasks, and the archive's: `(task, archived)`.
    pub tasks: Vec<(&'a Task, bool)>,
    /// The project's sprints and releases (`meta`'s lists).
    pub sprints: Vec<Value>,
    pub releases: Vec<Value>,
    pub reviews: Vec<ReviewDates>,
    /// The inbox's items, the archive's too.
    pub inbox: Vec<Value>,
}

fn at(value: Option<&Value>) -> Option<i64> {
    value.and_then(Value::as_str).and_then(parse_iso)
}

/// A date (`YYYY-MM-DD`, a sprint's due or a release's target) as the start of its day
fn day(value: Option<&Value>) -> Option<i64> {
    let text = value.and_then(Value::as_str)?;
    if text.len() == 10 {
        parse_iso(&format!("{text}T00:00:00Z"))
    } else {
        parse_iso(text)
    }
}

fn text(value: &Value, key: &str) -> Value {
    value.get(key).cloned().unwrap_or(Value::Null)
}

/// The timeline of `sources` in `window`, task events summed per `bucket` when given, as of `now` (a sprint still
/// going runs to it).
#[must_use]
pub fn events_in(
    sources: &Sources,
    kind_of: &dyn Fn(&Task) -> Option<Kind>,
    key_of: &dyn Fn(&Task) -> String,
    window: Window,
    bucket: Option<Bucket>,
    now: i64,
) -> Value {
    json!({
        "from": format_iso(window.from), "to": format_iso(window.to),
        "bucket": bucket.map(Bucket::as_str),
        "sprints": sprints_in(&sources.sprints, window, now),
        "releases": releases_in(&sources.releases, window),
        "tasks": tasks_in(&sources.tasks, kind_of, key_of, window, bucket),
        "reviews": reviews_in(&sources.reviews, window, now),
        "inbox": inbox_in(&sources.inbox, window),
    })
}

/// A day's length in seconds, less one: a due date's last second
const DAY_END: i64 = 86_399;

/// When a sprint ran, as a span: its `start` to its `end` (to `now` while it runs, to its due date's end or its start
/// once closed without one). Without a start (a planned sprint, or one from before sprints kept theirs), from where the
/// sprint before it ended (not before now for a planned one) to its due date's end; none without a due date either
fn sprint_span(sprint: &Value, before: Option<i64>, now: i64) -> Option<(i64, i64)> {
    let start = at(sprint.get("start"));
    let end = at(sprint.get("end"));
    let due_end = day(sprint.get("due")).map(|d| d + DAY_END);
    let active = sprint.get("state").and_then(Value::as_str) == Some("active");
    let planned = sprint.get("state").and_then(Value::as_str) == Some("planned");
    if let Some(start) = start {
        let end = if active {
            now.max(start)
        } else {
            end.or(due_end).unwrap_or(start).max(start)
        };
        return Some((start, end));
    }
    let due_end = due_end.or(end)?;
    let from = before.map_or(due_end - DAY_END, |b| if planned { b.max(now) } else { b });
    // Past its due date already (the sprint before ran late, or a planned one is overdue): its due day alone
    Some((
        if from <= due_end {
            from
        } else {
            due_end - DAY_END
        },
        due_end,
    ))
}

/// The sprints overlapping `window`, each from its start to its end (`sprint_span`)
fn sprints_in(sprints: &[Value], window: Window, now: i64) -> Vec<Value> {
    let mut before = None;
    let mut shown = Vec::new();
    for s in sprints {
        let Some((start, end)) = sprint_span(s, before, now) else {
            continue;
        };
        before = Some(end);
        if window.overlaps(start, Some(end)) {
            shown.push(json!({
                "id": text(s, "id"), "name": s.get("name").cloned().unwrap_or_else(|| text(s, "id")),
                "state": text(s, "state"), "start": format_iso(start), "end": format_iso(end),
                "due": text(s, "due"), "release": text(s, "release"),
            }));
        }
    }
    shown
}

/// The releases made in `window`, or planned in it (their target)
fn releases_in(releases: &[Value], window: Window) -> Vec<Value> {
    releases
        .iter()
        .filter_map(|r| {
            let (when, planned) = match at(r.get("released_at")) {
                Some(shipped) => (shipped, false),
                None => (day(r.get("target"))?, true),
            };
            window.holds(when).then(|| {
                json!({
                    "id": text(r, "id"), "name": r.get("name").cloned().unwrap_or_else(|| text(r, "id")),
                    "state": text(r, "state"), "at": format_iso(when), "planned": planned,
                })
            })
        })
        .collect()
}

/// The tasks started and done in `window` (archived ones are done unless skipped), oldest first; with a bucket, their
/// counts per bucket, one only where something happened
fn tasks_in(
    tasks: &[(&Task, bool)],
    kind_of: &dyn Fn(&Task) -> Option<Kind>,
    key_of: &dyn Fn(&Task) -> String,
    window: Window,
    bucket: Option<Bucket>,
) -> Value {
    let mut task_events: Vec<(i64, &str, &Task)> = Vec::new();
    for (task, archived) in tasks {
        let written = |time: Option<&str>| time.and_then(parse_iso).filter(|t| window.holds(*t));
        if let Some(started) = written(task.started_at()) {
            task_events.push((started, "started", task));
        }
        // Done: its status's kind, or archived and not skipped
        let kind = kind_of(task);
        let done = kind == Some(Kind::Done) || (*archived && kind != Some(Kind::Skipped));
        if done && let Some(finished) = written(task.completed_at()) {
            task_events.push((finished, "done", task));
        }
    }
    task_events.sort_by_key(|(when, ..)| *when);
    match bucket {
        None => Value::Array(
            task_events
                .iter()
                .map(|(when, kind, task)| {
                    json!({
                        "at": format_iso(*when), "kind": kind, "key": key_of(task),
                        "name": task.name().unwrap_or_default(),
                    })
                })
                .collect(),
        ),
        Some(bucket) => {
            let mut counts: Vec<(i64, u64, u64)> = Vec::new();
            for (when, kind, _) in &task_events {
                let start = bucket.start_of(*when);
                let started = u64::from(*kind == "started");
                let done = 1 - started;
                match counts.last_mut() {
                    Some(last) if last.0 == start => {
                        last.1 += started;
                        last.2 += done;
                    }
                    _ => counts.push((start, started, done)),
                }
            }
            Value::Array(
                counts
                    .into_iter()
                    .map(|(start, started, done)| {
                        json!({"start": format_iso(start), "started": started, "done": done})
                    })
                    .collect(),
            )
        }
    }
}

/// The reviews open at any time in `window` (one not decided yet runs to `now`), with their rounds in it and their
/// decision (approved or closed)
fn reviews_in(reviews: &[ReviewDates], window: Window, now: i64) -> Vec<Value> {
    reviews
        .iter()
        .filter_map(|r| {
            let opened = parse_iso(&r.created)?;
            let decided = matches!(r.status.as_str(), "approved" | "closed")
                .then(|| parse_iso(&r.updated))
                .flatten();
            window.overlaps(opened, decided.or(Some(now.max(opened)))).then(|| {
                json!({
                    "reference": r.reference, "title": r.title, "status": r.status,
                    "opened": format_iso(opened), "decided": decided.map(format_iso),
                    "rounds": r.rounds.iter().filter_map(|t| parse_iso(t)).filter(|t| window.holds(*t))
                        .map(format_iso).collect::<Vec<_>>(),
                })
            })
        })
        .collect()
}

/// The inbox's items added, injected and discarded in `window`, oldest first
fn inbox_in(items: &[Value], window: Window) -> Vec<Value> {
    let mut inbox: Vec<(i64, Value)> = Vec::new();
    // Each event with the item's ID and, given out with one, its name (`ATM-IN-3`, ATM-831)
    let event = |when: i64, kind: &str, item: &Value| {
        let mut event = json!({"at": format_iso(when), "kind": kind, "id": text(item, "id")});
        if let Some(key) = item.get("key").filter(|k| k.is_string()) {
            event["key"] = key.clone();
        }
        (when, event)
    };
    for item in items {
        if let Some(added) = at(item.get("created_at")).filter(|t| window.holds(*t)) {
            inbox.push(event(added, "added", item));
        }
        if let Some(decided) = at(item.get("decided_at")).filter(|t| window.holds(*t))
            && let Some(state) = state_of(item).filter(|s| s.decided())
        {
            inbox.push(event(decided, state.as_str(), item));
        }
    }
    inbox.sort_by_key(|(when, _)| *when);
    inbox.into_iter().map(|(_, e)| e).collect()
}

/// The timeline of `project` in `window` (ATM-815), task events summed per `bucket` when given, as of `now`.
///
/// # Errors
/// Task data or an inbox that can't be read. A project without reviews (no folder) has none on its timeline.
pub fn timeline(
    project: &Project,
    window: Window,
    bucket: Option<Bucket>,
    now: i64,
) -> Result<Value> {
    let store = project.store();
    let vocabulary = store.vocabulary()?;
    let working = store.list_tasks()?;
    let archive = store.list_archived()?;
    let mut inbox: Vec<Value> = Vec::new();
    let key = crate::inbox::key_of(project)?;
    for archived in [false, true] {
        inbox.extend(
            store
                .inbox(archived)?
                .get("items")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(|i| crate::inbox::keyed(key.as_deref(), i)),
        );
    }
    let reviews = crate::reviews::store(project)
        .and_then(|s| s.reviews())
        .map(|all| {
            all.into_iter()
                .map(|r| ReviewDates {
                    reference: r.header.reference.to_string(),
                    title: r.header.title.clone(),
                    status: r.header.status.name().to_string(),
                    created: r.header.created.clone(),
                    updated: r.header.updated.clone(),
                    rounds: r.rounds.iter().map(|round| round.at.clone()).collect(),
                })
                .collect()
        })
        .unwrap_or_default();
    let sources = Sources {
        tasks: working
            .iter()
            .map(|t| (*t, false))
            .chain(archive.iter().map(|t| (*t, true)))
            .collect(),
        sprints: vocabulary
            .sprints
            .iter()
            .map(atm_common::Sprint::to_value)
            .collect(),
        releases: vocabulary
            .releases
            .iter()
            .map(atm_common::Release::to_value)
            .collect(),
        reviews,
        inbox,
    };
    Ok(events_in(
        &sources,
        &|task| task.kind(vocabulary),
        &|task| project.task_key(task),
        window,
        bucket,
        now,
    ))
}

/// How long a window is when its start isn't given: 30 days back from its end
const DEFAULT_DAYS: i64 = 30;
const DAY: i64 = 86_400;

/// A time a query names: a date (`2026-11-30`), its day's start (`end`: its last second), or a time (ISO 8601)
fn time_of(text: &str, end: bool) -> Result<i64> {
    let text = text.trim();
    let parsed = if text.len() == 10 {
        parse_iso(&format!("{text}T00:00:00Z")).map(|t| if end { t + DAY - 1 } else { t })
    } else {
        parse_iso(text)
    };
    parsed.ok_or_else(|| {
        Error::Invalid(format!(
            "{text:?}: a date is YYYY-MM-DD, or a time in ISO 8601"
        ))
    })
}

/// The window a request names (ATM-816, the routes, the app's commands and `atm project timeline`): `from` and `to`, a
/// date or a time each; without `to`, up to `now`; without `from`, the 30 days before `to`. A blank value is no
/// value.
///
/// # Errors
/// `Invalid` for a date or time that isn't one, or a window that ends before it starts.
pub fn window_of(from: Option<&str>, to: Option<&str>, now: i64) -> Result<Window> {
    fn given(v: Option<&str>) -> Option<&str> {
        v.map(str::trim).filter(|v| !v.is_empty())
    }
    let to = given(to).map_or(Ok(now), |t| time_of(t, true))?;
    let from = given(from).map_or(Ok(to - DEFAULT_DAYS * DAY), |f| time_of(f, false))?;
    Window::new(from, to)
}

/// All projects' timeline (ATM-816, docs/timeline-design.md §3): each project's sprints and releases only (no tasks,
/// reviews or inbox there), from each one's timeline, `(id, name, timeline)`, in the order given.
#[must_use]
pub fn across(window: Window, projects: Vec<(String, String, Value)>) -> Value {
    json!({
        "from": format_iso(window.from), "to": format_iso(window.to),
        "projects": projects.into_iter().map(|(id, name, timeline)| json!({
            "id": id, "name": name,
            "sprints": timeline.get("sprints").cloned().unwrap_or_else(|| json!([])),
            "releases": timeline.get("releases").cloned().unwrap_or_else(|| json!([])),
        })).collect::<Vec<_>>(),
    })
}

/// `v`'s `key`, as text (none: empty)
fn word(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").to_owned()
}

/// A sprint's lines: planned (with its due date), or started, and closed when it was
fn sprint_lines(sprint: &Value) -> Vec<(String, String)> {
    let name = word(sprint, "name");
    if word(sprint, "state") == "planned" {
        return vec![(
            word(sprint, "start"),
            format!("sprint planned: {name} (due {})", word(sprint, "due")),
        )];
    }
    let mut lines = vec![(word(sprint, "start"), format!("sprint started: {name}"))];
    if word(sprint, "state") == "closed" {
        lines.push((word(sprint, "end"), format!("sprint closed: {name}")));
    }
    lines
}

/// A review's lines: opened, each round, and its decision when it has one
fn review_lines(review: &Value) -> Vec<(String, String)> {
    let (reference, title) = (word(review, "reference"), word(review, "title"));
    let mut lines = vec![(
        word(review, "opened"),
        format!("review opened: {reference} {title}"),
    )];
    for round in review
        .get("rounds")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        lines.push((
            round.as_str().unwrap_or("").to_owned(),
            format!("review round: {reference}"),
        ));
    }
    if let Some(decided) = review.get("decided").and_then(Value::as_str) {
        lines.push((
            decided.to_owned(),
            format!("review {}: {reference}", word(review, "status")),
        ));
    }
    lines
}

/// A timeline as a plain list, oldest first, newest last (`atm project timeline`, docs/timeline-design.md §4): each
/// event's time and what it was, in words.
#[must_use]
pub fn lines(timeline: &Value) -> Vec<(String, String)> {
    let list = |key: &str| {
        timeline
            .get(key)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let mut lines: Vec<(String, String)> = Vec::new();
    for sprint in list("sprints") {
        lines.extend(sprint_lines(&sprint));
    }
    for release in list("releases") {
        let planned = release
            .get("planned")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let what = if planned {
            "release planned"
        } else {
            "released"
        };
        lines.push((
            word(&release, "at"),
            format!("{what}: {}", word(&release, "name")),
        ));
    }
    for task in list("tasks") {
        if task.get("start").is_some() {
            let count = |k: &str| task.get(k).and_then(Value::as_u64).unwrap_or(0);
            let per = timeline
                .get("bucket")
                .and_then(Value::as_str)
                .unwrap_or("day");
            lines.push((
                word(&task, "start"),
                format!(
                    "tasks this {per}: {} started, {} done",
                    count("started"),
                    count("done")
                ),
            ));
        } else {
            lines.push((
                word(&task, "at"),
                format!(
                    "task {}: {} {}",
                    word(&task, "kind"),
                    word(&task, "key"),
                    word(&task, "name")
                ),
            ));
        }
    }
    for review in list("reviews") {
        lines.extend(review_lines(&review));
    }
    for item in list("inbox") {
        // By its name (ATM-831), else its ID
        let name = Some(word(&item, "key"))
            .filter(|k| !k.is_empty())
            .unwrap_or_else(|| word(&item, "id"));
        lines.push((
            word(&item, "at"),
            format!("inbox {}: {name}", word(&item, "kind")),
        ));
    }
    // The window's own events only: a sprint or a review that began before it is drawn across it, but its start isn't
    // one of the window's events (the times are all `format_iso`'s, so they compare as text). Oldest first, in the
    // order above when at the same time
    let edge = |key: &str| timeline.get(key).and_then(Value::as_str);
    lines.retain(|(at, _)| {
        edge("from").is_none_or(|from| at.as_str() >= from)
            && edge("to").is_none_or(|to| at.as_str() <= to)
    });
    lines.sort_by(|a, b| a.0.cmp(&b.0));
    lines
}

#[cfg(test)]
mod tests;
