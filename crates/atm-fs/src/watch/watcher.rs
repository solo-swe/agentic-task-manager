use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use atm_common::subscription::{OnChange, Subscription};
use atm_common::{Error, Result};
use notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{DebounceEventResult, Debouncer, RecommendedCache, new_debouncer};

use super::{PathFilter, SETTLE, listeners::FolderWatcher, listeners::SharedWatch};

/// Watch `folders` (those that are there; not their subfolders), calling `on_change` once each burst of changes in
/// them has settled ([`SETTLE`]), on the watcher's thread.
///
/// # Errors
/// The watcher can't be started, or a folder can't be watched.
pub fn watch(folders: &[PathBuf], on_change: OnChange) -> Result<Subscription> {
    SHARED.listen(folders, RecursiveMode::NonRecursive, None, on_change)
}

/// [`watch`], with the folders' subfolders too: a store whose records are folders of files (the reviews').
///
/// # Errors
/// The watcher can't be started, or a folder can't be watched.
pub fn watch_tree(folders: &[PathBuf], on_change: OnChange) -> Result<Subscription> {
    SHARED.listen(folders, RecursiveMode::Recursive, None, on_change)
}

/// [`watch_tree`], told only of a burst `keep` says counts (given its paths): a working copy, whose `.git/` and ignored
/// files change all the time without changing the work (ATM-607).
///
/// # Errors
/// The watcher can't be started, or a folder can't be watched.
pub fn watch_tree_where(
    folders: &[PathBuf],
    keep: PathFilter,
    on_change: OnChange,
) -> Result<Subscription> {
    SHARED.listen(folders, RecursiveMode::Recursive, Some(keep), on_change)
}

static SHARED: LazyLock<SharedWatch> = LazyLock::new(|| SharedWatch::new(Box::new(started)));

fn failed(e: &notify::Error) -> Error {
    Error::failed(format!("watching for changes: {e}"))
}

fn started() -> Result<Box<dyn FolderWatcher>> {
    let watcher = new_debouncer(SETTLE, None, |result: DebounceEventResult| {
        SHARED.tell(&result);
    })
    .map_err(|e| failed(&e))?;
    Ok(Box::new(watcher))
}

impl FolderWatcher for Debouncer<RecommendedWatcher, RecommendedCache> {
    fn watch(&mut self, folder: &Path, mode: RecursiveMode) -> Result<()> {
        let _ = Debouncer::unwatch(self, folder);
        Debouncer::watch(self, folder, mode).map_err(|e| failed(&e))
    }

    fn unwatch(&mut self, folder: &Path) {
        let _ = Debouncer::unwatch(self, folder);
    }
}
