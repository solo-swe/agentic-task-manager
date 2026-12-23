//! When the work will be done (docs/dashboard-v2-requirements.md §3, SR-7.4): the agents' pace from their recent work,
//! and each sprint's tasks counted, the work left accumulating in the loop's order (the active sprint, the planned
//! ones in order, the backlog), as `/atm-loop-tasks --all` takes it.

use std::collections::HashMap;

use atm_common::{Kind, SprintId, SprintState, TaskId, Vocabulary};
use serde::Serialize;

use super::Item;

/// A gap between completions longer than this is idle time, not work.
pub const GAP_CAP_MINUTES: f64 = 30.0;
/// The pace is the last this many timed completions'.
pub const HISTORY: usize = 10;
/// Below this many timed completions there is no pace.
pub const MIN_HISTORY: usize = 3;

const MINUTE: f64 = 60_000.0;

/// Minutes per task: the middle of the recent ones, and the quartiles around it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, specta::Type)]
pub struct Pace {
    pub likely: f64,
    pub low: f64,
    pub high: f64,
    pub based_on: usize,
}

/// A likely value and the range around it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, specta::Type)]
pub struct Spread<T> {
    pub likely: T,
    pub low: T,
    pub high: T,
}

impl<T: Copy> Spread<T> {
    /// `[likely, low, high]`.
    #[must_use]
    pub fn of([likely, low, high]: [T; 3]) -> Self {
        Self { likely, low, high }
    }
}

/// A sprint's tasks (or the backlog's: `sprint` none), counted, and when they may be done. Served with
/// `completed_at` and `estimate` (`{minutes, finish_at}`, each a [`Spread`]) only when it has them.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct SprintRow {
    pub sprint: Option<SprintId>,
    /// All but the skipped ones.
    pub total: usize,
    pub done: usize,
    pub skipped: usize,
    /// Agent work left on them (atm's `agent_work`).
    pub remaining: usize,
    pub blocked: usize,
    /// In review and waiting for the reviewer, not back with the agent.
    pub in_review: usize,
    pub state: RowProgress,
    /// The last completion, once every task is finished.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = i64)]
    pub completed_at: Option<i64>,
    /// Working minutes until it is done, and the time then, from now: (likely, low, high) each.
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "estimate_fields"
    )]
    #[specta(type = SprintEstimate)]
    pub estimate: Option<([f64; 3], [i64; 3])>,
}

/// A row's estimate as it is served: the working minutes until it is done, and the time then (ms).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, specta::Type)]
pub struct SprintEstimate {
    pub minutes: Spread<f64>,
    pub finish_at: Spread<i64>,
}

/// How far a row's tasks have come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum RowProgress {
    /// Every task finished.
    Done,
    /// Something moved.
    InProgress,
    NotStarted,
}

#[allow(clippy::ref_option)] // reason: serde's serialize_with passes a reference to the field
fn estimate_fields<S: serde::Serializer>(
    estimate: &Option<([f64; 3], [i64; 3])>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    estimate
        .map(|(minutes, at)| SprintEstimate {
            minutes: Spread::of(minutes),
            finish_at: Spread::of(at),
        })
        .serialize(serializer)
}

/// The pace and the rows, served as `{pace, sprints}`, the backlog's `sprint` null.
#[derive(Debug, Clone, Default, PartialEq, Serialize, specta::Type)]
pub struct Forecast {
    pub pace: Option<Pace>,
    #[serde(rename = "sprints")]
    pub rows: Vec<SprintRow>,
}

/// Each done task's minutes of work (atm's, every attempt and round), oldest first, as (task, completed at, minutes):
/// for one without work, the gap since the completion before it, capped; the first such has nothing to measure from.
pub(super) fn durations(history: &[&Item]) -> Vec<(TaskId, i64, f64)> {
    let mut finished: Vec<(&Item, i64)> = history
        .iter()
        .filter(|i| i.kind == Some(Kind::Done))
        .filter_map(|i| i.completed_at().map(|end| (*i, end)))
        .collect();
    finished.sort_by_key(|(_, end)| *end);
    let mut out = Vec::new();
    for (n, (item, end)) in finished.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        // reason: milliseconds between two times, far below 2^52
        let minutes = item.work_minutes().or_else(|| {
            (n > 0).then(|| ((end - finished[n - 1].1) as f64 / MINUTE).min(GAP_CAP_MINUTES))
        });
        if let Some(minutes) = minutes {
            out.push((item.id.clone(), *end, minutes));
        }
    }
    out
}

/// Linear interpolation between the closest ranks (`p` in 0..1) of sorted values.
fn percentile(sorted: &[f64], p: f64) -> f64 {
    #[allow(clippy::cast_precision_loss)] // reason: a count of tasks
    let rank = p * (sorted.len() - 1) as f64;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // reason: 0 ≤ rank < len
    let (lo, hi) = (rank.floor() as usize, rank.ceil() as usize);
    #[allow(clippy::cast_precision_loss)] // reason: a small index
    let part = rank - lo as f64;
    sorted[lo] + (sorted[hi] - sorted[lo]) * part
}

/// The pace of the last [`HISTORY`] durations; none with fewer than [`MIN_HISTORY`].
#[must_use]
pub fn pace(minutes: &[f64]) -> Option<Pace> {
    let recent = &minutes[minutes.len().saturating_sub(HISTORY)..];
    if recent.len() < MIN_HISTORY {
        return None;
    }
    let mut sorted = recent.to_vec();
    sorted.sort_by(f64::total_cmp);
    Some(Pace {
        likely: percentile(&sorted, 0.5),
        low: percentile(&sorted, 0.25),
        high: percentile(&sorted, 0.75),
        based_on: recent.len(),
    })
}

/// Where the loop takes a row's work: the active sprint first, the planned ones, the backlog; a closed one none.
fn loop_rank(row: &SprintRow, state_of: &HashMap<SprintId, SprintState>) -> Option<u8> {
    match row.sprint.as_ref() {
        None => Some(2),
        Some(id) => match state_of.get(id) {
            Some(SprintState::Active) => Some(0),
            Some(SprintState::Closed) => None,
            _ => Some(1),
        },
    }
}

fn sprint_states(vocab: &Vocabulary) -> Vec<(SprintId, SprintState)> {
    vocab
        .sprints
        .iter()
        .map(|s| (s.id().clone(), s.state()))
        .collect()
}

/// The rows of `tasks`, with estimates from `history`'s pace: the closed sprints in the project's order, then the
/// active one, the planned ones and the backlog, each only when it has tasks. Tasks done with the user leave the pace
/// out (their time includes waiting on them).
#[must_use]
pub(crate) fn forecast(
    tasks: &[&Item],
    history: &[&Item],
    vocab: &Vocabulary,
    now: i64,
) -> Forecast {
    let together: std::collections::HashSet<&TaskId> = history
        .iter()
        .filter(|i| i.with_user)
        .map(|i| &i.id)
        .collect();
    let minutes: Vec<f64> = durations(history)
        .into_iter()
        .filter(|(id, _, _)| !together.contains(id))
        .map(|(_, _, m)| m)
        .collect();
    let pace = pace(&minutes);
    let states = sprint_states(vocab);
    let state_of: HashMap<SprintId, SprintState> = states.iter().cloned().collect();
    let mut groups: HashMap<Option<SprintId>, Vec<&Item>> = HashMap::new();
    for item in tasks {
        let key = item.sprint.clone().filter(|s| state_of.contains_key(s));
        groups.entry(key).or_default().push(item);
    }
    let of_state = |wanted: SprintState| {
        states
            .iter()
            .filter(move |(_, state)| *state == wanted)
            .map(|(id, _)| Some(id.clone()))
            .collect::<Vec<_>>()
    };
    let keys: Vec<Option<SprintId>> = [
        of_state(SprintState::Closed),
        of_state(SprintState::Active),
        of_state(SprintState::Planned),
        vec![None],
    ]
    .concat()
    .into_iter()
    .filter(|k| groups.contains_key(k))
    .collect();
    let mut rows: Vec<SprintRow> = keys
        .into_iter()
        .map(|key| row(key.clone(), &groups[&key]))
        .collect();
    if let Some(pace) = pace {
        let mut order: Vec<usize> = (0..rows.len())
            // One with nothing left adds nothing and gets no estimate
            .filter(|&n| {
                rows[n].state != RowProgress::Done
                    && rows[n].remaining > 0
                    && loop_rank(&rows[n], &state_of).is_some()
            })
            .collect();
        order.sort_by_key(|&n| loop_rank(&rows[n], &state_of));
        let mut cumulative = 0usize;
        for n in order {
            cumulative += rows[n].remaining;
            #[allow(clippy::cast_precision_loss)] // reason: a count of tasks
            let left = cumulative as f64;
            let minutes = [left * pace.likely, left * pace.low, left * pace.high];
            #[allow(clippy::cast_possible_truncation)]
            // reason: minutes of work as milliseconds, far below 2^63
            let finish = minutes.map(|m| now + (m * MINUTE) as i64);
            rows[n].estimate = Some((minutes, finish));
        }
    }
    Forecast { pace, rows }
}

fn row(sprint: Option<SprintId>, own: &[&Item]) -> SprintRow {
    let count = |f: &dyn Fn(&Item) -> bool| own.iter().filter(|i| f(i)).count();
    let done = count(&|i| i.kind == Some(Kind::Done));
    let skipped = count(&|i| i.kind == Some(Kind::Skipped));
    let finished = own
        .iter()
        .all(|i| matches!(i.kind, Some(Kind::Done | Kind::Skipped)));
    // Started once something moved: done, active, in review or a status atm doesn't know. Blocked work hasn't begun
    let started = own
        .iter()
        .any(|i| !matches!(i.kind, Some(Kind::Todo | Kind::Skipped | Kind::Blocked)));
    SprintRow {
        sprint,
        total: own.len() - skipped,
        done,
        skipped,
        remaining: count(&|i| i.agent_work),
        blocked: count(&|i| i.kind == Some(Kind::Blocked)),
        in_review: count(&|i| i.kind == Some(Kind::Review) && !i.agent_work),
        state: if finished {
            RowProgress::Done
        } else if started {
            RowProgress::InProgress
        } else {
            RowProgress::NotStarted
        },
        completed_at: finished
            .then(|| {
                own.iter()
                    .filter(|i| i.kind == Some(Kind::Done))
                    .filter_map(|i| i.completed_at())
                    .max()
            })
            .flatten(),
        estimate: None,
    }
}

impl Forecast {
    /// A slice's rows with the whole project's estimates (T-239): the loop works through whole sprints, so when one
    /// finishes doesn't depend on the slice. A sprint the slice has finished keeps none.
    #[must_use]
    pub fn with_estimates_of(mut self, whole: &Forecast) -> Forecast {
        for row in &mut self.rows {
            row.estimate = if row.state == RowProgress::Done {
                None
            } else {
                whole
                    .rows
                    .iter()
                    .find(|w| w.sprint == row.sprint)
                    .and_then(|w| w.estimate)
            };
        }
        self.pace = whole.pace;
        self
    }

    /// The row the loop works on first: the first unfinished one in its order.
    #[must_use]
    pub fn next_in_loop(&self, vocab: &Vocabulary) -> Option<&SprintRow> {
        let state_of: HashMap<SprintId, SprintState> = sprint_states(vocab).into_iter().collect();
        self.rows
            .iter()
            .filter(|r| r.state != RowProgress::Done)
            .filter_map(|r| loop_rank(r, &state_of).map(|rank| (rank, r)))
            .min_by_key(|(rank, _)| *rank)
            .map(|(_, r)| r)
    }
}
