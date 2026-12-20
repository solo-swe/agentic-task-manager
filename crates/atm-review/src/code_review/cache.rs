//! The review cache (ADR-018 §7): what the views compute from a recipe, kept in the clone's data folder (in git,
//! `.git/atm/cache/`), which every worktree shares. One file per entry, named by what it holds, the format it is
//! written in and the recipe's key, written whole (to a file of its own, then renamed into place), so a reader never
//! sees half of one. A recipe names two commits, which never change, so an entry never goes stale; deleting the cache
//! costs only time. An entry missing, unreadable or that doesn't parse is computed again and written over, and one
//! that can't be written is only not kept.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use atm_common::Result;
use atm_vcs::VersionControl;
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::{ChangeOwners, CommitOwners, DiffRecipe, RoundChange, attribute, changes};

/// The version of the format entries are written in: a change to what they hold is a new one, so an older atm's
/// entries are never read as this one's.
const FORMAT: u32 = 1;

/// The cache of one clone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecipeCache {
    folder: PathBuf,
}

impl RecipeCache {
    /// The cache of the clone `vcs` is of: `cache/` in its data folder; none when it has none (outside a repository).
    #[must_use]
    pub fn of(vcs: &dyn VersionControl) -> Option<Self> {
        vcs.data_folder().map(|data| Self {
            folder: data.join("cache"),
        })
    }

    /// The changes `recipe` makes ([`changes`]), from the cache, or computed and kept. Kept only when every change
    /// is a file's: a submodule's pointer alone says this clone couldn't walk it, which a fetch changes.
    ///
    /// # Errors
    /// [`changes`]' own, when they are computed.
    pub fn changes(
        &self,
        recipe: &DiffRecipe,
        vcs: &dyn VersionControl,
    ) -> Result<Vec<RoundChange>> {
        let entry = self.entry("changes", recipe);
        if let Some(kept) = read(&entry) {
            return Ok(kept);
        }
        let computed = changes(recipe, vcs)?;
        if computed
            .iter()
            .all(|change| matches!(change, RoundChange::File(_)))
        {
            // A cache that can't be written costs only time
            let _ = self.write(&entry, &computed);
        }
        Ok(computed)
    }

    /// Whose each changed line of `recipe` is ([`attribute`]), `owners`' record applied: the attribution by
    /// commits' messages from the cache, or computed and kept, then the record's tasks ([`CommitOwners::apply`]),
    /// which change as tasks commit. Kept only when every change is a file's, as [`Self::changes`].
    ///
    /// # Errors
    /// [`attribute`]'s own, when it is computed.
    pub fn owners(
        &self,
        recipe: &DiffRecipe,
        vcs: &dyn VersionControl,
        owners: &CommitOwners,
    ) -> Result<Vec<ChangeOwners>> {
        let entry = self.entry("owners", recipe);
        let kept: Option<Vec<ChangeOwners>> = read(&entry);
        let mut found = if let Some(kept) = kept {
            kept
        } else {
            let computed = attribute(recipe, vcs, &CommitOwners::default())?;
            if computed
                .iter()
                .all(|change| matches!(change, ChangeOwners::File(_)))
            {
                let _ = self.write(&entry, &computed);
            }
            computed
        };
        owners.apply(&mut found);
        Ok(found)
    }

    /// The file of the entry `what` of `recipe`.
    fn entry(&self, what: &str, recipe: &DiffRecipe) -> PathBuf {
        self.folder
            .join(format!("{what}-f{FORMAT}-{}.json", recipe.key()))
    }

    /// `value` written to `entry` whole: to a file of its own beside it, then renamed into place; that file removed
    /// when the rename fails.
    fn write(&self, entry: &Path, value: &impl Serialize) -> std::io::Result<()> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        fs::create_dir_all(&self.folder)?;
        let bytes = serde_json::to_vec(value)?;
        let count = NEXT.fetch_add(1, Ordering::Relaxed);
        let aside = self
            .folder
            .join(format!(".writing-{}-{count}", std::process::id()));
        fs::write(&aside, bytes)?;
        fs::rename(&aside, entry).inspect_err(|_| {
            let _ = fs::remove_file(&aside);
        })
    }
}

/// The entry at `entry`; none when it is missing, can't be read or doesn't parse.
fn read<T: DeserializeOwned>(entry: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(entry).ok()?).ok()
}

#[cfg(test)]
mod tests;
