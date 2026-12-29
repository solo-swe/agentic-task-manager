use std::sync::{Arc, Mutex};

use atm_common::project_config::REVIEWS_KEY;
use atm_common::{Clock, Error, ProjectConfig, Result, TASK_DIR};

use crate::ReviewStore;
use crate::folder::FileStore;

type ReviewStoreOpener = fn(
    &ProjectConfig,
    Arc<dyn Clock>,
    atm_fs::git::Git,
) -> Result<Arc<Mutex<dyn ReviewStore + Send>>>;

/// The key of the review store a project's configuration names none for.
pub const DEFAULT_REVIEW_STORE: &str = "folder";

fn openers() -> [(&'static str, ReviewStoreOpener); 2] {
    [
        (DEFAULT_REVIEW_STORE, open_folder),
        // ast-grep-ignore: sidedb-stays-in-its-module-rust
        (crate::sidedb::KEY, crate::sidedb::open_store),
    ]
}

fn open_folder(
    config: &ProjectConfig,
    clock: Arc<dyn Clock>,
    git: atm_fs::git::Git,
) -> Result<Arc<Mutex<dyn ReviewStore + Send>>> {
    let root = config
        .root()
        .ok_or_else(|| Error::Invalid("a review folder's configuration says no root".into()))?;
    let store = FileStore::open(&root.join(TASK_DIR))?
        .with_clock(clock)
        .with_git(git);
    Ok(Arc::new(Mutex::new(store)))
}

/// The review stores atm knows, by their keys.
#[must_use]
pub fn review_store_keys() -> Vec<&'static str> {
    openers().into_iter().map(|(key, _)| key).collect()
}

/// The key of the review store `config` names (its `reviews`), [`DEFAULT_REVIEW_STORE`] when it names none.
///
/// # Errors
/// `Invalid` for a key atm doesn't know, naming those it does.
pub fn review_store_key(config: &ProjectConfig) -> Result<&'static str> {
    let Some(name) = config.get(REVIEWS_KEY) else {
        return Ok(DEFAULT_REVIEW_STORE);
    };
    review_store_keys()
        .into_iter()
        .find(|key| *key == name)
        .ok_or_else(|| {
            Error::Invalid(format!(
                "the review store {name:?} isn't one atm knows ({})",
                review_store_keys().join(", ")
            ))
        })
}

/// The review store `config` names, of the project at its root, stamping by `clock` and asking `git`.
///
/// # Errors
/// A key atm doesn't know; what the store refuses of its place.
pub fn open(
    config: &ProjectConfig,
    clock: Arc<dyn Clock>,
    git: atm_fs::git::Git,
) -> Result<Arc<Mutex<dyn ReviewStore + Send>>> {
    let key = review_store_key(config)?;
    let (_, opener) = openers()
        .into_iter()
        .find(|(known, _)| *known == key)
        .ok_or_else(|| Error::Invalid(format!("no review store {key:?}")))?;
    opener(config, clock, git)
}

#[cfg(test)]
mod tests;
