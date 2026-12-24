use std::collections::{BTreeMap, HashSet};

use atm_common::{ObjectId, TaskHandle, TaskKey};
use atm_review::code_review::{
    self, ChangeOwners, CodeReview, CommitId, CommitOwners, DiffRecipe, Owner, RecipeCache,
    RoundNumber, VersionTree,
};
use atm_vcs::DiffOptions;
use serde::Serialize;

use super::{Project, rounds};

/// The lines of one file of a view that its review's tasks wrote.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct ReviewLines {
    /// Whether the file is the review's: a line it changes is, or it changes none that could say (a binary file, one
    /// only renamed), or a submodule's move whose mover isn't known.
    pub in_review: bool,
    /// Its lines at the view's end that the review's tasks added or changed.
    pub added: Vec<u32>,
    /// Its lines at the view's start that the review's tasks deleted.
    pub deleted: Vec<u32>,
}

/// The review's lines of each file of its view of round `shown` (since round `against`), by the file's path; none when
/// the review names no task (all of it is the review's), when the view doesn't run from a commit to a commit (the
/// working tree, files reviewed whole), or when version control can't attribute it.
#[must_use]
pub fn review_lines(
    project: &Project,
    vcs: &atm_vcs::Vcs,
    review: &CodeReview,
    (shown, against): (u32, Option<u32>),
) -> Option<BTreeMap<String, ReviewLines>> {
    let tasks = review_tasks(project, &review.covers);
    if tasks.is_empty() {
        return None;
    }
    let (from, to) = view_commits(review, shown, against)?;
    let repo = rounds::review_repository(vcs, review).ok()?;
    let owners = commit_owners(project);
    let recipe = DiffRecipe::new(
        &VersionTree::Commit(from),
        &VersionTree::Commit(to),
        &DiffOptions::default(),
    );
    let found = match RecipeCache::of(&*repo) {
        Some(cache) => cache.owners(&recipe, &*repo, &owners),
        None => code_review::attribute(&recipe, &*repo, &owners),
    }
    .ok()?;
    Some(lines_of(&found, &tasks))
}

fn review_tasks(project: &Project, handles: &[TaskHandle]) -> HashSet<TaskKey> {
    handles
        .iter()
        .filter_map(|handle| match handle {
            TaskHandle::Key(key) => Some(key.clone()),
            TaskHandle::Id(id) => project.store().get_task(id).ok().flatten().and_then(key_of),
        })
        .collect()
}

fn key_of(task: &atm_common::Task) -> Option<TaskKey> {
    task.key()
        .cloned()
        .or_else(|| TaskKey::parse(task.id()?.as_str()).ok())
}

pub(crate) fn commit_owners(project: &Project) -> CommitOwners {
    let mut owners = recorded_owners(project);
    let rewrites = project
        .review_store()
        .lock()
        .map(|store| store.rewrites().unwrap_or_default())
        .unwrap_or_default();
    for _ in 0..=rewrites.len() {
        let before = owners.clone();
        for rewrite in &rewrites {
            rewrite.apply_to_owners(&mut owners);
        }
        if owners == before {
            break;
        }
    }
    owners
}

fn recorded_owners(project: &Project) -> CommitOwners {
    let store = project.store();
    let mut owners = CommitOwners::default();
    let tasks = store.list_tasks().unwrap_or_default();
    let archived = store.list_archived().unwrap_or_default();
    for task in tasks.iter().chain(&archived) {
        if let (Some(key), Some(commit)) = (key_of(task), task.commit())
            && let Ok(commit) = ObjectId::parse(commit.as_str())
        {
            owners.record(CommitId::new(commit), key);
        }
    }
    owners
}

fn view_commits(
    review: &CodeReview,
    shown: u32,
    against: Option<u32>,
) -> Option<(CommitId, CommitId)> {
    let commit_of = |n: u32| {
        let round = review.round(RoundNumber::new(n)?).ok()?;
        round.content.version.commit().cloned()
    };
    let to = commit_of(shown)?;
    let from = if let Some(m) = against {
        commit_of(m)?
    } else {
        commit_of(1)?;
        review.baseline().commit()?.clone()
    };
    Some((from, to))
}

fn lines_of(changes: &[ChangeOwners], tasks: &HashSet<TaskKey>) -> BTreeMap<String, ReviewLines> {
    let ours = |owner: &Owner| matches!(owner, Owner::Task(task) if tasks.contains(task));
    changes
        .iter()
        .filter_map(|change| match change {
            ChangeOwners::File(file) => {
                let path = file
                    .change
                    .path_after()
                    .or_else(|| file.change.path_before())?;
                let added: Vec<u32> = file
                    .lines
                    .iter()
                    .filter(|l| ours(&l.owner))
                    .map(|l| l.line.0)
                    .collect();
                let deleted: Vec<u32> = file
                    .deleted
                    .iter()
                    .filter(|l| ours(&l.owner))
                    .map(|l| l.line.0)
                    .collect();
                let silent = file.lines.is_empty() && file.deleted.is_empty();
                Some((
                    path.to_string(),
                    ReviewLines {
                        in_review: silent || !added.is_empty() || !deleted.is_empty(),
                        added,
                        deleted,
                    },
                ))
            }
            ChangeOwners::Pointer(pointer) => Some((
                pointer.pointer.path.to_string(),
                ReviewLines {
                    in_review: pointer.owner.as_ref().is_none_or(ours),
                    ..ReviewLines::default()
                },
            )),
        })
        .collect()
}

#[cfg(test)]
mod tests;
