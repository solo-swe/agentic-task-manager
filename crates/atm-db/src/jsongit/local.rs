use atm_common::{CoordinationRecord, FileStamp, MalformedValue, ProjectConfig, Result, Revision};

use crate::git::Git;

use super::claims::{
    claims_dir, claims_store_path, load_store, read_store, write_record, write_store,
};
use super::files::read_json;
use super::lock::lock;
use super::paths::Paths;
use super::worktrees::worktrees;
use crate::local_record::{LocalChange, LocalRecord};
use crate::subscription::{OnChange, Subscription};
use crate::working::{WorkLocation, WorkingCopy};

/// The local record of the project whose task folder `paths` are.
#[derive(Debug, Clone)]
pub struct JsonGitLocalRecord {
    paths: Paths,
}

impl JsonGitLocalRecord {
    #[must_use]
    pub fn new(paths: Paths) -> Self {
        Self { paths }
    }

    /// The local record of the project `config` says, kept in its clone (the claims store), its working copy running
    /// `git` (the one its factory was registered with: the runtime's).
    ///
    /// # Errors
    /// A configuration that says no root; the task folder's checks and the store's own.
    pub fn open(config: &ProjectConfig, git: &Git) -> Result<Self> {
        Ok(Self::new(super::paths::paths_at(
            &super::root_of(config)?,
            git,
        )?))
    }
}

impl LocalRecord for JsonGitLocalRecord {
    fn read(&self) -> CoordinationRecord {
        read_store(&self.paths)
    }

    fn malformed(&self) -> Vec<MalformedValue> {
        let Some(stored) = read_json(&claims_store_path(&self.paths)) else {
            return Vec::new();
        };
        let read = serde_json::to_value(self.read()).unwrap_or_default();
        super::malformed::of_coordination(&stored, &read)
    }

    fn working_copies(&self) -> Vec<WorkingCopy> {
        worktrees(&self.paths.root)
    }

    fn here(&self) -> WorkLocation {
        WorkLocation {
            worktree: atm_common::WorktreePath::of(&self.paths.root).ok(),
            branch: crate::git::checked_out_branch(&self.paths.root),
        }
    }

    fn revision(&self) -> Option<Revision> {
        FileStamp::of(&claims_store_path(&self.paths)).map(Revision::of_file)
    }

    fn hold(&self) -> Result<LocalChange> {
        let dir = claims_dir(&self.paths);
        let held = if dir == self.paths.dir {
            None
        } else {
            Some(lock(&dir, None)?)
        };
        Ok(LocalChange::new(load_store(&self.paths)?, held))
    }

    fn write(&self, change: LocalChange) -> Result<()> {
        if change.claims_changed() {
            write_store(&self.paths, &change.record)
        } else if change.changed() {
            write_record(&self.paths, &change.record)
        } else {
            Ok(())
        }
    }

    fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        let dir = claims_dir(&self.paths);
        let folders: Vec<std::path::PathBuf> =
            std::iter::once(dir).filter(|d| d.is_dir()).collect();
        crate::subscription::watch(&folders, on_change)
    }
}

#[cfg(test)]
mod tests;
