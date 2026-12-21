//! A commit round's files (ADR-018 §7): its `rounds/N.json` holds its commit and nothing about its diff, so the files
//! it changed are derived, the changes from where it starts to its commit, from the clone's cache (computed once, as
//! a recipe's two commits never change).

use atm_common::{ObjectId, ProjectPath, TASK_DIR};
use atm_vcs::{ChangeKind, DiffOptions, FileContent, Rev, Vcs};

use super::repository;
use crate::code_review::{
    CommitId, DiffRecipe, RecipeCache, RoundChange, SubmodulePointer, SubmodulePointers,
    VersionTree, changes,
};
use crate::model::{FileChange, FileStatus, Review, RoundKind};

/// `review` with each commit round's files: the changes from where the round starts (the round before's history point, the
/// review's baseline for a first round, or with neither its commit's parent: its commit alone) to its commit, atm's
/// own task folder left out, as a range's round leaves it out. A round this clone can't read (its submodule not here,
/// a commit it hasn't) keeps the files it has.
pub fn with_commit_files(vcs: &Vcs, review: &mut Review) {
    let baseline = review.header.baseline.clone();
    let mut previous_end: Option<String> = None;
    let mut rounds: Vec<_> = review.rounds.iter_mut().collect();
    rounds.sort_by_key(|r| r.number);
    for round in rounds {
        if let RoundKind::Commit { commit, .. } = &round.kind
            && let Ok(repo) = repository(vcs, round)
        {
            let start = previous_end.clone().or_else(|| {
                (round.number == 1)
                    .then(|| baseline.as_ref().map(ToString::to_string))
                    .flatten()
            });
            if let Some(files) = files_between(&repo, start.as_deref(), commit) {
                round.files = files;
            }
        }
        previous_end = round.kind.history_point().map(str::to_owned);
    }
}

/// The files changed from `start` (none: `commit`'s parent) to `commit` in `repo`, from its cache when it has one;
/// none when either commit isn't in it.
fn files_between(repo: &Vcs, start: Option<&str>, commit: &str) -> Option<Vec<FileChange>> {
    let to = VersionTree::Commit(CommitId::new(ObjectId::parse(commit).ok()?));
    let from = match start {
        Some(start) => ObjectId::parse(start).ok()?,
        None => repo.resolve(&Rev::new(&format!("{commit}^")).ok()?)?,
    };
    let from = VersionTree::Commit(CommitId::new(from));
    let recipe = DiffRecipe::new(&from, &to, &DiffOptions::default());
    let found = match RecipeCache::of(&**repo) {
        Some(cache) => cache.changes(&recipe, &**repo),
        None => changes(&recipe, &**repo),
    }
    .ok()?;
    let mut files: Vec<FileChange> = found.into_iter().filter_map(listed).collect();
    // A submodule walked lists its files; it is an entry of its own too, as the page shows it (when this clone has the
    // commits: the cache alone has the files)
    let folder = repo
        .shown_folder()
        .and_then(|f| ProjectPath::parse(&f).ok());
    let pointers = SubmodulePointers::of(&recipe, &**repo)
        .unwrap_or_else(|_| SubmodulePointers::between(Vec::new(), Vec::new()));
    for pointer in pointers.changed() {
        let path = folder
            .as_ref()
            .map_or_else(|| pointer.path.clone(), |f| f.join(&pointer.path));
        if !files.iter().any(|f| f.path == path.as_str()) {
            files.push(pointer_entry(&path, pointer));
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Some(files)
}

/// A submodule's entry, at `path`, as its pointer changed.
fn pointer_entry(path: &ProjectPath, pointer: &SubmodulePointer) -> FileChange {
    let status = match (&pointer.before, &pointer.after) {
        (None, _) => FileStatus::Added,
        (_, None) => FileStatus::Deleted,
        _ => FileStatus::Modified,
    };
    FileChange {
        path: path.to_string(),
        status,
        binary: false,
    }
}

/// A change as a round lists it; none for one in atm's own task folder.
fn listed(change: RoundChange) -> Option<FileChange> {
    let ours = |path: &ProjectPath| {
        path.as_str()
            .split('/')
            .next()
            .is_some_and(|first| first == TASK_DIR)
    };
    match change {
        RoundChange::File(file) => {
            let binary = matches!(file.content, FileContent::Binary(_));
            let (path, status) = match file.kind {
                ChangeKind::Added { path } => (path, FileStatus::Added),
                ChangeKind::Deleted { path } => (path, FileStatus::Deleted),
                ChangeKind::Modified { path } => (path, FileStatus::Modified),
                ChangeKind::Renamed { from, to, .. } => (
                    to,
                    FileStatus::Renamed {
                        from: from.to_string(),
                    },
                ),
            };
            (!ours(&path)).then(|| FileChange {
                path: path.to_string(),
                status,
                binary,
            })
        }
        RoundChange::Pointer(pointer) => Some(pointer_entry(&pointer.path, &pointer)),
    }
}

#[cfg(test)]
mod tests;
