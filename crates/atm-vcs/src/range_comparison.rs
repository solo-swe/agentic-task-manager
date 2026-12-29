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

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct PatchIdentity(pub(crate) String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RangeCommit {
    pub(crate) sha: ObjectId,
    pub(crate) message: String,
    pub(crate) identity: Option<PatchIdentity>,
}

impl RangeCommit {
    fn subject(&self) -> &str {
        self.message.lines().next().unwrap_or_default()
    }
}

#[derive(Debug, Clone, Copy)]
enum Likeness {
    Patch,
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
