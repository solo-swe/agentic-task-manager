use std::collections::{BTreeMap, HashSet};

use atm_common::{ObjectId, TaskHandle, TaskKey};
use atm_review::ReviewStore;
use atm_review::code_review::{
    self, ChangeOwners, CodeReview, CommitId, CommitOwners, DiffRecipe, Owner, RecipeCache,
    ReviewModel, RoundNumber, VersionTree,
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
    /// Who wrote its changed lines that aren't the review's.
    pub others: OtherWriters,
}

/// The writers of a file's changed lines that aren't its review's tasks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum OtherWriters {
    #[default]
    Nobody,
    OtherTasks,
    /// Commits whose task attribution doesn't know: neither recorded on a task nor naming one as their subject's scope.
    NoKnownTask,
    Both,
}

impl OtherWriters {
    fn of(owners: impl IntoIterator<Item = Owner>, ours: &HashSet<TaskKey>) -> Self {
        let (mut tasks, mut unknown) = (false, false);
        for owner in owners {
            match owner {
                Owner::Task(task) if !ours.contains(&task) => tasks = true,
                Owner::Unknown(_) => unknown = true,
                Owner::Task(_) | Owner::Baseline => {}
            }
        }
        match (tasks, unknown) {
            (false, false) => Self::Nobody,
            (true, false) => Self::OtherTasks,
            (false, true) => Self::NoKnownTask,
            (true, true) => Self::Both,
        }
    }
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
    let tasking = atm_common::timings::phase("review lines: the review's tasks");
    let model = ReviewModel::Code(review.clone());
    let tasks = {
        let store = crate::reviews::store(project).ok()?;
        review_tasks(project, &*store, &model)
    };
    drop(tasking);
    if tasks.is_empty() {
        return None;
    }
    let (from, to) = view_commits(review, shown, against)?;
    let repo = rounds::review_repository(vcs, review).ok()?;
    let owning = atm_common::timings::phase("review lines: each commit's task");
    let owners = commit_owners(project);
    drop(owning);
    let attributing = atm_common::timings::phase("review lines: each line attributed");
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
    drop(attributing);
    let _keying = atm_common::timings::phase("review lines: the owners' keys now");
    let store = crate::reviews::store(project).ok()?;
    let current: HashSet<&TaskKey> = owners.tasks().collect();
    let ours: HashSet<TaskKey> = owner_keys(&found)
        .into_iter()
        .filter(|key| {
            tasks.contains(key)
                || (!current.contains(key)
                    && key_now(project, &*store, &model, key)
                        .is_some_and(|now| tasks.contains(&now)))
        })
        .collect();
    Some(lines_of(&found, &ours))
}

fn owner_keys(changes: &[ChangeOwners]) -> HashSet<TaskKey> {
    let task = |owner: &Owner| match owner {
        Owner::Task(key) => Some(key.clone()),
        Owner::Baseline | Owner::Unknown(_) => None,
    };
    changes
        .iter()
        .flat_map(|change| match change {
            ChangeOwners::File(file) => file
                .lines
                .iter()
                .map(|line| &line.owner)
                .chain(file.deleted.iter().map(|line| &line.owner))
                .filter_map(task)
                .collect::<Vec<_>>(),
            ChangeOwners::Pointer(pointer) => {
                pointer.owner.as_ref().and_then(task).into_iter().collect()
            }
        })
        .collect()
}

fn key_now(
    project: &Project,
    store: &dyn ReviewStore,
    review: &ReviewModel,
    key: &TaskKey,
) -> Option<TaskKey> {
    match crate::reviews::key_now(project, Some(store), review, &TaskHandle::Key(key.clone())) {
        TaskHandle::Key(now) => Some(now),
        TaskHandle::Id(id) => TaskKey::parse(id.as_str()).ok(),
    }
}

fn review_tasks(
    project: &Project,
    store: &dyn ReviewStore,
    review: &ReviewModel,
) -> HashSet<TaskKey> {
    let settings = project.settings().ok();
    crate::reviews::covers_now(project, store, review)
        .into_iter()
        .filter_map(|handle| match handle {
            TaskHandle::Key(key) => Some(key),
            TaskHandle::Id(id) => {
                let data = project.data();
                let task = data
                    .task(&id)
                    .ok()
                    .flatten()
                    .or_else(|| data.archived_task(&id).ok().flatten())?;
                key_of(settings.as_ref(), &task)
            }
        })
        .collect()
}

fn key_of(settings: Option<&atm_common::Project>, task: &atm_common::Task) -> Option<TaskKey> {
    settings
        .and_then(|settings| atm_common::keys::key_of(settings, task))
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
    let settings = project.settings().ok();
    let folder = project
        .root()
        .map(|root| root.to_string_lossy().into_owned())
        .unwrap_or_default();
    project
        .runtime()
        .task_digests()
        .with(&folder, project, |digest| {
            let mut owners = CommitOwners::default();
            for entry in digest.tasks() {
                let Some(key) = key_of(settings.as_ref(), &entry.task) else {
                    continue;
                };
                for commit in entry.task.commits() {
                    if let Ok(commit) = ObjectId::parse(commit.as_str()) {
                        owners.record(CommitId::new(commit), key.clone());
                    }
                }
            }
            Ok(owners)
        })
        .unwrap_or_default()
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
                let owners = file
                    .lines
                    .iter()
                    .map(|l| l.owner.clone())
                    .chain(file.deleted.iter().map(|l| l.owner.clone()));
                Some((
                    path.to_string(),
                    ReviewLines {
                        in_review: silent || !added.is_empty() || !deleted.is_empty(),
                        added,
                        deleted,
                        others: OtherWriters::of(owners, tasks),
                    },
                ))
            }
            ChangeOwners::Pointer(pointer) => Some((
                pointer.pointer.path.to_string(),
                ReviewLines {
                    in_review: pointer.owner.as_ref().is_none_or(ours),
                    others: OtherWriters::of(pointer.owner.clone(), tasks),
                    ..ReviewLines::default()
                },
            )),
        })
        .collect()
}

#[cfg(test)]
mod tests;
