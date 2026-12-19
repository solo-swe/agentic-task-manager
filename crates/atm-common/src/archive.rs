//! When to suggest archiving, and what would move (DM-5, CLI-5.1): finished
//! tasks not finished in the last days and not in an open PR, once the task file is big or has many of them.

use std::time::Duration;

use serde::Serialize;
use serde_json::Number;

use crate::vocabulary::Vocabulary;
use crate::{Instant, ProjectRecord, SprintId, StatusId, Task, TaskId};

/// `meta.archive`, with the defaults for what it doesn't set (DM-2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArchiveSettings {
    /// Suggest archiving above this size of `tasks.json`, in KB.
    pub threshold_kb: f64,
    /// Suggest archiving above this many archivable tasks.
    pub threshold_tasks: f64,
    /// Keep tasks finished in the last this many days.
    pub keep_days: f64,
    /// Whether the skills archive on their own when atm suggests it (else they only relay the hint).
    pub auto: bool,
}

/// The project's archive settings.
#[must_use]
pub fn archive_settings(record: &ProjectRecord) -> ArchiveSettings {
    let given = record.info().archive.as_ref();
    let number = |given: Option<&Number>, default: f64| {
        given
            .and_then(Number::as_f64)
            .filter(|n| *n >= 0.0)
            .unwrap_or(default)
    };
    ArchiveSettings {
        threshold_kb: number(given.and_then(|g| g.threshold_kb.as_ref()), 1024.0),
        threshold_tasks: number(given.and_then(|g| g.threshold_tasks.as_ref()), 500.0),
        keep_days: number(given.and_then(|g| g.keep_days.as_ref()), 14.0),
        auto: given.and_then(|g| g.auto).unwrap_or(true),
    }
}

/// When a finished task finished: `completed_at` (done) or `skipped_at` (skipped), else `updated_at` for files from
/// before those were written.
#[must_use]
pub fn finished_at(task: &Task) -> Option<Instant> {
    task.finished_at()
}

fn tasks_of(record: &ProjectRecord) -> impl Iterator<Item = &Task> {
    record.tasks().iter()
}

fn finished(vocab: &Vocabulary, task: &Task) -> bool {
    task.is_finished(vocab)
}

/// The tasks `atm db archive` would move (DM-5.1): done- and skipped-kind, not finished in the last `keep_days`, not
/// in an open PR.
#[must_use]
pub fn archivable<'a>(
    record: &'a ProjectRecord,
    vocab: &Vocabulary,
    now: Instant,
) -> Vec<&'a Task> {
    archivable_by(record, vocab, None, None, now)
}

/// The time `keep` days before `now` (`meta.archive.keep_days` without one); after it for a negative `keep`.
#[must_use]
pub fn recent_since(record: &ProjectRecord, keep: Option<f64>, now: Instant) -> Instant {
    let days = keep.unwrap_or_else(|| archive_settings(record).keep_days);
    let seconds = days * 86_400.0;
    // Not a number is no span; one past what a duration holds is the longest there is
    let span = if seconds.is_nan() {
        Duration::ZERO
    } else {
        Duration::try_from_secs_f64(seconds.abs()).unwrap_or(Duration::MAX)
    };
    if seconds < 0.0 {
        now + span
    } else {
        now - span
    }
}

/// Whether the task is in a PR that isn't merged yet.
#[must_use]
pub fn in_open_pr(task: &Task) -> bool {
    task.in_open_pull_request()
}

/// Whether the task waits for its sprint's end-of-sprint review (a `batch` task done, `sprint_review: pending`): it
/// stays in the task file until reviewed, as closing the sprint asks about it there (ATM-668, audit L6).
#[must_use]
pub fn awaits_sprint_review(task: &Task) -> bool {
    task.awaits_sprint_review()
}

/// [`archivable`], keeping the tasks finished in the last `keep` days (`meta.archive.keep_days` without it), and only
/// those finished before `before` when given (`atm db archive --keep-days`, `--before`). A task waiting for its
/// sprint's review stays.
#[must_use]
pub fn archivable_by<'a>(
    record: &'a ProjectRecord,
    vocab: &Vocabulary,
    before: Option<Instant>,
    keep: Option<f64>,
    now: Instant,
) -> Vec<&'a Task> {
    let recent = recent_since(record, keep, now);
    tasks_of(record)
        .filter(|t| finished(vocab, t))
        .filter(|t| !in_open_pr(t))
        .filter(|t| !awaits_sprint_review(t))
        .filter(|t| finished_at(t).is_none_or(|f| f <= recent))
        .filter(|t| before.is_none_or(|b| finished_at(t).is_some_and(|f| f < b)))
        .collect()
}

/// How much room data takes where it is kept, served as a plain number of bytes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct ByteCount(u64);

impl ByteCount {
    #[must_use]
    pub const fn new(bytes: u64) -> Self {
        Self(bytes)
    }

    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }

    /// Whole kilobytes, rounded down, as atm's reports show a size.
    #[must_use]
    pub const fn kilobytes(self) -> u64 {
        self.0 / 1024
    }
}

/// A size as atm says it: `1.2 MB`, or `512 KB` below a megabyte.
#[must_use]
pub fn format_size(size: ByteCount) -> String {
    if size.get() >= 1_048_576 {
        #[allow(clippy::cast_precision_loss)] // reason: one decimal of megabytes
        let mb = size.get() as f64 / 1_048_576.0;
        format!("{mb:.1} MB")
    } else {
        format!("{} KB", size.kilobytes())
    }
}

/// The suggestion to archive (CLI-5.1), served as `suggest.archive` (and a snapshot's `archive_hint`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ArchiveHint {
    /// The working task data's size.
    pub bytes: ByteCount,
    /// Its finished tasks.
    pub finished: usize,
    /// Those `atm db archive` would move.
    pub archivable: usize,
    /// Whether the skills archive on their own (`meta.archive.auto`).
    pub auto: bool,
    /// The suggestion in words.
    pub text: String,
}

/// An unfinished task whose sprint is closed (T-330).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StrandedTask {
    pub id: Option<TaskId>,
    /// Its name; empty without one.
    pub name: String,
    pub status: Option<StatusId>,
    pub sprint: SprintId,
}

/// The suggestion to archive (CLI-5.1), or None: when the working task data (`size`) is over `threshold_kb`, or has
/// more archivable tasks than `threshold_tasks`, and there is something to move.
#[must_use]
pub fn archive_hint(
    record: &ProjectRecord,
    vocab: &Vocabulary,
    size: ByteCount,
    now: Instant,
) -> Option<ArchiveHint> {
    let settings = archive_settings(record);
    let movable = archivable(record, vocab, now).len();
    #[allow(clippy::cast_precision_loss)] // reason: sizes and counts far below 2^52
    let (over_size, over_count) = (
        size.get() as f64 > settings.threshold_kb * 1024.0,
        movable as f64 > settings.threshold_tasks,
    );
    if movable == 0 || !(over_size || over_count) {
        return None;
    }
    let done = tasks_of(record).filter(|t| finished(vocab, t)).count();
    Some(ArchiveHint {
        bytes: size,
        finished: done,
        archivable: movable,
        auto: settings.auto,
        text: format!(
            "tasks.json is {} with {done} finished tasks; `atm db archive` would move {movable} of them to tasks-archive.json.",
            format_size(size)
        ),
    })
}

/// Unfinished tasks whose sprint is closed (T-330): reopened there, or left by a merge; the loop's default selection
/// never takes them.
#[must_use]
pub fn open_in_closed_sprints(vocab: &Vocabulary, record: &ProjectRecord) -> Vec<StrandedTask> {
    tasks_of(record)
        .filter_map(|t| {
            let sprint = vocab.sprint_of(t)?;
            (sprint.state() == crate::SprintState::Closed && !finished(vocab, t)).then(|| {
                StrandedTask {
                    id: t.id().cloned(),
                    name: t.name().unwrap_or_default().to_string(),
                    status: t.status().cloned(),
                    sprint: sprint.id().clone(),
                }
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn vocab(record: &ProjectRecord) -> Vocabulary {
        Vocabulary::of_record(record).unwrap()
    }

    fn record_from(stored: Value) -> ProjectRecord {
        serde_json::from_value(stored).unwrap()
    }

    #[test]
    fn settings_have_defaults_and_ignore_what_cant_work() {
        let s = archive_settings(&record_from(
            json!({"meta": {"archive": {"keep_days": 3, "threshold_kb": -1, "auto": "no"}}}),
        ));
        assert_eq!(
            s,
            ArchiveSettings {
                threshold_kb: 1024.0,
                threshold_tasks: 500.0,
                keep_days: 3.0,
                auto: true
            }
        );
    }

    /// The tests' now: 2026-05-01
    const NOW: Instant = Instant::from_unix_seconds(1_777_593_600);
    const DAY: Duration = Duration::from_hours(24);

    #[test]
    fn archivable_tasks_are_finished_long_enough_ago_and_not_in_an_open_pr() {
        let doc = json!({"tasks": [
            {"id": "T-1", "status": "done", "completed_at": "2020-01-01T00:00:00Z"},
            {"id": "T-2", "status": "skipped", "skipped_at": "2020-01-01T00:00:00Z"},
            {"id": "T-3", "status": "done", "completed_at": "2020-01-01T00:00:00Z", "pr": {"number": 1}},
            {"id": "T-4", "status": "done", "completed_at": "2026-04-30T00:00:00Z"},
            {"id": "T-5", "status": "todo"},
            {"id": "T-6", "status": "done"},
            {"id": "T-7", "status": "done", "completed_at": "2020-01-01T00:00:00Z", "sprint_review": "pending"}
        ]});
        let record = record_from(doc);
        let ids = |now: Instant| -> Vec<Value> {
            archivable(&record, &vocab(&record), now)
                .iter()
                .map(|t| json!(t.id()))
                .collect()
        };
        assert_eq!(ids(NOW), [json!("T-1"), json!("T-2"), json!("T-6")]);
        // Finished more than the default 14 days before now: T-4 too
        assert_eq!(
            ids(NOW + 15 * DAY),
            [json!("T-1"), json!("T-2"), json!("T-4"), json!("T-6")]
        );
    }

    #[test]
    fn archivable_by_keeps_the_days_asked_and_only_what_was_finished_before_a_time() {
        let doc = json!({"tasks": [
            {"id": "T-1", "status": "done", "completed_at": "2026-04-20T00:00:00Z"},
            {"id": "T-2", "status": "done", "completed_at": "2026-04-29T00:00:00Z"}
        ]});
        let record = record_from(doc);
        let ids = |before: Option<Instant>, keep: Option<f64>| -> Vec<Value> {
            archivable_by(&record, &vocab(&record), before, keep, NOW)
                .iter()
                .map(|t| json!(t.id()))
                .collect()
        };
        // The default 14 days keep both; 7 days keep T-2 alone; none keeps nothing
        assert_eq!(ids(None, None), Vec::<Value>::new());
        assert_eq!(ids(None, Some(7.0)), [json!("T-1")]);
        assert_eq!(ids(None, Some(0.0)), [json!("T-1"), json!("T-2")]);
        assert_eq!(
            ids(Instant::parse("2026-04-21T00:00:00Z"), Some(0.0)),
            [json!("T-1")]
        );
        assert_eq!(recent_since(&record, Some(1.0), NOW), NOW - DAY);
        assert_eq!(recent_since(&record, Some(-1.0), NOW), NOW + DAY);
        assert_eq!(recent_since(&record, Some(0.5), NOW), NOW - DAY / 2);
        assert_eq!(recent_since(&record, Some(f64::NAN), NOW), NOW);
    }

    #[test]
    fn the_hint_comes_when_the_file_is_big_or_holds_many() {
        let record = record_from(
            json!({"meta": {"archive": {"threshold_tasks": 0}}, "tasks": [{"id": "T-1", "status": "done"}]}),
        );
        let hint = archive_hint(&record, &vocab(&record), ByteCount::new(2048), NOW).unwrap();
        assert_eq!(
            hint,
            ArchiveHint {
                bytes: ByteCount::new(2048),
                finished: 1,
                archivable: 1,
                // By default the skills archive on their own
                auto: true,
                text: "tasks.json is 2 KB with 1 finished tasks; `atm db archive` would move 1 of them to tasks-archive.json."
                    .into(),
            }
        );
        // Served in this order
        assert_eq!(
            serde_json::to_string(&hint).unwrap(),
            format!(
                r#"{{"bytes":2048,"finished":1,"archivable":1,"auto":true,"text":{}}}"#,
                json!(hint.text)
            )
        );
        let small = record_from(json!({"tasks": [{"id": "T-1", "status": "done"}]}));
        assert_eq!(
            archive_hint(&small, &vocab(&small), ByteCount::new(2048), NOW),
            None
        );
        assert_eq!(format_size(ByteCount::new(3 * 1_048_576 / 2)), "1.5 MB");
        assert_eq!(format_size(ByteCount::new(1_048_575)), "1023 KB");
        assert_eq!(ByteCount::new(2047).kilobytes(), 1);
    }

    #[test]
    fn open_tasks_in_closed_sprints_are_found() {
        let doc = json!({"meta": {"sprints": [{"id": "Old", "state": "closed"}]}, "tasks": [
            {"id": "T-1", "status": "todo", "sprint": "old", "name": "x"}, {"id": "T-2", "status": "done", "sprint": "Old"},
            {"id": "T-3", "status": "blocked", "sprint": "Old"}
        ]});
        let record = record_from(doc);
        let stranded = open_in_closed_sprints(&vocab(&record), &record);
        // Without a name: empty
        assert_eq!(
            json!(stranded),
            json!([
                {"id": "T-1", "name": "x", "status": "todo", "sprint": "Old"},
                {"id": "T-3", "name": "", "status": "blocked", "sprint": "Old"},
            ])
        );
        assert_eq!(
            serde_json::to_string(&stranded[0]).unwrap(),
            r#"{"id":"T-1","name":"x","status":"todo","sprint":"Old"}"#
        );
    }
}
