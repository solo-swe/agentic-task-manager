//! Why a finished task stays in `tasks.json` when the others are archived (T-352).

use std::collections::HashSet;

use atm_common::archive::{
    archive_settings, awaits_sprint_review, finished_at, in_open_pr, recent_since,
};
use atm_common::py::{py_str, py_str_opt};
use atm_common::time::format_iso;
use atm_common::{Kind, ProjectRecord, Task, Vocabulary};
use serde_json::{Value, json};

use super::{id_of, tasks_of};

/// A number of days as Python prints it: `--keep-days 3` is a float (`3.0`), `meta.archive.keep_days` as written.
pub(super) fn days_text(document: &ProjectRecord, keep: Option<f64>) -> String {
    if let Some(keep) = keep {
        return if keep.fract() == 0.0 {
            format!("{keep:.1}")
        } else {
            format!("{keep}")
        };
    }
    let given = document
        .setting("archive")
        .and_then(|a| a.get("keep_days"))
        .filter(|d| d.as_f64().is_some_and(|n| n >= 0.0));
    given.map_or_else(
        || {
            let days = archive_settings(document).keep_days;
            format!("{days}")
        },
        py_str,
    )
}

/// The finished tasks that stay in `tasks.json`, and why, as [`atm_common::archive::archivable_by`] decides: in an
/// open PR, waiting for its sprint's review (ATM-668), finished in the last keep days, not before `--before`, not in
/// the `--sprint` chosen. `[{id, reason}]`, in file order.
pub(super) fn kept_finished(
    document: &ProjectRecord,
    vocab: &Vocabulary,
    moving: &[Task],
    before: Option<i64>,
    keep: Option<f64>,
    sprints: Option<&HashSet<String>>,
    now: i64,
) -> Vec<Value> {
    let days = days_text(document, keep);
    let recent = recent_since(document, keep, now);
    let moved: Vec<Value> = moving.iter().map(id_of).collect();
    let mut kept = Vec::new();
    for t in tasks_of(document) {
        let id = t.get("id").cloned().unwrap_or(Value::Null);
        if moved.contains(&id)
            || !matches!(
                vocab.kind_of(t.get("status")),
                Some(Kind::Done | Kind::Skipped)
            )
        {
            continue;
        }
        let finished = finished_at(t);
        let reason = if in_open_pr(t) {
            format!(
                "in open PR #{}",
                py_str_opt(t.get("pr").and_then(|p| p.get("number")))
            )
        } else if awaits_sprint_review(t) {
            "waiting for its sprint's review".to_string()
        } else if finished.is_some_and(|f| f > recent) {
            format!("finished in the last {days} days")
        } else if let Some(before) = before
            && finished.is_none_or(|f| f >= before)
        {
            format!("finished on or after {}", &format_iso(before)[..10])
        } else {
            // The reasons above are archivable_by's: a finished task that stays for none of them was left out by the
            // sprints chosen
            debug_assert!(sprints.is_some(), "{id} stays for no reason");
            "not in the sprints chosen".to_string()
        };
        kept.push(json!({"id": id, "reason": reason}));
    }
    kept
}

#[cfg(test)]
mod tests;
