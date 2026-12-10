//! A task's work by one rule (ATM-721, docs/dashboard-derived-state.md group D, decision 4): every attempt and every
//! round counts. Its work is its ended attempts (`attempts`) and its current one (from `started_at`), less the time it
//! waited: its review rounds (`reviews`, and the round open now) and its blocks (`blocks`, and the block now). The
//! task views carry it (`derived.work`), and the summary's agent time is made of it.

use atm_common::task::HistoryEntry;
use atm_common::time::{format_iso, parse_iso};
use atm_common::{Kind, Task, Vocabulary};
use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

/// A time in seconds since 1970, served as ISO 8601.
#[allow(clippy::trivially_copy_pass_by_ref)] // reason: serde's serialize_with passes a reference
fn iso<S: Serializer>(seconds: &i64, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&format_iso(*seconds))
}

/// A stretch of work: (start, end) in seconds since 1970, and who did it. Served as `{from, to, by?}`, the times in
/// ISO 8601.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Span {
    #[serde(serialize_with = "iso")]
    pub from: i64,
    #[serde(serialize_with = "iso")]
    pub to: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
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
    /// The work's length in seconds.
    #[must_use]
    pub fn seconds(&self) -> i64 {
        self.spans.iter().map(|s| s.to - s.from).sum()
    }
}

impl Serialize for Work {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[allow(clippy::cast_precision_loss)] // reason: seconds of work, far below 2^52
        let minutes = self.seconds() as f64 / 60.0;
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
    recorded: impl Iterator<Item = HistoryEntry<'t>>,
) -> Vec<(i64, i64, Option<String>)> {
    recorded
        .filter_map(|i| {
            let (from, to) = (parse_iso(i.from()?)?, parse_iso(i.to()?)?);
            let by = i.by().filter(|by| !by.is_empty()).map(String::from);
            (to >= from).then_some((from, to, by))
        })
        .collect()
}

/// The current attempt's stretch, (start, end), by its kind: to now while active; to the review's request or the
/// block's start while it waits; to its completion once done (to its review's request in a file from before rounds
/// were kept); none while it isn't started (to do, skipped).
fn current(vocab: &Vocabulary, task: &Task, now: i64) -> Option<(i64, i64)> {
    let at = |written: Option<&str>| written.and_then(parse_iso);
    let start = at(task.started_at())?;
    let end = match task.kind(vocab)? {
        Kind::Active => now,
        Kind::Review => at(task.review_requested_at()).or_else(|| at(task.updated_at()))?,
        Kind::Blocked => at(task.blocked_at()).or_else(|| at(task.updated_at()))?,
        Kind::Done => {
            let rounds_kept = task.review_rounds().next().is_some();
            let requested = at(task.review_requested_at()).filter(|_| !rounds_kept);
            requested
                .or_else(|| at(task.completed_at()))
                .or_else(|| at(task.updated_at()))
                .unwrap_or(start)
        }
        Kind::Todo | Kind::Skipped => return None,
    };
    // An end before the start is a time that can't be: no work to count from it
    (end >= start).then_some((start, end))
}

/// `(from, to)` less every waiting interval in `waits` (sorted by start): the pieces left, in order.
fn less(from: i64, to: i64, waits: &[(i64, i64)]) -> Vec<(i64, i64)> {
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
pub fn work_of(vocab: &Vocabulary, task: &Task, now: i64) -> Option<Work> {
    let mut stretches: Vec<(i64, i64, Option<String>)> = intervals(task.attempts());
    if let Some((from, to)) = current(vocab, task, now) {
        stretches.push((from, to, task.worker().map(String::from)));
    }
    if stretches.is_empty() {
        return None;
    }
    let mut waits: Vec<(i64, i64)> = intervals(task.review_rounds())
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
