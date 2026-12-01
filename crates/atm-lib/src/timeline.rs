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

/// The sprints overlapping `window`: one going runs to `now`; a planned one only with dates
fn sprints_in(sprints: &[Value], window: Window, now: i64) -> Vec<Value> {
    sprints
        .iter()
        .filter_map(|s| {
            let started = at(s.get("started_at"));
            let closed = at(s.get("closed_at"));
            let due = day(s.get("due"));
            // Planned: only with dates, from its start (or its due date) to its due date
            let (start, end) = match (started, closed) {
                (Some(start), closed) => (start, closed.or(Some(now.max(start)))),
                (None, _) => (due?, due),
            };
            window.overlaps(start, end).then(|| {
                json!({
                    "id": text(s, "id"), "name": s.get("name").cloned().unwrap_or_else(|| text(s, "id")),
                    "state": text(s, "state"), "start": format_iso(start), "end": end.map(format_iso),
                    "due": text(s, "due"), "release": text(s, "release"),
                })
            })
        })
        .collect()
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
        if let Some(started) = at(task.get("started_at")).filter(|t| window.holds(*t)) {
            task_events.push((started, "started", task));
        }
        // Done: its status's kind, or archived and not skipped
        let kind = kind_of(task);
        let done = kind == Some(Kind::Done) || (*archived && kind != Some(Kind::Skipped));
        if done && let Some(finished) = at(task.get("completed_at")).filter(|t| window.holds(*t)) {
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
                        "name": task.get("name").cloned().unwrap_or_else(|| json!("")),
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
    for item in items {
        if let Some(added) = at(item.get("created_at")).filter(|t| window.holds(*t)) {
            inbox.push((
                added,
                json!({"at": format_iso(added), "kind": "added", "id": text(item, "id")}),
            ));
        }
        if let Some(decided) = at(item.get("decided_at")).filter(|t| window.holds(*t))
            && let Some(state) = state_of(item).filter(|s| s.decided())
        {
            inbox.push((
                decided,
                json!({"at": format_iso(decided), "kind": state.as_str(), "id": text(item, "id")}),
            ));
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
    for archived in [false, true] {
        inbox.extend(
            store
                .inbox(archived)?
                .get("items")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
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
            .map(|s| Value::Object(s.clone()))
            .collect(),
        releases: vocabulary
            .releases
            .iter()
            .map(|r| Value::Object(r.clone()))
            .collect(),
        reviews,
        inbox,
    };
    Ok(events_in(
        &sources,
        &|task| vocabulary.kind_of(task.get("status")),
        &|task| project.task_key(task),
        window,
        bucket,
        now,
    ))
}

#[cfg(test)]
mod tests;
