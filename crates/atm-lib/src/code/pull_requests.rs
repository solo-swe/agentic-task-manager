//! A task's pull request (`atm vcs pr`), its merge (`atm vcs pushed`), and the releases a merge completes (DM-4.3,
//! SR-3.7): tasks are In PR, then Merged, and a planned release is released once all its tasks are merged.

use atm_common::edits::touch;
use atm_common::py::repr_str;
use atm_common::repository::web_address;
use atm_common::time::parse_iso;
use atm_common::{Error, Kind, ProjectRecord, ReleaseState, Result, Task, Vocabulary};
use atm_db::working::ChangeData;
use serde::{Serialize, Serializer};
use serde_json::Value;

use crate::lookup::task_at;
use crate::project::Project;

/// `atm vcs pr`: the PR that contains the tasks (DM-4.3: they are then In PR), a merge recorded before forgotten.
/// Returns the task IDs.
///
/// # Errors
/// A number that isn't positive, an address that isn't http(s) (the dashboard links to it: never `javascript:` or
/// `data:`, docs/security-review.md F9), an unknown task (then none is recorded).
pub fn record_pr(
    project: &mut Project,
    ids: &[String],
    number: i64,
    url: &str,
) -> Result<Vec<String>> {
    if number <= 0 {
        return Err(Error::Invalid(
            "--number must be a positive whole number".into(),
        ));
    }
    if !web_address(url) {
        return Err(Error::Invalid(format!(
            "--url must be an http:// or https:// address, not {}",
            repr_str(url)
        )));
    }
    let actor = project.actor().map(ToString::to_string);
    let stamp = project.now_iso();
    project.change(|work: &mut ChangeData| {
        let found = ids
            .iter()
            .map(|id| task_at(work, id))
            .collect::<Result<Vec<usize>>>()?;
        let mut recorded = Vec::new();
        for at in found {
            let task = &mut work.tasks()[at];
            task.record_pull_request(number, url);
            touch(task, actor.as_deref(), &stamp);
            recorded.push(task.id().unwrap_or_default().to_string());
        }
        Ok(recorded)
    })
}

fn pr_number(task: &Task) -> Option<i64> {
    task.pull_request_number()
}

fn id_of(task: &Task) -> String {
    task.id().unwrap_or_default().to_string()
}

/// A planned release a merge didn't complete, and its tasks not merged yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingRelease {
    pub release: String,
    pub waiting: Vec<String>,
}

/// What recording a PR's merge did: the tasks it merged, those already merged, the releases it completed and those
/// it left planned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MergeRecord {
    pub pr: i64,
    pub tasks: Vec<String>,
    pub already: Vec<String>,
    pub released: Vec<String>,
    /// Served as a map of each release to its waiting tasks, in the releases' order.
    #[serde(serialize_with = "pending_map")]
    pub pending: Vec<PendingRelease>,
}

fn pending_map<S: Serializer>(
    pending: &[PendingRelease],
    serializer: S,
) -> std::result::Result<S::Ok, S::Error> {
    serializer.collect_map(pending.iter().map(|p| (&p.release, &p.waiting)))
}

/// Release the planned releases the merged PR completes (SR-3.7): every task of the release in tasks.json (its own
/// release, or its sprint's) is merged, in this PR or another (T-486); archived and skipped tasks don't hold it back.
/// Returns the released IDs and, for the others, the tasks still keeping them planned.
fn release_with_merge(
    document: &mut ProjectRecord,
    merged: &[usize],
    pr: i64,
    at: &str,
) -> Result<(Vec<String>, Vec<PendingRelease>)> {
    let vocab = Vocabulary::of_document(document)?;
    let tasks: Vec<Task> = document.tasks().to_vec();
    let touched: Vec<&str> = merged
        .iter()
        .filter_map(|i| vocab.effective_release(&tasks[*i]))
        .collect();
    let url = merged.iter().find_map(|i| {
        tasks[*i]
            .pull_request()
            .and_then(|p| p.get("url"))
            .and_then(Value::as_str)
    });
    let (mut released, mut pending) = (Vec::new(), Vec::new());
    let mut all = vocab.releases.clone();
    for release in &mut all {
        if !touched.contains(&release.id()) || release.state() != ReleaseState::Planned {
            continue;
        }
        let id = release.id().to_string();
        let mine: Vec<&Task> = tasks
            .iter()
            .filter(|t| vocab.effective_release(t) == Some(id.as_str()))
            .filter(|t| t.kind(&vocab) != Some(Kind::Skipped))
            .collect();
        let waiting: Vec<String> = mine
            .iter()
            .filter(|t| !t.is_merged())
            .map(|t| id_of(t))
            .collect();
        if !waiting.is_empty() {
            pending.push(PendingRelease {
                release: id,
                waiting,
            });
            continue;
        }
        // Released when its last task was merged: this merge, or a later one recorded before it
        let last = mine
            .iter()
            .filter_map(|t| t.merged_at())
            .filter_map(|m| parse_iso(m).map(|when| (when, m)))
            .max_by_key(|(when, _)| *when)
            .map_or(at, |(_, m)| m);
        release.release_by_pull_request(pr, url, last);
        released.push(id);
    }
    // Only a project that has releases: its settings aren't made for this
    if !released.is_empty() {
        document.set_releases(&all);
    }
    Ok((released, pending))
}

/// `atm vcs pushed`: PR `pr` was merged (at `at`, default now), on every task that records it (DM-4.3: they are then
/// Merged); the releases it completes are released.
///
/// # Errors
/// A time that isn't one, no task in that PR.
pub fn record_merge(project: &mut Project, pr: i64, at: Option<&str>) -> Result<MergeRecord> {
    if let Some(at) = at
        && parse_iso(at).is_none()
    {
        return Err(Error::Invalid(format!(
            "--at needs a time like 2026-10-24T18:00:00Z, not {}",
            repr_str(at)
        )));
    }
    let actor = project.actor().map(ToString::to_string);
    let stamp = project.now_iso();
    project.change(|work: &mut ChangeData| {
        let in_pr: Vec<usize> = work
            .document
            .tasks()
            .iter()
            .enumerate()
            .filter(|(_, t)| pr_number(t) == Some(pr))
            .map(|(i, _)| i)
            .collect();
        if in_pr.is_empty() {
            return Err(Error::failed(format!(
                "no task records PR #{pr} (atm vcs pr records it)"
            )));
        }
        let when = at.map_or_else(|| stamp.clone(), String::from);
        let (mut changed, mut already) = (Vec::new(), Vec::new());
        for i in &in_pr {
            let task = &mut work.tasks()[*i];
            let id = id_of(task);
            if task.is_merged() {
                already.push(id);
            } else {
                task.record_merge(&when);
                touch(task, actor.as_deref(), &stamp);
                changed.push(id);
            }
        }
        let (released, pending) = release_with_merge(&mut work.document, &in_pr, pr, &when)?;
        Ok(MergeRecord {
            pr,
            tasks: changed,
            already,
            released,
            pending,
        })
    })
}

#[cfg(test)]
mod tests;
