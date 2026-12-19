//! Range comparison (ADR-018 §4.6, §7.1): which commit of a range's new version is which of its old one, after a
//! rebase, an amend or a reword. atm pairs them itself, by one rule git's and the fake's version control share: a new
//! commit whose patch is an old one's (`git patch-id --stable`: its lines changed and their context, wherever its
//! hunks are) is that commit, the same when its message is too, changed otherwise; of those left, one whose subject is
//! an old one's is that one, changed. The rest are dropped or added. (`git range-diff`'s own pairing weighs how alike
//! patches are against their size, and marks a commit changed when only its hunk header's function moved: too loose
//! to follow a comment by.) Listed in the new range's order, each dropped commit once those before it are listed.

use std::collections::HashMap;

use atm_common::{Error, ObjectId, Result};

use crate::{END_OF_OPTIONS, GitVcs, Rev};

/// The commits after `base` up to `head`, as git's `base..head` names them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitRange {
    pub base: Rev,
    pub head: Rev,
}

/// A commit of the old range, the new one, or both, as the comparison pairs them.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CommitPairing {
    /// The same patch and message in both: the commit rebased as it was.
    Same { old: ObjectId, new: ObjectId },
    /// The same commit, its patch or message changed: amended, reworded, or rebased with conflicts resolved.
    Changed { old: ObjectId, new: ObjectId },
    /// In the old range only.
    Dropped { old: ObjectId },
    /// In the new range only.
    Added { new: ObjectId },
}

/// What tells two commits' patches the same, whatever their hunks' positions: git's patch ID, or the fake's own.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct PatchIdentity(pub(crate) String);

/// A commit of one of the ranges compared, as the rule reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RangeCommit {
    pub(crate) sha: ObjectId,
    pub(crate) message: String,
    /// None for a commit that changes nothing (no patch to be the same as another's).
    pub(crate) identity: Option<PatchIdentity>,
}

impl RangeCommit {
    fn subject(&self) -> &str {
        self.message.lines().next().unwrap_or_default()
    }
}

/// What makes a new commit an old one, tried in this order.
#[derive(Debug, Clone, Copy)]
enum Likeness {
    /// The same patch.
    Patch,
    /// The same subject.
    Subject,
}

impl Likeness {
    fn holds(self, old: &RangeCommit, new: &RangeCommit) -> bool {
        match self {
            Self::Patch => old.identity.is_some() && old.identity == new.identity,
            Self::Subject => old.subject() == new.subject(),
        }
    }
}

/// The commits of `old` and `new`, each oldest first, paired by the module's rule.
pub(crate) fn pair(old: &[RangeCommit], new: &[RangeCommit]) -> Vec<CommitPairing> {
    let mut old_match: Vec<Option<usize>> = vec![None; old.len()];
    let mut new_match: Vec<Option<usize>> = vec![None; new.len()];
    for likeness in [Likeness::Patch, Likeness::Subject] {
        for (j, commit) in new.iter().enumerate() {
            if new_match[j].is_some() {
                continue;
            }
            if let Some(i) =
                (0..old.len()).find(|&i| old_match[i].is_none() && likeness.holds(&old[i], commit))
            {
                old_match[i] = Some(j);
                new_match[j] = Some(i);
            }
        }
    }
    let mut shown = vec![false; old.len()];
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < old.len() || j < new.len() {
        while i < old.len() && shown[i] {
            i += 1;
        }
        if i < old.len() && old_match[i].is_none() {
            out.push(CommitPairing::Dropped {
                old: old[i].sha.clone(),
            });
            i += 1;
            continue;
        }
        while j < new.len() && new_match[j].is_none() {
            out.push(CommitPairing::Added {
                new: new[j].sha.clone(),
            });
            j += 1;
        }
        if let Some(k) = new_match.get(j).copied().flatten() {
            shown[k] = true;
            let (before, after) = (&old[k], &new[j]);
            let (old, new) = (before.sha.clone(), after.sha.clone());
            out.push(
                if before.identity == after.identity && before.message == after.message {
                    CommitPairing::Same { old, new }
                } else {
                    CommitPairing::Changed { old, new }
                },
            );
            j += 1;
        }
    }
    out
}

impl GitVcs {
    /// The commits of `old` and `new` paired (the module's rule).
    ///
    /// # Errors
    /// An end isn't a commit, or git fails.
    pub fn compare_ranges(
        &self,
        old: &CommitRange,
        new: &CommitRange,
    ) -> Result<Vec<CommitPairing>> {
        let old = self.range_commits(old)?;
        let new = self.range_commits(new)?;
        Ok(pair(&old, &new))
    }

    /// The commits of `range`, oldest first, each with its message and its patch ID.
    fn range_commits(&self, range: &CommitRange) -> Result<Vec<RangeCommit>> {
        let listed = self.commits_between(&range.base, &range.head)?;
        let mut identities = self.patch_ids(range)?;
        Ok(listed
            .into_iter()
            .map(|(sha, message)| RangeCommit {
                identity: identities.remove(&sha),
                sha,
                message,
            })
            .collect())
    }

    /// Each commit of `range`'s patch ID, `git log -p` fed to `git patch-id --stable`; a commit that changes nothing
    /// has none.
    fn patch_ids(&self, range: &CommitRange) -> Result<HashMap<ObjectId, PatchIdentity>> {
        let spec = format!("{}..{}", range.base, range.head);
        let patches = self.git_with(
            &[
                "-c",
                "core.quotepath=off",
                "log",
                "--no-merges",
                "--no-color",
                "--no-ext-diff",
                "-p",
                "--format=commit %H",
                END_OF_OPTIONS,
                &spec,
            ],
            &[],
            None,
        )?;
        let ids = self.git_with(&["patch-id", "--stable"], &[], Some(patches.as_bytes()))?;
        ids.lines()
            .filter(|line| !line.is_empty())
            .map(|line| {
                let refuse =
                    || Error::failed(format!("git patch-id's output isn't as expected: {line}"));
                let (id, sha) = line.split_once(' ').ok_or_else(refuse)?;
                let sha = ObjectId::parse(sha).map_err(|_| refuse())?;
                Ok((sha, PatchIdentity(id.to_owned())))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
