//! Branches a task is worked on, and merging them back (ADR-018 §5.2): a worktree switched to a task's branch, and a
//! merge tried and committed with no worktree (in git, `merge-tree` and `commit-tree`), so a branch checked out
//! nowhere is merged without touching a working copy.

use atm_common::{BranchName, Error, ObjectId, ProjectPath, Result};

use crate::{GitVcs, Rev};

/// What merging a task's branch into the shared branch would give.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeTrial {
    /// The shared branch holds every commit of the task's branch already: nothing to merge.
    Contained,
    /// The branches merge with no conflict, to this tree.
    Clean { tree: ObjectId },
    /// The branches conflict in these files.
    Conflicted { paths: Vec<ProjectPath> },
}

/// What `git merge-tree` answers when the branches conflict (a clean merge is 0; anything else, its failure).
const CONFLICTED: i32 = 1;

impl GitVcs {
    /// Checks out `branch` in the working copy, made first from `from`'s tip when given. Git carries changes not
    /// committed along, and refuses when one would be overwritten.
    ///
    /// # Errors
    /// Git's: `branch` made already (with `from`), or not a branch (without), or a change in the way.
    pub fn switch_branch(&self, branch: &BranchName, from: Option<&BranchName>) -> Result<()> {
        let start = from.map(Rev::branch);
        let mut args = vec!["switch", "--quiet", "--no-guess"];
        match &start {
            Some(start) => args.extend(["--create", branch.as_str(), start.as_str()]),
            None => args.push(branch.as_str()),
        }
        self.step(&args, false).map(|_| ())
    }

    /// Where `one` and `other` meet: their best common ancestor, or none (unrelated histories, or either not a
    /// commit here).
    #[must_use]
    pub fn merge_base(&self, one: &Rev, other: &Rev) -> Option<ObjectId> {
        self.ask_object(&[
            "merge-base",
            "--end-of-options",
            one.as_str(),
            other.as_str(),
        ])
    }

    /// What merging `from` into `into` would give, worked out with no worktree (git 2.38 or later).
    ///
    /// # Errors
    /// `NotFound` when either isn't a branch here; git's, for anything else (an older git among them).
    pub fn merge_trial(&self, into: &BranchName, from: &BranchName) -> Result<MergeTrial> {
        let (ours, theirs) = (Rev::branch(into), Rev::branch(from));
        for (branch, rev) in [(into, &ours), (from, &theirs)] {
            if self.resolve(rev).is_none() {
                return Err(Error::NotFound(format!("{branch} isn't a branch here")));
            }
        }
        if self.is_ancestor(&theirs, &ours)? {
            return Ok(MergeTrial::Contained);
        }
        let args = [
            "merge-tree",
            "--write-tree",
            "--name-only",
            "--no-messages",
            "-z",
            ours.as_str(),
            theirs.as_str(),
        ];
        let answer = self
            .run(&args)
            .ok_or_else(|| Error::failed("git isn't available"))?;
        let conflicted = match answer.code {
            Some(0) => false,
            Some(CONFLICTED) => true,
            _ => return Err(crate::git::failure(&args, &answer)),
        };
        let text = String::from_utf8_lossy(&answer.stdout);
        let mut fields = text.split('\0');
        let tree = fields
            .next()
            .and_then(|tree| ObjectId::parse(tree.trim()).ok())
            .ok_or_else(|| Error::failed("git merge-tree answered with no tree"))?;
        if !conflicted {
            return Ok(MergeTrial::Clean { tree });
        }
        let mut paths: Vec<ProjectPath> = Vec::new();
        for field in fields.take_while(|field| !field.is_empty()) {
            let path = ProjectPath::parse(field)?;
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
        Ok(MergeTrial::Conflicted { paths })
    }

    /// Commits the merge of `from` into `into` as `tree` (a clean [`MergeTrial`]'s), with `message`, and moves `into`
    /// to it with no worktree: the shared branch takes an approved task's branch. Its ID.
    ///
    /// # Errors
    /// `NotFound` when either isn't a branch here; `Conflict` when `into` moved meanwhile (nothing changed then);
    /// git's.
    pub fn land_merge(
        &self,
        into: &BranchName,
        from: &BranchName,
        tree: &ObjectId,
        message: &str,
    ) -> Result<ObjectId> {
        let tip = |branch: &BranchName| {
            self.resolve(&Rev::branch(branch))
                .ok_or_else(|| Error::NotFound(format!("{branch} isn't a branch here")))
        };
        let (ours, theirs) = (tip(into)?, tip(from)?);
        let merge = self.step(
            &[
                "commit-tree",
                tree.as_str(),
                "-p",
                ours.as_str(),
                "-p",
                theirs.as_str(),
                "-m",
                message,
            ],
            false,
        )?;
        let merge = ObjectId::parse(&merge)?;
        let target = Rev::branch(into);
        let reason = format!("atm: merge {from}");
        self.step(
            &[
                "update-ref",
                "-m",
                &reason,
                target.as_str(),
                merge.as_str(),
                ours.as_str(),
            ],
            false,
        )
        .map_err(|e| Error::Conflict(format!("{into} moved while {from} was merged: {e}")))?;
        Ok(merge)
    }
}

#[cfg(test)]
mod tests;
