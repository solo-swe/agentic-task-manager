use std::collections::HashSet;

use atm_common::archive::{
    archive_settings, awaits_sprint_review, finished_at, in_open_pr, recent_since,
};
use atm_common::{Instant, Project, SprintId, Task, TaskId};

use super::{ArchiveSource, KeptTask, id_of};

pub(super) fn days_text(settings: &Project, keep: Option<f64>) -> String {
    let days = keep.unwrap_or_else(|| archive_settings(settings).keep_days);
    format!("{days}")
}

pub(super) fn kept_finished(
    source: &ArchiveSource,
    moving: &[Task],
    before: Option<Instant>,
    keep: Option<f64>,
    sprints: Option<&HashSet<SprintId>>,
    now: Instant,
) -> Vec<KeptTask> {
    let ArchiveSource {
        settings,
        vocab,
        tasks,
    } = *source;
    let days = days_text(settings, keep);
    let recent = recent_since(settings, keep, now);
    let moved: Vec<Option<TaskId>> = moving.iter().map(id_of).collect();
    let mut kept = Vec::new();
    for t in tasks {
        let id = id_of(t);
        if moved.contains(&id) || !t.is_finished(vocab) {
            continue;
        }
        let finished = finished_at(t);
        let reason = if in_open_pr(t) {
            format!(
                "in open PR #{}",
                t.pull_request_number()
                    .map_or_else(|| "None".to_string(), |number| number.to_string())
            )
        } else if awaits_sprint_review(t) {
            "waiting for its sprint's review".to_string()
        } else if finished.is_some_and(|f| f > recent) {
            format!("finished in the last {days} days")
        } else if let Some(before) = before
            && finished.is_none_or(|f| f >= before)
        {
            format!("finished on or after {}", &before.to_string()[..10])
        } else {
            debug_assert!(sprints.is_some(), "{id:?} stays for no reason");
            "not in the sprints chosen".to_string()
        };
        kept.push(KeptTask { id, reason });
    }
    kept
}

#[cfg(test)]
mod tests;
