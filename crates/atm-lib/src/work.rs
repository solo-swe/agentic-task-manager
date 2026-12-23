//! A task's work by one rule (ATM-721, docs/dashboard-derived-state.md group D, decision 4): every attempt and every
//! round counts. Its work is its ended attempts (`attempts`) and its current one (from `started_at`), less the time it
//! waited: its review rounds (`reviews`, and the round open now) and its blocks (`blocks`, and the block now). The
//! task views carry it (`derived.work`), and the summary's agent time is made of it.

use std::time::Duration;

use atm_common::task::HistoryEntry;
use atm_common::{Actor, Instant, Kind, Task, Vocabulary};
use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

/// A stretch of work, its `from` never after its `to`, and who did it. Served as `{from, to, by?}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename = "WorkSpan")]
pub struct Span {
    pub from: Instant,
    pub to: Instant,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Actor)]
    pub by: Option<Actor>,
}

/// A task's work: its spans in time order, and whether it is going on now. Served as the task views give it:
/// `{minutes, live, spans}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Work {
    pub spans: Vec<Span>,
    /// An agent is at it now (the task is active): its last span runs to now.
    pub live: bool,
}

impl Work {
    /// The work's length: its spans' added up.
    #[must_use]
    pub fn duration(&self) -> Duration {
        self.spans
            .iter()
            .filter_map(|s| s.to.duration_since(s.from))
            .sum()
    }
}

// Its TypeScript type: what it is served as
const _: () = {
    #[derive(Serialize, specta::Type)]
    #[serde(rename = "Work")]
    struct ServedWork {
        minutes: f64,
        live: bool,
        spans: Vec<Span>,
    }
    impl specta::Type for Work {
        fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
            <ServedWork as specta::Type>::definition(types)
        }
    }
};

impl Serialize for Work {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let minutes = self.duration().as_secs_f64() / 60.0;
        let mut served = serializer.serialize_struct("Work", 3)?;
        served.serialize_field("minutes", &minutes)?;
        served.serialize_field("live", &self.live)?;
        served.serialize_field("spans", &self.spans)?;
        served.end()
    }
}

/// The `(from, to)` of each of a task's recorded stretches (its attempts, review rounds or blocks) that ended, with
/// each one's `by` (none when empty).
fn intervals<'t>(
    recorded: impl Iterator<Item = &'t HistoryEntry>,
) -> Vec<(Instant, Instant, Option<Actor>)> {
    recorded
        .filter_map(|i| {
            let (from, to) = (i.from()?, i.to()?);
            let by = i.by().filter(|by| *by != "").cloned();
            (to >= from).then_some((from, to, by))
        })
        .collect()
}

/// The current attempt's stretch, (start, end), by its kind: to now while active; to the review's request or the
/// block's start while it waits; to its completion once done (to its review's request in a file from before rounds
/// were kept); none while it isn't started (to do, skipped).
fn current(vocab: &Vocabulary, task: &Task, now: Instant) -> Option<(Instant, Instant)> {
    let start = task.started_at()?;
    let end = match task.kind(vocab)? {
        Kind::Active => now,
        Kind::Review => task.review_requested_at().or_else(|| task.updated_at())?,
        Kind::Blocked => task.blocked_at().or_else(|| task.updated_at())?,
        Kind::Done => {
            let rounds_kept = task.review_rounds().next().is_some();
            let requested = task.review_requested_at().filter(|_| !rounds_kept);
            requested
                .or_else(|| task.completed_at())
                .or_else(|| task.updated_at())
                .unwrap_or(start)
        }
        Kind::Todo | Kind::Skipped => return None,
    };
    // An end before the start is a time that can't be: no work to count from it
    (end >= start).then_some((start, end))
}

/// `(from, to)` less every waiting interval in `waits` (sorted by start): the pieces left, in order.
fn less(from: Instant, to: Instant, waits: &[(Instant, Instant)]) -> Vec<(Instant, Instant)> {
    let mut pieces = Vec::new();
    let mut at = from;
    for &(w_from, w_to) in waits {
        if w_to <= at || w_from >= to {
            continue;
        }
        if w_from > at {
            pieces.push((at, w_from));
        }
        at = at.max(w_to);
        if at >= to {
            break;
        }
    }
    if at < to {
        pieces.push((at, to));
    }
    pieces
}

/// The task's work at `now`, or none when it holds none (never started, or started and gone back without a trace). A
/// finished task without a known end has a zero-length span at its start.
#[must_use]
pub fn work_of(vocab: &Vocabulary, task: &Task, now: Instant) -> Option<Work> {
    let mut stretches: Vec<(Instant, Instant, Option<Actor>)> = intervals(task.attempts());
    if let Some((from, to)) = current(vocab, task, now) {
        stretches.push((from, to, task.worked_by().cloned()));
    }
    if stretches.is_empty() {
        return None;
    }
    let mut waits: Vec<(Instant, Instant)> = intervals(task.review_rounds())
        .into_iter()
        .chain(intervals(task.blocks()))
        .map(|(f, t, _)| (f, t))
        .collect();
    waits.sort_unstable();
    stretches.sort_by_key(|(from, _, _)| *from);
    let mut spans = Vec::new();
    for (from, to, by) in stretches {
        let pieces = less(from, to, &waits);
        if pieces.is_empty() && from == to {
            // A finished attempt with no known length: a zero-length span marks when it was
            spans.push(Span {
                from,
                to,
                by: by.clone(),
            });
        }
        spans.extend(pieces.into_iter().map(|(f, t)| Span {
            from: f,
            to: t,
            by: by.clone(),
        }));
    }
    let live = task.kind(vocab) == Some(Kind::Active);
    Some(Work { spans, live })
}

#[cfg(test)]
mod tests;
