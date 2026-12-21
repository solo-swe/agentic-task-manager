//! A project's review store (ADR-013 §5, ATM-929): which one its configuration names ([`ReviewStoreKind`], by its
//! `reviews` key), built by [`open`] once, on the clock of the atm the project runs in.

use std::sync::{Arc, Mutex};

use atm_common::project_config::REVIEWS_KEY;
use atm_common::{Clock, Error, ProjectConfig, Result, TASK_DIR};

use crate::ReviewStore;
use crate::folder::FileStore;

/// The review stores atm knows, by the name a project's configuration gives them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewStoreKind {
    /// The task folder's `reviews/`, committed with the code (`folder`, [`FileStore`]): the default.
    Folder,
}

impl ReviewStoreKind {
    /// Every kind, by name.
    pub const ALL: [Self; 1] = [Self::Folder];

    /// Its name in a configuration.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Folder => "folder",
        }
    }

    /// The kind `config` names (its `reviews` key), the default when it names none.
    ///
    /// # Errors
    /// `Invalid` for a name atm doesn't know, naming those it does.
    pub fn of(config: &ProjectConfig) -> Result<Self> {
        let Some(name) = config.get(REVIEWS_KEY) else {
            return Ok(Self::Folder);
        };
        Self::ALL
            .into_iter()
            .find(|kind| kind.name() == name)
            .ok_or_else(|| {
                let known: Vec<&str> = Self::ALL.iter().map(|k| k.name()).collect();
                Error::Invalid(format!(
                    "the review store {name:?} isn't one atm knows ({})",
                    known.join(", ")
                ))
            })
    }
}

/// The review store `config` names, of the project at its root, stamping by `clock` and asking `git` (the runtime's):
/// shared by everything that reads or writes the project's reviews.
///
/// # Errors
/// A kind atm doesn't know; a configuration that says no root; what the store refuses of its place (the folder store:
/// a symlinked task folder or `reviews/`, I6).
pub fn open(
    config: &ProjectConfig,
    clock: Arc<dyn Clock>,
    git: atm_fs::git::Git,
) -> Result<Arc<Mutex<dyn ReviewStore + Send>>> {
    match ReviewStoreKind::of(config)? {
        ReviewStoreKind::Folder => {
            let root = config.root().ok_or_else(|| {
                Error::Invalid("a review folder's configuration says no root".into())
            })?;
            let store = FileStore::open(&root.join(TASK_DIR))?
                .with_clock(clock)
                .with_git(git);
            Ok(Arc::new(Mutex::new(store)))
        }
    }
}

/// The reviews kept in another working copy of a project, at the top folder `copy`, to read them as that copy has
/// them (ATM-775: a review found in a worktree is that worktree's); nothing is written through it.
///
/// # Errors
/// What the store refuses of its place (a symlinked task folder or `reviews/`, I6).
pub fn in_working_copy(copy: &std::path::Path) -> Result<Box<dyn ReviewStore>> {
    Ok(Box::new(FileStore::open(&copy.join(TASK_DIR))?))
}

#[cfg(test)]
mod tests;
