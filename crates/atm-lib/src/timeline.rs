use std::time::Duration;

use atm_common::inbox::{InboxItem, item_key};
use atm_common::vocabulary::Kind;
use atm_common::{
    Date, Error, Instant, ItemId, ProjectId, ProjectKey, Release, Result, Sprint, SprintState, Task,
};
use serde::Serialize;

use crate::project::Project;
use crate::reviews::{ReviewFilter, ReviewModel};
use crate::task_digest::TaskDigest;
use crate::workspaces::Workspace;

/// How task events are summed: per UTC day, or per week from Monday.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "lowercase")]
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

    /// The start of the bucket `at` falls in (UTC).
    #[must_use]
    pub fn start_of(self, at: Instant) -> Instant {
        const DAY: i64 = 86_400;
        let day = at.unix_seconds().div_euclid(DAY);
        Instant::from_unix_seconds(match self {
            Self::Day => day * DAY,
            Self::Week => (day - (day + 3).rem_euclid(7)) * DAY,
        })
    }
}

/// The window of a timeline: from `from` to `to`, both included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub from: Instant,
    pub to: Instant,
}

impl Window {
    /// A window, or why not: `from` after `to`.
    ///
    /// # Errors
    /// `Invalid`.
    pub fn new(from: Instant, to: Instant) -> Result<Self> {
        if from > to {
            return Err(Error::Invalid(
                "a timeline's window starts before it ends".into(),
            ));
        }
        Ok(Self { from, to })
    }

    fn holds(self, at: Instant) -> bool {
        (self.from..=self.to).contains(&at)
    }

    fn overlaps(self, start: Instant, end: Option<Instant>) -> bool {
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
    pub created: Instant,
    pub updated: Instant,
    pub rounds: Vec<Instant>,
}

/// What a timeline is made from, read from a project ([`timeline`]) or given (the tests).
#[derive(Debug, Clone, Default)]
pub struct Sources<'a> {
    /// The working tasks, and the archive's: `(task, archived)`.
    pub tasks: Vec<(&'a Task, bool)>,
    /// The project's sprints and releases, in its order.
    pub sprints: Vec<Sprint>,
    pub releases: Vec<Release>,
    pub reviews: Vec<ReviewDates>,
    /// The inbox's items, the archive's too.
    pub inbox: Vec<InboxItem>,
    /// The project's key, which its inbox's items are named with (`ATM-IN-3`, ATM-831).
    pub project_key: Option<ProjectKey>,
}

fn day(date: Option<&Date>) -> Option<Instant> {
    Instant::parse(&format!("{}T00:00:00Z", date?))
}

/// A sprint, from its start to its end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct SprintSpan {
    pub id: String,
    /// Its name: its ID.
    pub name: String,
    pub state: &'static str,
    pub start: Instant,
    pub end: Instant,
    pub due: Option<String>,
    pub release: Option<String>,
}

/// A release made, or planned (its target).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ReleaseMark {
    pub id: String,
    /// Its name, else its ID.
    pub name: String,
    pub state: &'static str,
    pub at: Instant,
    /// Whether `at` is its target rather than when it was made.
    pub planned: bool,
}

/// What happened to a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum TaskEventKind {
    Started,
    Done,
}

impl TaskEventKind {
    /// Its name, as served.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Started => "started",
            Self::Done => "done",
        }
    }
}

/// A task started or done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct TaskEvent {
    pub at: Instant,
    pub kind: TaskEventKind,
    pub key: String,
    pub name: String,
}

/// The tasks started and done in a bucket starting at `start`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct TaskCount {
    pub start: Instant,
    pub started: u64,
    pub done: u64,
}

/// The tasks' events: each one, or with a bucket their counts per bucket (served as a list either way).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(untagged)]
pub enum TaskEvents {
    Each(Vec<TaskEvent>),
    Counted(Vec<TaskCount>),
}

impl Default for TaskEvents {
    fn default() -> Self {
        Self::Each(Vec::new())
    }
}

/// A review, open from `opened` until `decided` (none: not decided yet), with its rounds in the window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ReviewSpan {
    pub reference: String,
    pub title: String,
    pub status: String,
    pub opened: Instant,
    pub decided: Option<Instant>,
    pub rounds: Vec<Instant>,
}

/// An inbox item added, injected or discarded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct InboxEvent {
    pub at: Instant,
    /// `added`, or the state it was decided into.
    pub kind: &'static str,
    pub id: ItemId,
    /// Its name (`ATM-IN-3`, ATM-831).
    pub key: String,
}

/// A project's timeline in a window (ATM-815): its sprints and releases, its tasks' events, its reviews and its inbox's
/// events. The default is an empty one at the start of 1970.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct Timeline {
    pub from: Instant,
    pub to: Instant,
    pub bucket: Option<Bucket>,
    pub sprints: Vec<SprintSpan>,
    pub releases: Vec<ReleaseMark>,
    pub tasks: TaskEvents,
    pub reviews: Vec<ReviewSpan>,
    pub inbox: Vec<InboxEvent>,
}

impl Default for Timeline {
    fn default() -> Self {
        Self {
            from: Instant::EPOCH,
            to: Instant::EPOCH,
            bucket: None,
            sprints: Vec::new(),
            releases: Vec::new(),
            tasks: TaskEvents::default(),
            reviews: Vec::new(),
            inbox: Vec::new(),
        }
    }
}

/// A project on all projects' timeline: its sprints and releases only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ProjectPlan {
    pub id: ProjectId,
    pub name: String,
    pub sprints: Vec<SprintSpan>,
    pub releases: Vec<ReleaseMark>,
}

/// All projects' timeline in a window (ATM-816).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ProjectsTimeline {
    pub from: Instant,
    pub to: Instant,
    pub projects: Vec<ProjectPlan>,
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
    now: Instant,
) -> Timeline {
    Timeline {
        from: window.from,
        to: window.to,
        bucket,
        sprints: sprints_in(&sources.sprints, window, now),
        releases: releases_in(&sources.releases, window),
        tasks: tasks_in(&sources.tasks, kind_of, key_of, window, bucket),
        reviews: reviews_in(&sources.reviews, window, now),
        inbox: inbox_in(&sources.inbox, sources.project_key.as_ref(), window),
    }
}

const DAY_END: Duration = Duration::from_secs(86_399);

fn sprint_span(
    sprint: &Sprint,
    before: Option<Instant>,
    now: Instant,
) -> Option<(Instant, Instant)> {
    let start = sprint.started_at();
    let end = sprint.ended_at();
    let due_end = day(sprint.due()).map(|d| d + DAY_END);
    let active = sprint.state() == SprintState::Active;
    let planned = sprint.state() == SprintState::Planned;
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
    Some((
        if from <= due_end {
            from
        } else {
            due_end - DAY_END
        },
        due_end,
    ))
}

fn sprints_in(sprints: &[Sprint], window: Window, now: Instant) -> Vec<SprintSpan> {
    let mut before = None;
    let mut shown = Vec::new();
    for s in sprints {
        let Some((start, end)) = sprint_span(s, before, now) else {
            continue;
        };
        before = Some(end);
        if window.overlaps(start, Some(end)) {
            shown.push(SprintSpan {
                id: s.id().to_string(),
                name: s.id().to_string(),
                state: s.state().name(),
                start,
                end,
                due: s.due().map(ToString::to_string),
                release: s.release().map(ToString::to_string),
            });
        }
    }
    shown
}

fn releases_in(releases: &[Release], window: Window) -> Vec<ReleaseMark> {
    releases
        .iter()
        .filter_map(|r| {
            let (when, planned) = match r.released_at() {
                Some(shipped) => (shipped, false),
                None => (day(r.target())?, true),
            };
            window.holds(when).then(|| ReleaseMark {
                id: r.id().to_string(),
                name: r.name().unwrap_or(r.id().as_str()).to_string(),
                state: r.state().name(),
                at: when,
                planned,
            })
        })
        .collect()
}

fn tasks_in(
    tasks: &[(&Task, bool)],
    kind_of: &dyn Fn(&Task) -> Option<Kind>,
    key_of: &dyn Fn(&Task) -> String,
    window: Window,
    bucket: Option<Bucket>,
) -> TaskEvents {
    let mut task_events: Vec<TaskEvent> = Vec::new();
    for (task, archived) in tasks {
        let written = |time: Option<Instant>| time.filter(|t| window.holds(*t));
        let started = written(task.started_at());
        let kind = kind_of(task);
        let done = kind == Some(Kind::Done) || (*archived && kind != Some(Kind::Skipped));
        let finished = written(task.completed_at()).filter(|_| done);
        if started.is_none() && finished.is_none() {
            continue;
        }
        let key = key_of(task);
        let event = |at: Instant, kind: TaskEventKind| TaskEvent {
            at,
            kind,
            key: key.clone(),
            name: task.name().unwrap_or_default().to_string(),
        };
        task_events.extend(started.map(|at| event(at, TaskEventKind::Started)));
        task_events.extend(finished.map(|at| event(at, TaskEventKind::Done)));
    }
    task_events.sort_by(|one, other| {
        one.at
            .cmp(&other.at)
            .then_with(|| atm_common::rules::natural_cmp(&one.key, &other.key))
    });
    let Some(bucket) = bucket else {
        return TaskEvents::Each(task_events);
    };
    let mut counts: Vec<TaskCount> = Vec::new();
    for TaskEvent { at: when, kind, .. } in &task_events {
        let start = bucket.start_of(*when);
        let started = u64::from(*kind == TaskEventKind::Started);
        let done = 1 - started;
        match counts.last_mut() {
            Some(last) if last.start == start => {
                last.started += started;
                last.done += done;
            }
            _ => counts.push(TaskCount {
                start,
                started,
                done,
            }),
        }
    }
    TaskEvents::Counted(counts)
}

fn reviews_in(reviews: &[ReviewDates], window: Window, now: Instant) -> Vec<ReviewSpan> {
    reviews
        .iter()
        .filter_map(|r| {
            let opened = r.created;
            let decided = matches!(r.status.as_str(), "approved" | "closed").then_some(r.updated);
            window
                .overlaps(opened, decided.or(Some(now.max(opened))))
                .then(|| ReviewSpan {
                    reference: r.reference.clone(),
                    title: r.title.clone(),
                    status: r.status.clone(),
                    opened,
                    decided,
                    rounds: r
                        .rounds
                        .iter()
                        .copied()
                        .filter(|t| window.holds(*t))
                        .collect(),
                })
        })
        .collect()
}

fn inbox_in(
    items: &[InboxItem],
    project_key: Option<&ProjectKey>,
    window: Window,
) -> Vec<InboxEvent> {
    let mut inbox: Vec<InboxEvent> = Vec::new();
    let event = |at: Instant, kind: &'static str, item: &InboxItem| InboxEvent {
        at,
        kind,
        id: ItemId::numbered(item.number()),
        key: item_key(project_key, item.number()),
    };
    let within = |time: Option<Instant>| time.filter(|t| window.holds(*t));
    for item in items {
        if let Some(added) = within(item.created_at()) {
            inbox.push(event(added, "added", item));
        }
        if let Some(decided) = within(item.decided_at())
            && item.state().decided()
        {
            inbox.push(event(decided, item.state().as_str(), item));
        }
    }
    inbox.sort_by_key(|e| e.at);
    inbox
}

/// The timeline of `project` in `window` (ATM-815), task events summed per `bucket` when given, as of `now`.
///
/// # Errors
/// Task data or an inbox that can't be read. A project without reviews (no folder) has none on its timeline.
pub fn timeline(
    project: &Project,
    window: Window,
    bucket: Option<Bucket>,
    now: Instant,
) -> Result<Timeline> {
    let data = project.data();
    let working = data.tasks(&atm_db::Query::new())?;
    let archive = data.archived_tasks()?;
    let tasks = working
        .iter()
        .map(|t| (t, false))
        .chain(archive.iter().map(|t| (t, true)))
        .collect();
    timeline_with(project, tasks, window, bucket, now)
}

/// The same, its tasks from `digest`, which holds every field a timeline reads of them (ATM-1364).
///
/// # Errors
/// As [`timeline`].
pub(crate) fn timeline_of(
    project: &Project,
    digest: &TaskDigest,
    window: Window,
    bucket: Option<Bucket>,
    now: Instant,
) -> Result<Timeline> {
    let tasks = digest.tasks().map(|t| (&t.task, t.archived)).collect();
    timeline_with(project, tasks, window, bucket, now)
}

fn timeline_with(
    project: &Project,
    tasks: Vec<(&Task, bool)>,
    window: Window,
    bucket: Option<Bucket>,
    now: Instant,
) -> Result<Timeline> {
    let vocabulary = &project.data().vocabulary()?;
    let inbox: Vec<InboxItem> = crate::inbox::every_item(project)?;
    let key = crate::inbox::key_of(project)?;
    let reviews = reviews_overlapping(project, window)
        .iter()
        .map(dates_of)
        .collect();
    let settings = project.settings().ok();
    let sources = Sources {
        tasks,
        sprints: vocabulary.sprints.clone(),
        releases: vocabulary.releases.clone(),
        reviews,
        inbox,
        project_key: key,
    };
    Ok(events_in(
        &sources,
        &|task| task.kind(vocabulary),
        &|task| crate::project::task_key_in(settings.as_ref(), task),
        window,
        bucket,
        now,
    ))
}

fn dates_of(review: &ReviewModel) -> ReviewDates {
    ReviewDates {
        reference: review.identity().reference.to_string(),
        title: review.data().title.as_str().to_owned(),
        status: review.data().status.name().to_string(),
        created: review.data().created,
        updated: review.data().updated,
        rounds: review.rounds().iter().map(|round| round.at).collect(),
    }
}

/// The reviews a timeline of `window` can show: those not decided, which run to now, and those changed since it starts
/// (a decided review ends at its last change). None for a project whose reviews can't be read.
fn reviews_overlapping(project: &Project, window: Window) -> Vec<ReviewModel> {
    let Ok(store) = crate::reviews::store(project) else {
        return Vec::new();
    };
    let open = ReviewFilter {
        statuses: atm_common::review::Status::OPEN.to_vec(),
        ..ReviewFilter::default()
    };
    let changed = ReviewFilter {
        changed_since: Some(window.from),
        ..ReviewFilter::default()
    };
    let mut reviews = store.list(&open).unwrap_or_default();
    for review in store.list(&changed).unwrap_or_default() {
        if !reviews
            .iter()
            .any(|r| r.identity().id == review.identity().id)
        {
            reviews.push(review);
        }
    }
    reviews
}

const DEFAULT_SPAN: Duration = Duration::from_hours(30 * 24);

fn time_of(text: &str, end: bool) -> Result<Instant> {
    let text = text.trim();
    let parsed = if text.len() == 10 {
        Instant::parse(&format!("{text}T00:00:00Z")).map(|t| if end { t + DAY_END } else { t })
    } else {
        Instant::parse(text)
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
pub fn window_of(from: Option<&str>, to: Option<&str>, now: Instant) -> Result<Window> {
    fn given(v: Option<&str>) -> Option<&str> {
        v.map(str::trim).filter(|v| !v.is_empty())
    }
    let to = given(to).map_or(Ok(now), |t| time_of(t, true))?;
    let from = given(from).map_or(Ok(to - DEFAULT_SPAN), |f| time_of(f, false))?;
    Window::new(from, to)
}

fn across(window: Window, projects: Vec<(ProjectId, String, Timeline)>) -> ProjectsTimeline {
    ProjectsTimeline {
        from: window.from,
        to: window.to,
        projects: projects
            .into_iter()
            .map(|(id, name, timeline)| ProjectPlan {
                id,
                name,
                sprints: timeline.sprints,
                releases: timeline.releases,
            })
            .collect(),
    }
}

/// All projects' timeline of `workspace` in `window` (the app's command and the route alike): each project it lists
/// with its sprints and releases, in its order; a missing project, or one that can't be opened or read, is left out.
#[must_use]
pub fn of_workspace(workspace: &Workspace, window: Window, now: Instant) -> ProjectsTimeline {
    let projects = workspace
        .listing()
        .projects()
        .into_iter()
        .filter(|listed| !listed.missing)
        .filter_map(|listed| {
            let id = listed.id.clone()?;
            let project = workspace.member(&id).ok()?.project().ok()?;
            let shown = timeline(&project, window, None, now).ok()?;
            Some((id, listed.shown_name().to_owned(), shown))
        })
        .collect();
    across(window, projects)
}

fn sprint_lines(sprint: &SprintSpan) -> Vec<(Instant, String)> {
    let name = &sprint.name;
    if sprint.state == SprintState::Planned.name() {
        return vec![(
            sprint.start,
            format!(
                "sprint planned: {name} (due {})",
                sprint.due.as_deref().unwrap_or_default()
            ),
        )];
    }
    let mut lines = vec![(sprint.start, format!("sprint started: {name}"))];
    if sprint.state == SprintState::Closed.name() {
        lines.push((sprint.end, format!("sprint closed: {name}")));
    }
    lines
}

fn review_lines(review: &ReviewSpan) -> Vec<(Instant, String)> {
    let reference = &review.reference;
    let mut lines = vec![(
        review.opened,
        format!("review opened: {reference} {}", review.title),
    )];
    for round in &review.rounds {
        lines.push((*round, format!("review round: {reference}")));
    }
    if let Some(decided) = review.decided {
        lines.push((decided, format!("review {}: {reference}", review.status)));
    }
    lines
}

/// A timeline as a plain list, oldest first, newest last (`atm project timeline`, docs/timeline-design.md §4): each
/// event's time and what it was, in words.
#[must_use]
pub fn lines(timeline: &Timeline) -> Vec<(Instant, String)> {
    let mut lines: Vec<(Instant, String)> = Vec::new();
    for sprint in &timeline.sprints {
        lines.extend(sprint_lines(sprint));
    }
    for release in &timeline.releases {
        let what = if release.planned {
            "release planned"
        } else {
            "released"
        };
        lines.push((release.at, format!("{what}: {}", release.name)));
    }
    match &timeline.tasks {
        TaskEvents::Each(events) => {
            for event in events {
                lines.push((
                    event.at,
                    format!("task {}: {} {}", event.kind.as_str(), event.key, event.name),
                ));
            }
        }
        TaskEvents::Counted(counts) => {
            let per = timeline.bucket.unwrap_or(Bucket::Day).as_str();
            for count in counts {
                lines.push((
                    count.start,
                    format!(
                        "tasks this {per}: {} started, {} done",
                        count.started, count.done
                    ),
                ));
            }
        }
    }
    for review in &timeline.reviews {
        lines.extend(review_lines(review));
    }
    for item in &timeline.inbox {
        let name = Some(item.key.as_str())
            .filter(|k| !k.is_empty())
            .unwrap_or(item.id.as_str());
        lines.push((item.at, format!("inbox {}: {name}", item.kind)));
    }
    lines.retain(|(at, _)| (timeline.from..=timeline.to).contains(at));
    lines.sort_by_key(|(at, _)| *at);
    lines
}

#[cfg(test)]
mod tests;
