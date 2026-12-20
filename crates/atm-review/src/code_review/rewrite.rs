//! Rewritten history (ADR-018 §4.6, C10): which old commits a rebase, an amend or a squash made into which new ones,
//! and how each old commit's lines moved into its new one. A [`Rewrite`] is recorded once and applied to the
//! [`CommitOwners`] and to every line anchor on an old commit, so each review, and each later view, follows the same
//! answer. A layer with no I/O: it reads version control only through the [`VersionControl`] it is given.
//!
//! A line no pair maps (its commit dropped, or the line changed by the rewrite) keeps its old anchor: [`place`] then
//! finds its commit off the branch and shows it `Lost`, with its snippet, never dropped.
//!
//! [`place`]: super::place

use std::collections::BTreeMap;

use atm_common::{Error, ProjectPath, Result, TaskKey};
use atm_vcs::{
    ChangeKind, CommitPairing, CommitRange, ContextLines, DiffOptions, FileChange, FileContent,
    HunkSide, LineNumber, LineOrigin, VersionControl,
};
use serde::{Deserialize, Serialize};

use super::{CommitId, CommitOwners};

/// The commits after `base` up to `head`: one side of a rewrite atm found by comparing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitSpan {
    pub base: CommitId,
    pub head: CommitId,
}

impl CommitSpan {
    fn range(&self) -> CommitRange {
        CommitRange {
            base: self.base.rev(),
            head: self.head.rev(),
        }
    }
}

/// What rewrote history, as the VCS's rewrite hook says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryEdit {
    Amend,
    Rebase,
}

/// Where a rewrite's pairs came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "source")]
pub enum RewriteSource {
    /// The VCS said so as it rewrote (its rewrite hook): its own old → new pairs.
    Hook { edit: HistoryEdit },
    /// atm found it afterwards, a round's head off the branch: `old`'s commits paired with `new`'s by [`rewrite_map`].
    Comparison { old: CommitSpan, new: CommitSpan },
}

/// An old commit and a new one, as the rewrite hook reports each commit it rewrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewrittenCommit {
    pub old: CommitId,
    pub new: CommitId,
}

/// One part of a file a rewrite changed between an old commit and its new one: its lines there and here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MovedHunk {
    pub old: HunkSide,
    pub new: HunkSide,
}

/// What became of a file of the old commit in the new one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "fate")]
pub enum FileMoves {
    /// Not in the new commit, or binary (no line of it to follow).
    Gone,
    /// At `to` in the new commit, changed by `hunks` (none: only renamed), in order.
    Moved {
        to: ProjectPath,
        hunks: Vec<MovedHunk>,
    },
}

/// How each line of an old commit's files is placed in its new commit: through the diff between the two. A file the
/// diff doesn't list is the same in both, every line where it was.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LineMoves(BTreeMap<ProjectPath, FileMoves>);

impl LineMoves {
    /// The moves the diff from an old commit to its new one, with no context lines, says: each file it changed.
    #[must_use]
    pub fn between(changes: &[FileChange]) -> Self {
        let mut moves = BTreeMap::new();
        for change in changes {
            let Some(old) = change.kind.path_before() else {
                // Added by the rewrite: no line of the old commit is in it
                continue;
            };
            let fate = match (&change.kind, &change.content) {
                (ChangeKind::Deleted { .. }, _) | (_, FileContent::Binary(_)) => FileMoves::Gone,
                (kind, FileContent::Text(hunks)) => FileMoves::Moved {
                    to: kind.path_after().unwrap_or(old).clone(),
                    hunks: hunks
                        .iter()
                        .map(|h| MovedHunk {
                            old: h.old,
                            new: h.new,
                        })
                        .collect(),
                },
            };
            moves.insert(old.clone(), fate);
        }
        Self(moves)
    }

    /// Where line `line` of `path` in the old commit is in the new one: none when the rewrite changed or removed it.
    #[must_use]
    pub fn place(&self, path: &ProjectPath, line: LineNumber) -> Option<(ProjectPath, LineNumber)> {
        let Some(fate) = self.0.get(path) else {
            return Some((path.clone(), line));
        };
        let FileMoves::Moved { to, hunks } = fate else {
            return None;
        };
        let mut shift = 0_i64;
        for hunk in hunks {
            let (start, removed) = (hunk.old.start.0, hunk.old.count.0);
            let added = i64::from(hunk.new.count.0);
            if removed == 0 {
                // Lines put after `start`: those below it move down
                if line.0 <= start {
                    break;
                }
                shift += added;
            } else {
                if line.0 < start {
                    break;
                }
                if line.0 < start + removed {
                    return None;
                }
                shift += added - i64::from(removed);
            }
        }
        let moved = u32::try_from(i64::from(line.0) + shift).ok()?;
        Some((to.clone(), LineNumber(moved)))
    }
}

/// An old commit, and what it became: one new commit (rebased, amended), the same new commit as other old ones
/// (squashed into it), or none (dropped, or nothing matched it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitPair {
    pub old: CommitId,
    pub new: Option<CommitId>,
    /// How the old commit's lines moved into the new one: none for a commit that maps to nothing.
    pub line_moves: LineMoves,
}

/// The name a rewrite is recorded by: its old head and new head, so recording it twice keeps one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RewriteId(String);

impl RewriteId {
    /// Its text: a file's name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One history rewrite (a rebase, an amend, a squash), as atm learned it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rewrite {
    #[serde(flatten)]
    pub source: RewriteSource,
    /// Each old commit, in the order the rewrite lists them.
    pub pairs: Vec<CommitPair>,
}

impl Rewrite {
    /// The rewrite the VCS's hook reported: its pairs as given (a squash shows as old commits with the same new one),
    /// each with how its lines moved.
    ///
    /// # Errors
    /// No pair (the hook rewrote nothing), or version control's, when it can't diff a pair's two commits.
    pub fn from_hook(
        edit: HistoryEdit,
        rewritten: &[RewrittenCommit],
        vcs: &dyn VersionControl,
    ) -> Result<Self> {
        if rewritten.is_empty() {
            return Err(Error::Invalid(
                "the rewrite hook named no commit it rewrote".to_owned(),
            ));
        }
        let pairs = rewritten
            .iter()
            .map(|r| paired(r.old.clone(), r.new.clone(), vcs))
            .collect::<Result<_>>()?;
        Ok(Self {
            source: RewriteSource::Hook { edit },
            pairs,
        })
    }

    /// The name it is recorded by: the old head and the new head (the hook's last pair's), `<old>-<new>`.
    #[must_use]
    pub fn id(&self) -> RewriteId {
        let (old, new) = match &self.source {
            RewriteSource::Comparison { old, new } => (old.head.to_string(), new.head.to_string()),
            RewriteSource::Hook { .. } => {
                let last = self.pairs.last();
                let old = last.map(|p| p.old.to_string()).unwrap_or_default();
                let new = last
                    .and_then(|p| p.new.as_ref())
                    .map(ToString::to_string)
                    .unwrap_or_default();
                (old, new)
            }
        };
        RewriteId(format!("{old}-{new}"))
    }

    /// The owners moved through the pairs: each new commit is the task's its old commit was recorded as (an old
    /// commit no task recorded leaves its new one to its message, C14). A new commit several old ones of different
    /// tasks were squashed into keeps the first one's, as the pairs list them, or the task it was recorded as already.
    pub fn apply_to_owners(&self, owners: &mut CommitOwners) {
        for pair in &self.pairs {
            if let (Some(new), Some(task)) = (&pair.new, owners.recorded(&pair.old).cloned())
                && owners.recorded(new).is_none()
            {
                owners.record(new.clone(), task);
            }
        }
    }

    /// Where a line anchored on an old commit is in its new one: none when its commit wasn't rewritten here, maps to
    /// nothing, or the rewrite changed the line. A line it gives none for keeps its anchor.
    #[must_use]
    pub fn moved(&self, anchor: &LineOrigin) -> Option<LineOrigin> {
        let pair = self
            .pairs
            .iter()
            .find(|p| *p.old.object() == anchor.commit)?;
        let new = pair.new.as_ref()?;
        let (path, line) = pair.line_moves.place(&anchor.path, anchor.line)?;
        Some(LineOrigin {
            commit: new.object().clone(),
            path,
            line,
        })
    }
}

/// A rewrite atm found afterwards (C10): `old`'s commits paired with `new`'s, from the strongest source available.
/// First the range comparison, by patch identity, then by subject; then an old commit it left unpaired goes to the
/// newest commit of `new` whose task is its own (a squash), by the record, else its message's key; what is left maps
/// to nothing, its chains `Lost`.
///
/// # Errors
/// Version control's, when it can't list or compare the ranges or diff a pair.
pub fn rewrite_map(
    old: &CommitSpan,
    new: &CommitSpan,
    vcs: &dyn VersionControl,
    owners: &CommitOwners,
) -> Result<Rewrite> {
    let new_commits: Vec<CommitId> = vcs
        .commits_between(&new.base.rev(), &new.head.rev())?
        .into_iter()
        .map(|(sha, _)| CommitId::new(sha))
        .collect();
    let mut pairs = Vec::new();
    for pairing in vcs.compare_ranges(&old.range(), &new.range())? {
        match pairing {
            // In both ranges (below an amended commit, or already on the target): not rewritten
            CommitPairing::Same { old, new } if old == new => {}
            CommitPairing::Same { old, new } | CommitPairing::Changed { old, new } => {
                pairs.push(paired(CommitId::new(old), CommitId::new(new), vcs)?);
            }
            CommitPairing::Dropped { old } => {
                let old = CommitId::new(old);
                let task = owners.task_of(&old, vcs);
                let to = task.and_then(|task| newest_of(&task, &new_commits, vcs, owners));
                pairs.push(match to {
                    Some(to) => paired(old, to, vcs)?,
                    None => CommitPair {
                        old,
                        new: None,
                        line_moves: LineMoves::default(),
                    },
                });
            }
            CommitPairing::Added { .. } => {}
        }
    }
    Ok(Rewrite {
        source: RewriteSource::Comparison {
            old: old.clone(),
            new: new.clone(),
        },
        pairs,
    })
}

/// The newest of `commits` (oldest first) that is `task`'s.
fn newest_of(
    task: &TaskKey,
    commits: &[CommitId],
    vcs: &dyn VersionControl,
    owners: &CommitOwners,
) -> Option<CommitId> {
    commits
        .iter()
        .rev()
        .find(|c| owners.task_of(c, vcs).as_ref() == Some(task))
        .cloned()
}

/// `old` paired with `new`, with how its lines moved: the diff between them with no context, renames followed.
fn paired(old: CommitId, new: CommitId, vcs: &dyn VersionControl) -> Result<CommitPair> {
    let options = DiffOptions {
        context: ContextLines(0),
        ..DiffOptions::default()
    };
    let changes = vcs.file_changes(&old.rev(), &new.rev(), &options)?;
    Ok(CommitPair {
        old,
        new: Some(new),
        line_moves: LineMoves::between(&changes),
    })
}

#[cfg(test)]
mod tests;
