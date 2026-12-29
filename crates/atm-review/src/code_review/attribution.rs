use std::collections::{BTreeSet, HashMap};
use std::num::NonZeroUsize;
use std::panic::resume_unwind;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use atm_common::{ProjectPath, Result, TaskKey};
use atm_vcs::{
    ChangeKind, CommitRecord, FileContent, LineKind, LineNumber, LineOrigin, RenameDetection, Rev,
    VersionControl,
};
use serde::{Deserialize, Serialize};

use super::changes::{ChangeSource, walk};
use super::{CommitId, DiffRecipe, RoundChange, SubmodulePointer, VersionTree};

/// The task a commit message's subject names as its scope (`feat(ATM-1071): …`, as every `atm vcs commit` writes);
/// none for a subject without one.
#[must_use]
pub fn subject_task(message: &str) -> Option<TaskKey> {
    let subject = message.lines().next()?;
    let scope = subject.split_once('(')?.1.split_once("):")?.0;
    TaskKey::parse(scope).ok()
}

/// The commit → task record (§3): the commits `atm vcs commit` recorded on each task, moved by a rewrite.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommitOwners(HashMap<CommitId, TaskKey>);

impl CommitOwners {
    /// `commit` recorded as `task`'s.
    pub fn record(&mut self, commit: CommitId, task: TaskKey) {
        self.0.insert(commit, task);
    }

    /// Every task a commit is recorded as.
    pub fn tasks(&self) -> impl Iterator<Item = &TaskKey> {
        self.0.values()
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
        subject_task(&vcs.message(&commit.rev()).ok()?)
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

#[derive(Debug, Clone, PartialEq, Eq)]
struct SoleChange {
    commit: CommitId,
    parent: CommitId,
}

struct RangeHistory<'a> {
    owners: &'a CommitOwners,
    tasks: HashMap<CommitId, Option<TaskKey>>,
    top: Option<BlameEnds<'a>>,
    sole: HashMap<ProjectPath, SoleChange>,
    follows_renames: bool,
}

impl<'a> RangeHistory<'a> {
    fn of(recipe: &'a DiffRecipe, vcs: &dyn VersionControl, owners: &'a CommitOwners) -> Self {
        let (from, to) = (recipe.from.commit(), recipe.to.commit());
        let mut history = Self {
            owners,
            tasks: HashMap::new(),
            top: from.zip(to).map(|_| BlameEnds {
                before: from,
                after: to,
            }),
            sole: HashMap::new(),
            follows_renames: matches!(recipe.options.renames, RenameDetection::Similar(_)),
        };
        let (Some(from), Some(to)) = (from, to) else {
            return history;
        };
        let Ok(records) = vcs.commit_records(&from.rev(), &to.rev()) else {
            return history;
        };
        let mut changers: HashMap<&ProjectPath, Vec<&CommitRecord>> = HashMap::new();
        for record in &records {
            let commit = CommitId::new(record.id.clone());
            let task = owners
                .recorded(&commit)
                .cloned()
                .or_else(|| subject_task(&record.message));
            history.tasks.insert(commit, task);
            for path in &record.paths {
                changers.entry(path).or_default().push(record);
            }
        }
        if vcs.is_ancestor(&from.rev(), &to.rev()).unwrap_or(false) {
            history.sole = changers
                .into_iter()
                .filter_map(|(path, records)| match records.as_slice() {
                    [only] if only.parents.len() == 1 => Some((
                        path.clone(),
                        SoleChange {
                            commit: CommitId::new(only.id.clone()),
                            parent: CommitId::new(only.parents[0].clone()),
                        },
                    )),
                    _ => None,
                })
                .collect();
        }
        history
    }

    fn owner(&mut self, commit: &CommitId, vcs: &dyn VersionControl) -> Owner {
        let owners = self.owners;
        self.tasks
            .entry(commit.clone())
            .or_insert_with(|| owners.task_of(commit, vcs))
            .clone()
            .map_or_else(|| Owner::Unknown(commit.clone()), Owner::Task)
    }

    fn is_top(&self, source: &ChangeSource) -> bool {
        self.top.is_some() && self.top == BlameEnds::of(source)
    }

    fn sole_change(&self, source: &ChangeSource, kind: &ChangeKind) -> Option<SoleChange> {
        if !self.is_top(source) {
            return None;
        }
        let path = match kind {
            ChangeKind::Modified { path } | ChangeKind::Deleted { path } => path,
            ChangeKind::Added { path } if self.follows_renames => path,
            ChangeKind::Added { .. } | ChangeKind::Renamed { .. } => return None,
        };
        self.sole.get(path).cloned()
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
    let mut history = RangeHistory::of(recipe, vcs, owners);
    let mut out = Vec::new();
    let mut blamed_later = Vec::new();
    walk(
        vcs,
        (Some(&recipe.from), Some(&recipe.to)),
        recipe.options,
        &mut |source, change| {
            out.push(match change {
                RoundChange::File(file)
                    if history.is_top(source)
                        && history.sole_change(source, &file.kind).is_none() =>
                {
                    blamed_later.push((out.len(), file));
                    None
                }
                RoundChange::File(file) => {
                    Some(ChangeOwners::File(file_owners(source, file, &mut history)?))
                }
                RoundChange::Pointer(pointer) => Some(ChangeOwners::Pointer(pointer_owner(
                    source,
                    pointer,
                    &mut history,
                )?)),
            });
            Ok(())
        },
    )?;
    if let Some(ends) = history.top {
        let files: Vec<&atm_vcs::FileChange> = blamed_later.iter().map(|(_, file)| file).collect();
        let blames = blame_files(vcs, ends, &files)?;
        for ((at, file), blame) in blamed_later.into_iter().zip(blames) {
            out[at] = Some(ChangeOwners::File(blamed_owners(
                vcs,
                ends,
                file,
                blame,
                &mut history,
            )));
        }
    }
    Ok(out.into_iter().flatten().collect())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BlameEnds<'a> {
    before: Option<&'a CommitId>,
    after: Option<&'a CommitId>,
}

impl<'a> BlameEnds<'a> {
    fn of(source: &ChangeSource<'a>) -> Option<Self> {
        let end = |tree: Option<&'a VersionTree>| match tree.map(VersionTree::commit) {
            Some(None) => None,
            Some(Some(commit)) => Some(Some(commit)),
            None => Some(None),
        };
        Some(Self {
            before: end(source.before)?,
            after: end(source.after)?,
        })
    }
}

struct FileBlame {
    added: Vec<atm_vcs::BlameLine>,
    removed: Vec<atm_vcs::ReverseBlameLine>,
}

const BLAME_WORKERS: usize = 8;

fn blame_files(
    vcs: &dyn VersionControl,
    ends: BlameEnds,
    files: &[&atm_vcs::FileChange],
) -> Result<Vec<FileBlame>> {
    let next = AtomicUsize::new(0);
    let workers = thread::available_parallelism()
        .map_or(1, NonZeroUsize::get)
        .min(BLAME_WORKERS)
        .min(files.len());
    let mut found: Vec<(usize, Result<FileBlame>)> = thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let at = next.fetch_add(1, Ordering::Relaxed);
                        let Some(file) = files.get(at) else {
                            break mine;
                        };
                        mine.push((at, blame_file(vcs, ends, file)));
                    }
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().unwrap_or_else(|panic| resume_unwind(panic)))
            .collect()
    });
    found.sort_by_key(|(at, _)| *at);
    found.into_iter().map(|(_, blame)| blame).collect()
}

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
    owners: &mut RangeHistory,
) -> Result<FileOwners> {
    let vcs = source.vcs;
    if let Some(change) = owners.sole_change(source, &file.kind) {
        let owner = owners.owner(&change.commit, vcs);
        return Ok(sole_owners(file, &change, &owner));
    }
    let Some(ends) = BlameEnds::of(source) else {
        return Ok(unattributed(file));
    };
    let blame = blame_file(vcs, ends, &file)?;
    Ok(blamed_owners(vcs, ends, file, blame, owners))
}

fn blame_file(
    vcs: &dyn VersionControl,
    ends: BlameEnds,
    file: &atm_vcs::FileChange,
) -> Result<FileBlame> {
    let (added, removed) = changed_lines(&file.content);
    let mut blame = FileBlame {
        added: Vec::new(),
        removed: Vec::new(),
    };
    if let (Some(path), Some(to)) = (file.kind.path_after(), ends.after)
        && !added.is_empty()
    {
        let from = ends.before.unwrap_or(to);
        blame.added = vcs
            .blame(&from.rev(), &to.rev(), path)?
            .into_iter()
            .filter(|blamed| added.contains(&blamed.line))
            .collect();
    }
    if let (Some(path), Some(from), Some(to)) = (file.kind.path_before(), ends.before, ends.after)
        && !removed.is_empty()
    {
        blame.removed = vcs
            .blame_reverse(&from.rev(), &to.rev(), path)?
            .into_iter()
            .filter(|line| removed.contains(&line.line))
            .collect();
    }
    Ok(blame)
}

fn blamed_owners(
    vcs: &dyn VersionControl,
    ends: BlameEnds,
    file: atm_vcs::FileChange,
    blame: FileBlame,
    owners: &mut RangeHistory,
) -> FileOwners {
    let mut lines = Vec::new();
    if let (Some(path), Some(to)) = (file.kind.path_after(), ends.after) {
        for blamed in blame.added {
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
                    if ends.before.is_some() {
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
    for line in blame.removed {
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
    FileOwners {
        change: file.kind,
        lines,
        deleted,
    }
}

fn sole_owners(file: atm_vcs::FileChange, change: &SoleChange, owner: &Owner) -> FileOwners {
    let (added, removed) = changed_lines(&file.content);
    let lines = file.kind.path_after().map_or_else(Vec::new, |path| {
        added
            .iter()
            .map(|line| LineOwner {
                line: *line,
                origin: LineOrigin {
                    commit: change.commit.object().clone(),
                    path: path.clone(),
                    line: *line,
                },
                owner: owner.clone(),
            })
            .collect()
    });
    let deleted = file.kind.path_before().map_or_else(Vec::new, |path| {
        removed
            .iter()
            .map(|line| DeletedLine {
                line: *line,
                last: LineOrigin {
                    commit: change.parent.object().clone(),
                    path: path.clone(),
                    line: *line,
                },
                deleted_by: Some(change.commit.clone()),
                owner: owner.clone(),
            })
            .collect()
    });
    FileOwners {
        change: file.kind,
        lines,
        deleted,
    }
}

fn unattributed(file: atm_vcs::FileChange) -> FileOwners {
    FileOwners {
        change: file.kind,
        lines: Vec::new(),
        deleted: Vec::new(),
    }
}

fn pointer_owner(
    source: &ChangeSource,
    pointer: SubmodulePointer,
    owners: &mut RangeHistory,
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
