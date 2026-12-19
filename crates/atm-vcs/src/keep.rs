//! Keeps (ADR-018 §7, C13): a commit kept under a name of atm's, outside the branches, so deleting a branch or
//! rewriting it doesn't drop the commit, and CI and branch rules ignore it. A review's round keeps its commit so. In
//! git, a ref under `refs/atm/`, which every worktree of the clone shares.

use atm_common::{Error, ObjectId, Result};

use crate::{GitVcs, Rev};

/// A keep's name: its parts, each letters, digits, `-` and `_`, not starting with `-` (`rounds`, `CR-12`, `3`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeepName(Vec<String>);

impl KeepName {
    /// The name made of `parts`; none for no parts, or a part that is empty or has anything else.
    #[must_use]
    pub fn new(parts: &[&str]) -> Option<Self> {
        let fits = |part: &&str| {
            !part.is_empty()
                && !part.starts_with('-')
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        };
        (!parts.is_empty() && parts.iter().all(fits))
            .then(|| Self(parts.iter().map(|&part| part.to_owned()).collect()))
    }

    /// Its ref in git.
    #[must_use]
    pub fn git_ref(&self) -> String {
        format!("refs/atm/{}", self.0.join("/"))
    }
}

impl GitVcs {
    /// Keeps `commit` under `name`, and gives its ID; keeping it again is nothing. A name keeps one commit for good.
    ///
    /// # Errors
    /// `NotFound` when `commit` isn't a commit this clone has; `Conflict` when `name` keeps another commit; git's.
    pub fn keep(&self, name: &KeepName, commit: &Rev) -> Result<ObjectId> {
        let sha = self
            .resolve(commit)
            .ok_or_else(|| Error::NotFound(format!("{commit} isn't a commit this clone has")))?;
        match self.kept(name) {
            Some(kept) if kept == sha => return Ok(sha),
            Some(kept) => {
                return Err(Error::Conflict(format!(
                    "{} keeps {kept}, not {sha}",
                    name.git_ref()
                )));
            }
            None => {}
        }
        // The empty old value: git refuses when the ref was made meanwhile
        let git_ref = name.git_ref();
        self.step(
            &["update-ref", "--no-deref", &git_ref, sha.as_str(), ""],
            false,
        )?;
        Ok(sha)
    }

    /// The commit `name` keeps, or none.
    #[must_use]
    pub fn kept(&self, name: &KeepName) -> Option<ObjectId> {
        self.resolve(&Rev::new(&name.git_ref()).ok()?)
    }
}

#[cfg(test)]
mod tests;
