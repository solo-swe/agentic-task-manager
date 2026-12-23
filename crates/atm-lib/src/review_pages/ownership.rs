//! Which lines of a view are its review's tasks' (ATM-1129, ADR-018 §4.3): each line the view changes is owned by its
//! blame origin's commit's task ([`code_review::attribute`]), a deleted line by its deleting commit's, the commits'
//! tasks those `atm vcs commit` recorded, else the task key a commit's subject names. The page's files sidebar shows
//! the review's files or every file of the range by it, and colors the review's lines apart from the range's others.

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

/// The review's tasks by their keys: a task it names by ID, by the project's task of that ID (one with no key owns no
/// line, as no commit can name it).
fn review_tasks(project: &Project, handles: &[TaskHandle]) -> HashSet<TaskKey> {
    handles
        .iter()
        .filter_map(|handle| match handle {
            TaskHandle::Key(key) => Some(key.clone()),
            TaskHandle::Id(id) => project.store().get_task(id).ok().flatten().and_then(key_of),
        })
        .collect()
}

/// The key commits name `task` by: its own, else its ID where that reads as one (a project from before keys, whose
/// IDs were `T-001`).
fn key_of(task: &atm_common::Task) -> Option<TaskKey> {
    task.key()
        .cloned()
        .or_else(|| TaskKey::parse(task.id()?.as_str()).ok())
}

/// The commit each of the project's tasks, archived ones too, recorded as its own, moved through the history rewrites
/// recorded (ADR-018 §4.6): a rebased commit's task is its new commit's too, through a rewrite of a rewrite as well.
pub(crate) fn commit_owners(project: &Project) -> CommitOwners {
    let mut owners = recorded_owners(project);
    let rewrites = project
        .review_store()
        .lock()
        .map(|store| store.rewrites().unwrap_or_default())
        .unwrap_or_default();
    // Applied until nothing moves: a rewrite of a commit another one made is applied once the first is, in any order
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

/// The commit each of the project's tasks, archived ones too, recorded as its own.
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

/// The commits a view runs between: from the review's baseline, when its first round is a commit, or round
/// `against`'s commit, to round `shown`'s commit. None where one isn't a commit (a round that stored its change).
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

/// Each changed file's lines that `tasks` own, by its path (its path before, for a file deleted).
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
