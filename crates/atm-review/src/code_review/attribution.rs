//! Whose each changed line of a recipe is (ADR-018 §4.3): a line it adds is its blame origin's commit's task's, a line
//! older than the recipe's start the baseline's; a line it deletes is the task's whose commit deleted it (C5); a
//! submodule's pointer moved, that this clone can't walk, is the task's whose commit last moved it in the range (§4.2).
//! A commit's task is what atm recorded ([`CommitOwners`]), else the task key its message names (C14), else unknown.

use std::collections::{BTreeSet, HashMap};

use atm_common::{Result, TaskKey};
use atm_vcs::{ChangeKind, FileContent, LineKind, LineNumber, LineOrigin, Rev, VersionControl};
use serde::{Deserialize, Serialize};

use super::changes::{ChangeSource, walk};
use super::{CommitId, DiffRecipe, RoundChange, SubmodulePointer, VersionTree};

/// The commit → task record (§3): the commits `atm vcs commit` recorded on each task, moved by a rewrite.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommitOwners(HashMap<CommitId, TaskKey>);

impl CommitOwners {
    /// `commit` recorded as `task`'s.
    pub fn record(&mut self, commit: CommitId, task: TaskKey) {
        self.0.insert(commit, task);
    }

    /// The task `commit` was recorded as, if any (not its message's key).
    #[must_use]
    pub fn recorded(&self, commit: &CommitId) -> Option<&TaskKey> {
        self.0.get(commit)
    }

    /// The task `commit` is `vcs`'s: the one recorded, else the key its message's subject names as its scope
    /// (`feat(ATM-1071): …`, as every `atm vcs commit` writes); none when neither says.
    #[must_use]
    pub fn task_of(&self, commit: &CommitId, vcs: &dyn VersionControl) -> Option<TaskKey> {
        if let Some(task) = self.0.get(commit) {
            return Some(task.clone());
        }
        let message = vcs.message(&commit.rev()).ok()?;
        let subject = message.lines().next()?;
        let scope = subject.split_once('(')?.1.split_once("):")?.0;
        TaskKey::parse(scope).ok()
    }

    /// `changes`, attributed by commits' messages alone (as the cache keeps them: a recipe's commits never change,
    /// the record does), given the record's tasks: each changed line whose commit it records is that task's.
    /// A baseline line stays the baseline's, and a pointer's move is left as it is (the cache keeps none).
    pub fn apply(&self, changes: &mut [ChangeOwners]) {
        let recorded = |commit: &atm_common::ObjectId| self.0.get(&CommitId::new(commit.clone()));
        for change in changes {
            let ChangeOwners::File(file) = change else {
                continue;
            };
            for line in &mut file.lines {
                if line.owner != Owner::Baseline
                    && let Some(task) = recorded(&line.origin.commit)
                {
                    line.owner = Owner::Task(task.clone());
                }
            }
            for line in &mut file.deleted {
                let commit = line
                    .deleted_by
                    .as_ref()
                    .map_or(&line.last.commit, |by| by.object());
                if let Some(task) = recorded(commit) {
                    line.owner = Owner::Task(task.clone());
                }
            }
        }
    }

    pub(super) fn owner(&self, commit: &CommitId, vcs: &dyn VersionControl) -> Owner {
        self.task_of(commit, vcs)
            .map_or_else(|| Owner::Unknown(commit.clone()), Owner::Task)
    }
}

/// Whose a line, or a pointer's move, is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub enum Owner {
    /// Older than the recipe's start: the baseline's.
    Baseline,
    Task(TaskKey),
    /// A commit no task is known for (C14).
    Unknown(CommitId),
}

/// A line the recipe adds, at its end: where it came from and whose it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineOwner {
    pub line: LineNumber,
    /// Its blame origin; for a baseline line, where it is at the recipe's end.
    pub origin: LineOrigin,
    pub owner: Owner,
}

/// A line the recipe deletes, at its start: the last commit that had it and whose its deletion is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeletedLine {
    pub line: LineNumber,
    pub last: LineOrigin,
    /// The commit that deleted it; none when it lasts to the recipe's end at another path (a rename's).
    pub deleted_by: Option<CommitId>,
    /// The deleting commit's task's; the last commit's when none deleted it.
    pub owner: Owner,
}

/// A file the recipe changes, and whose each of its changed lines is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileOwners {
    pub change: ChangeKind,
    pub lines: Vec<LineOwner>,
    pub deleted: Vec<DeletedLine>,
}

/// A submodule this clone can't walk, its pointer moved, and whose the move is: the last commit in the range that moved
/// it; none when no commit of the range did (the range's ends aren't one history).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PointerOwner {
    pub pointer: SubmodulePointer,
    pub owner: Option<Owner>,
}

/// Whose each change of a recipe is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChangeOwners {
    File(FileOwners),
    Pointer(PointerOwner),
}

/// Whose each changed line of `recipe` is, in [`super::changes`]' order: each file's lines blamed in the version
/// control it was found in (a submodule's own, between the commits it pointed to).
///
/// # Errors
/// Version control's, when it can't diff or blame an end it should hold.
pub fn attribute(
    recipe: &DiffRecipe,
    vcs: &dyn VersionControl,
    owners: &CommitOwners,
) -> Result<Vec<ChangeOwners>> {
    let mut out = Vec::new();
    walk(
        vcs,
        (Some(&recipe.from), Some(&recipe.to)),
        recipe.options,
        &mut |source, change| {
            out.push(match change {
                RoundChange::File(file) => ChangeOwners::File(file_owners(source, file, owners)?),
                RoundChange::Pointer(pointer) => {
                    ChangeOwners::Pointer(pointer_owner(source, pointer, owners)?)
                }
            });
            Ok(())
        },
    )?;
    Ok(out)
}

/// The lines a file's hunks add (their numbers at its end) and delete (at its start).
fn changed_lines(content: &FileContent) -> (BTreeSet<LineNumber>, BTreeSet<LineNumber>) {
    let (mut added, mut removed) = (BTreeSet::new(), BTreeSet::new());
    if let FileContent::Text(hunks) = content {
        for hunk in hunks {
            let (mut old, mut new) = (hunk.old.start.0, hunk.new.start.0);
            for line in &hunk.lines {
                match line.kind {
                    LineKind::Kept => {
                        old += 1;
                        new += 1;
                    }
                    LineKind::Removed => {
                        removed.insert(LineNumber(old));
                        old += 1;
                    }
                    LineKind::Added => {
                        added.insert(LineNumber(new));
                        new += 1;
                    }
                }
            }
        }
    }
    (added, removed)
}

fn file_owners(
    source: &ChangeSource,
    file: atm_vcs::FileChange,
    owners: &CommitOwners,
) -> Result<FileOwners> {
    let vcs = source.vcs;
    let (added, removed) = changed_lines(&file.content);
    // Lines are blamed between commits: a version that named no commit (an old review's stored change) has no history,
    // so its file's lines are nobody's
    let before = match source.before.map(VersionTree::commit) {
        Some(None) => return Ok(unattributed(file)),
        Some(Some(commit)) => Some(commit),
        None => None,
    };
    let after = match source.after.map(VersionTree::commit) {
        Some(None) => return Ok(unattributed(file)),
        Some(Some(commit)) => Some(commit),
        None => None,
    };
    // A side that isn't there (the file added, or deleted, or the submodule's end the empty tree) has no lines
    let mut lines = Vec::new();
    if let (Some(path), Some(to)) = (file.kind.path_after(), after)
        && !added.is_empty()
    {
        // A submodule added has no start to blame from: every line is its end's, which its pointer's move brought
        let from = before.unwrap_or(to);
        for blamed in vcs.blame(&from.rev(), &to.rev(), path)? {
            if !added.contains(&blamed.line) {
                continue;
            }
            let (origin, owner) = match blamed.origin {
                Some(origin) => {
                    let owner = owners.owner(&CommitId::new(origin.commit.clone()), vcs);
                    (origin, owner)
                }
                None => (
                    LineOrigin {
                        commit: to.object().clone(),
                        path: path.clone(),
                        line: blamed.line,
                    },
                    if before.is_some() {
                        Owner::Baseline
                    } else {
                        owners.owner(to, vcs)
                    },
                ),
            };
            lines.push(LineOwner {
                line: blamed.line,
                origin,
                owner,
            });
        }
    }
    let mut deleted = Vec::new();
    if let (Some(path), Some(from), Some(to)) = (file.kind.path_before(), before, after)
        && !removed.is_empty()
    {
        for line in vcs.blame_reverse(&from.rev(), &to.rev(), path)? {
            if !removed.contains(&line.line) {
                continue;
            }
            let deleted_by = line.deleted_by.map(CommitId::new);
            let last = CommitId::new(line.last.commit.clone());
            let owner = owners.owner(deleted_by.as_ref().unwrap_or(&last), vcs);
            deleted.push(DeletedLine {
                line: line.line,
                last: line.last,
                deleted_by,
                owner,
            });
        }
    }
    Ok(FileOwners {
        change: file.kind,
        lines,
        deleted,
    })
}

/// A file's change with no line attributed: one end has no history to blame.
fn unattributed(file: atm_vcs::FileChange) -> FileOwners {
    FileOwners {
        change: file.kind,
        lines: Vec::new(),
        deleted: Vec::new(),
    }
}

/// Whose a pointer's move is: the newest commit of the range whose tree moved the submodule's path.
fn pointer_owner(
    source: &ChangeSource,
    pointer: SubmodulePointer,
    owners: &CommitOwners,
) -> Result<PointerOwner> {
    let vcs = source.vcs;
    let (Some(from), Some(to)) = (
        source.before.and_then(VersionTree::commit),
        source.after.and_then(VersionTree::commit),
    ) else {
        return Ok(PointerOwner {
            pointer,
            owner: None,
        });
    };
    // The pointer's path in `vcs`, which shows it from the project's root
    let inside = vcs
        .shown_folder()
        .and_then(|folder| {
            pointer
                .path
                .as_str()
                .strip_prefix(&format!("{folder}/"))
                .map(str::to_owned)
        })
        .unwrap_or_else(|| pointer.path.as_str().to_owned());
    let target_at = |commit: &Rev| -> Result<Option<atm_common::ObjectId>> {
        Ok(vcs
            .submodules_at(commit)?
            .into_iter()
            .find(|link| link.path.as_str() == inside)
            .map(|link| link.commit))
    };
    let commits = vcs.commits_between(&from.rev(), &to.rev())?;
    let mut before = target_at(&from.rev())?;
    let mut mover = None;
    for (commit, _) in commits {
        let now = target_at(&Rev::of(&commit))?;
        if now != before {
            mover = Some(CommitId::new(commit));
        }
        before = now;
    }
    Ok(PointerOwner {
        owner: mover.map(|commit| owners.owner(&commit, vcs)),
        pointer,
    })
}

#[cfg(test)]
mod tests;
