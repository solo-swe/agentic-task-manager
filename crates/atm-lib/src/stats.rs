use std::collections::BTreeSet;

use atm_common::{Actor, Instant, Kind, Result, SprintId, Task, TaskId, TaskKey, Vocabulary};
use serde::Serialize;

use crate::project::Project;
use crate::query::{Filters, TaskView, ViewDetail};

mod forecast;
mod intervals;
mod people;
mod progress;
mod time;

pub use forecast::{Forecast, Pace, RowProgress, Spread, SprintRow};
pub use intervals::Interval;
pub use people::{Actors, AgentCounts, PersonCounts};
pub use progress::{Progress, Share, StatusCount};
pub use time::{
    ActiveSpan, Histogram, ProjectNumbers, SprintCounts, TaskCounts, TimeBin, TimeUse, TimedTask,
};

/// What is asked: the slice (the tasks a view keeps; none, the whole project) and the period time use is over (none:
/// from the first work to now), at `now`.
#[derive(Debug, Clone, Default)]
pub struct StatsQuery {
    /// The IDs (or keys) of the slice's tasks.
    pub tasks: Option<BTreeSet<String>>,
    /// The period's start and end, in ms since 1970 as the page asks for it (to the ms, finer than an [`Instant`]).
    pub from: Option<i64>,
    pub to: Option<i64>,
}

#[derive(Debug, Clone)]
pub(crate) struct Item {
    pub task: Task,
    pub id: TaskId,
    pub key: Option<TaskKey>,
    pub kind: Option<Kind>,
    pub sprint: Option<SprintId>,
    /// Agent work is left on it (atm's `agent_work`); a task atm says nothing of counts as work left.
    pub agent_work: bool,
    /// Who it waits on now (`waiting.on`).
    pub waiting_on: Option<crate::waiting::WaitParty>,
    /// Done together with the user (`with: user`): its time includes waiting on them.
    pub with_user: bool,
    /// From the archive.
    pub archived: bool,
    /// Its work's stretches, in ms, with who did each; while an agent is at it, the last runs to now.
    pub spans: Vec<(i64, i64, Option<Actor>)>,
}

pub(crate) fn millis(at: Instant) -> i64 {
    at.unix_millis()
}

pub(crate) fn ms(at: Option<Instant>) -> Option<i64> {
    at.map(millis)
}

impl Item {
    fn of(view: &TaskView, vocab: &Vocabulary, now: Instant) -> Option<Self> {
        let task = view.task.clone();
        let derived = &view.derived;
        let id = task.id()?.clone();
        let work = crate::work::work_of(vocab, &task, now);
        Some(Self {
            key: task.key().cloned(),
            kind: task.kind(vocab),
            sprint: derived.sprint.clone(),
            agent_work: derived.agent_work,
            waiting_on: derived.waiting.as_ref().map(|w| w.on),
            with_user: task.is_with_user(),
            archived: derived.archived,
            spans: work
                .map(|w| {
                    w.spans
                        .into_iter()
                        .map(|s| (millis(s.from), millis(s.to), s.by))
                        .collect()
                })
                .unwrap_or_default(),
            id,
            task,
        })
    }

    /// When a done task was finished: `completed_at`, or `updated_at` in files from before it.
    pub fn completed_at(&self) -> Option<i64> {
        ms(self.task.completed_at()).or_else(|| ms(self.task.updated_at()))
    }

    /// Its work in minutes; none when it holds none.
    #[allow(
        clippy::cast_precision_loss,
        reason = "milliseconds of work, far below 2^52"
    )]
    pub fn work_minutes(&self) -> Option<f64> {
        (!self.spans.is_empty())
            .then(|| self.spans.iter().map(|s| s.1 - s.0).sum::<i64>() as f64 / 60_000.0)
    }

    /// Who started it: `started_by`, or `agent` in files from before v4.
    pub fn started_by(&self) -> Option<&Actor> {
        self.task.worked_by()
    }

    fn named(&self, slice: &BTreeSet<String>) -> bool {
        slice.contains(self.id.as_str())
            || self
                .key
                .as_ref()
                .is_some_and(|k| slice.contains(&k.to_string()))
    }
}

fn items(project: &Project, vocab: &Vocabulary, now: Instant) -> Result<Vec<Item>> {
    let views = |archived| {
        let filters = Filters {
            archived,
            ..Filters::default()
        };
        crate::query::task_page_of(project, &filters, ViewDetail::WithoutCommitPlaces)
            .map(|page| page.tasks)
    };
    let (working, archived) = (views(false)?, views(true)?);
    Ok(working
        .iter()
        .chain(&archived)
        .filter_map(|v| Item::of(v, vocab, now))
        .collect())
}

const DAY_MS: i64 = 86_400_000;

/// A planned release's tasks, counted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ReleaseProgress {
    pub id: String,
    pub name: Option<String>,
    pub done: usize,
    pub total: usize,
}

/// The agent work left at the agents' pace, and the open tasks waiting on someone.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct WorkLeft {
    pub minutes: Spread<f64>,
    pub waiting: usize,
}

/// What the overview's Progress tab shows of a project (ATM-722), in its summary, so the overview loads no project's
/// tasks for it.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct ProgressOverview {
    /// Done, of all but the skipped (the archive too).
    pub done: usize,
    pub total: usize,
    pub open_releases: Vec<ReleaseProgress>,
    /// `(day, count)`: the days with completions, days since 1970 in UTC.
    pub done_days: Vec<(i64, usize)>,
    /// `(day, scope, remaining)`, at the end of each day from the first task's to today.
    pub burndown: Vec<(i64, usize, usize)>,
    /// None without a pace.
    pub forecast: Option<WorkLeft>,
}

/// Where the loop works next, by the whole project's forecast: a sprint, or none for the backlog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct LoopPlace {
    pub sprint: Option<SprintId>,
}

/// The forecast the stats serve: the slice's, with the row the loop works on next (none when nothing is left).
#[derive(Debug, Clone, Default, PartialEq, Serialize, specta::Type)]
pub struct StatsForecast {
    #[serde(flatten)]
    pub forecast: Forecast,
    pub next: Option<LoopPlace>,
}

/// The project's stats for a slice and period: its progress, forecast and time use, and the whole project's numbers,
/// histogram and actors (they describe it, not the slice). The default is a project without tasks'.
#[derive(Debug, Clone, Default, PartialEq, Serialize, specta::Type)]
pub struct ProjectStats {
    pub progress: Progress,
    pub forecast: StatsForecast,
    /// None when nobody worked in the period.
    pub time_use: Option<TimeUse>,
    pub stats: ProjectNumbers,
    pub histogram: Histogram,
    pub actors: Actors,
}

#[derive(Clone, Copy)]
pub(crate) struct OverviewTasks<'a> {
    pub open: &'a [&'a Task],
    pub answers: &'a [crate::waiting::Answer],
    pub finished: &'a [&'a crate::project_index::IndexedTask],
}

fn overview_items(tasks: &OverviewTasks, vocab: &Vocabulary, now: Instant) -> Vec<Item> {
    let spans_of = |spans: Vec<crate::work::Span>| -> Vec<(i64, i64, Option<Actor>)> {
        spans
            .into_iter()
            .map(|s| (millis(s.from), millis(s.to), s.by))
            .collect()
    };
    let open = tasks
        .open
        .iter()
        .zip(tasks.answers)
        .filter_map(|(task, answer)| {
            Some(Item {
                id: task.id()?.clone(),
                key: task.key().cloned(),
                kind: task.kind(vocab),
                sprint: vocab.sprint_of(task).map(|s| s.id().clone()),
                agent_work: answer.agent_work,
                waiting_on: answer.waiting.as_ref().map(|w| w.on),
                with_user: task.is_with_user(),
                archived: false,
                spans: spans_of(
                    crate::work::work_of(vocab, task, now)
                        .map(|w| w.spans)
                        .unwrap_or_default(),
                ),
                task: (*task).clone(),
            })
        });
    let finished = tasks.finished.iter().filter_map(|facts| {
        Some(Item {
            id: facts.id()?.clone(),
            key: facts.key.clone(),
            kind: facts.kind,
            sprint: facts.sprint.clone(),
            agent_work: matches!(facts.kind, Some(Kind::Todo | Kind::Active) | None),
            waiting_on: None,
            with_user: facts.task.is_with_user(),
            archived: facts.archived,
            spans: spans_of(facts.spans.clone()),
            task: facts.task.clone(),
        })
    });
    open.chain(finished).collect()
}

fn open_releases(vocab: &Vocabulary, tasks: &OverviewTasks) -> Vec<ReleaseProgress> {
    let placed: Vec<(Option<&atm_common::ReleaseId>, Option<Kind>)> = tasks
        .open
        .iter()
        .map(|t| (vocab.effective_release(t), t.kind(vocab)))
        .chain(tasks.finished.iter().map(|f| (f.release.as_ref(), f.kind)))
        .collect();
    vocab
        .releases
        .iter()
        .filter(|r| r.state() == atm_common::ReleaseState::Planned)
        .map(|r| {
            let own: Vec<Option<Kind>> = placed
                .iter()
                .filter(|(release, _)| *release == Some(r.id()))
                .map(|(_, kind)| *kind)
                .filter(|kind| *kind != Some(Kind::Skipped))
                .collect();
            ReleaseProgress {
                id: r.id().to_string(),
                name: r.name().map(String::from),
                done: own.iter().filter(|k| **k == Some(Kind::Done)).count(),
                total: own.len(),
            }
        })
        .collect()
}

pub(crate) fn overview(
    project: &Project,
    tasks: OverviewTasks,
    now: Instant,
) -> Result<ProgressOverview> {
    let planned = crate::sprints::planned_vocabulary(project)?;
    let vocab = &planned;
    let all = overview_items(&tasks, vocab, now);
    let now = millis(now);
    let counted: Vec<&Item> = all
        .iter()
        .filter(|i| i.kind != Some(Kind::Skipped))
        .collect();
    let done = counted
        .iter()
        .filter(|i| i.kind == Some(Kind::Done))
        .count();
    let open_releases = open_releases(vocab, &tasks);
    let finished: Vec<i64> = counted
        .iter()
        .filter(|i| i.kind == Some(Kind::Done))
        .filter_map(|i| i.completed_at())
        .collect();
    let mut by_day: std::collections::BTreeMap<i64, usize> = std::collections::BTreeMap::new();
    for at in &finished {
        *by_day.entry(at.div_euclid(DAY_MS)).or_default() += 1;
    }
    let earliest = all
        .iter()
        .flat_map(|i| {
            let task = &i.task;
            [
                task.created_at(),
                task.updated_at(),
                task.started_at(),
                task.completed_at(),
            ]
        })
        .filter_map(ms)
        .min();
    let burndown: Vec<(i64, usize, usize)> = earliest.map_or_else(Vec::new, |first| {
        let created: Vec<i64> = counted
            .iter()
            .map(|i| ms(i.task.created_at()).unwrap_or(first))
            .collect();
        (first.div_euclid(DAY_MS)..=now.div_euclid(DAY_MS))
            .map(|day| {
                let end = (day + 1) * DAY_MS;
                let scope = created.iter().filter(|c| **c < end).count();
                let done = finished.iter().filter(|f| **f < end).count();
                (day, scope, scope.saturating_sub(done))
            })
            .collect()
    });
    let refs: Vec<&Item> = all.iter().collect();
    let whole = forecast::forecast(&refs, &refs, vocab, now);
    let waiting = counted
        .iter()
        .filter(|i| i.kind != Some(Kind::Done) && !i.agent_work)
        .count();
    let forecast = whole.pace.map(|pace| {
        let left = counted
            .iter()
            .filter(|i| i.kind != Some(Kind::Done) && i.agent_work)
            .count();
        #[allow(clippy::cast_precision_loss, reason = "a count of tasks")]
        let left = left as f64;
        WorkLeft {
            minutes: Spread::of([left * pace.likely, left * pace.low, left * pace.high]),
            waiting,
        }
    });
    Ok(ProgressOverview {
        done,
        total: counted.len(),
        open_releases,
        done_days: by_day.into_iter().collect(),
        burndown,
        forecast,
    })
}

/// The project's stats, progress and forecast, for `query`'s slice and period, at `now`.
///
/// # Errors
/// Task data that can't be read.
pub fn project_stats(project: &Project, query: &StatsQuery, now: Instant) -> Result<ProjectStats> {
    let planned = crate::sprints::planned_vocabulary(project)?;
    let vocab = &planned;
    let all = items(project, vocab, now)?;
    let now = millis(now);
    let slice: Vec<&Item> = match &query.tasks {
        Some(named) => all.iter().filter(|i| i.named(named)).collect(),
        None => all.iter().collect(),
    };
    let history: Vec<&Item> = all.iter().collect();
    let period = match (query.from, query.to) {
        (None, None) => None,
        (from, to) => Some(Interval {
            start: from.unwrap_or(i64::MIN),
            end: to.unwrap_or(now),
        }),
    };
    let record = &project.data().settings()?;
    let whole = forecast::forecast(&history, &history, vocab, now);
    let next = whole.next_in_loop(vocab).map(|r| LoopPlace {
        sprint: r.sprint.clone(),
    });
    let forecast = if query.tasks.is_some() {
        forecast::forecast(&slice, &history, vocab, now).with_estimates_of(&whole)
    } else {
        whole
    };
    Ok(ProjectStats {
        progress: progress::progress(&slice, vocab),
        forecast: StatsForecast { forecast, next },
        time_use: time::time_use(&slice, period, now),
        stats: time::project_numbers(&history, record, vocab, now),
        histogram: time::histogram(&history),
        actors: people::actors(&history, now),
    })
}

#[cfg(test)]
mod tests;
