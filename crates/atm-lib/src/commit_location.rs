//! Where a task's work is (ATM-1165, ADR-017 §2): derived from version control and shown beside its status, never
//! stored and never a second status. Its commit (recorded on it) placed by the repository's refs as they are now: a
//! branch that holds it, whether the base branch does, and the first release tag that does. Read for many tasks at once
//! (three git runs whatever their number), so a list of tasks doesn't run git per task.

use std::collections::HashMap;

use atm_common::{BranchName, CommitSha, TagName, Task, TaskId};
use serde::Serialize;

use crate::project::Project;

/// Where one task's commit is, as the repository holds it now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct CommitLocation {
    /// The commit recorded on the task, as recorded.
    pub commit: CommitSha,
    /// A local branch that holds it; none when no branch does (a branch deleted after its merge, say).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = BranchName)]
    pub branch: Option<BranchName>,
    /// The project's base branch (`meta.workflow.base`, else the remote's default branch).
    pub base: BranchName,
    /// Whether the base branch holds it, locally or as `origin` has it, as last fetched: merged.
    pub in_base: bool,
    /// The first tag that holds it: the release it shipped in.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = TagName)]
    pub release: Option<TagName>,
}

/// The project's base branch: its workflow's, else its remote's default branch.
fn base_branch(project: &Project) -> BranchName {
    project
        .store()
        .record()
        .ok()
        .and_then(|record| record.own_workflow().and_then(|w| w.base().cloned()))
        .unwrap_or_else(|| crate::code::default_base(project))
}

/// Where the commit of each of `tasks` that has one is, by task ID. None for a task whose commit this repository
/// doesn't have (another clone's, not fetched yet), and none at all outside a repository or when git fails: it is shown
/// beside a task, so never a reason to refuse showing it.
#[must_use]
pub fn commit_locations(project: &Project, tasks: &[&Task]) -> HashMap<TaskId, CommitLocation> {
    let with_commits: Vec<(&TaskId, &CommitSha)> = tasks
        .iter()
        .filter_map(|t| Some((t.id()?, t.commit()?)))
        .collect();
    let Some(vcs) = project.vcs().filter(|_| !with_commits.is_empty()) else {
        return HashMap::new();
    };
    if !vcs.in_repository() {
        return HashMap::new();
    }
    let mut commits: Vec<CommitSha> = with_commits.iter().map(|(_, c)| (*c).clone()).collect();
    commits.sort();
    commits.dedup();
    let base = base_branch(project);
    let Ok(places) = vcs.commit_places(&commits, &base) else {
        return HashMap::new();
    };
    with_commits
        .into_iter()
        .filter_map(|(id, commit)| {
            let place = places.get(commit)?;
            Some((
                id.clone(),
                CommitLocation {
                    commit: commit.clone(),
                    branch: place.branch.clone(),
                    base: base.clone(),
                    in_base: place.in_base,
                    release: place.release.clone(),
                },
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests;
