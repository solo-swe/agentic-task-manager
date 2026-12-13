//! The system's file watcher, debounced: the adapter that starts it (on the coverage allowlist), run by the
//! integration tests on folders of their own. Which burst it tells of is [`super::burst_counts`], unit-tested.

use std::path::PathBuf;

use atm_common::subscription::{OnChange, Subscription};
use atm_common::{Error, Result};
use notify::RecursiveMode;
use notify_debouncer_full::{DebounceEventResult, new_debouncer};

use super::{PathFilter, SETTLE, burst_counts};

/// Watch `folders` (those that are there; not their subfolders), calling `on_change` once each burst of changes in
/// them has settled ([`SETTLE`]), on the watcher's thread.
///
/// # Errors
/// The watcher can't be started, or a folder can't be watched.
pub fn watch(folders: &[PathBuf], on_change: OnChange) -> Result<Subscription> {
    watch_folders(folders, RecursiveMode::NonRecursive, None, on_change)
}

/// [`watch`], with the folders' subfolders too: a store whose records are folders of files (the reviews').
///
/// # Errors
/// The watcher can't be started, or a folder can't be watched.
pub fn watch_tree(folders: &[PathBuf], on_change: OnChange) -> Result<Subscription> {
    watch_folders(folders, RecursiveMode::Recursive, None, on_change)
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
    watch_folders(folders, RecursiveMode::Recursive, Some(keep), on_change)
}

/// Watch the `folders` that are there (`mode`: with their subfolders or not), calling `on_change` for each settled
/// burst that counts (`keep`, when given, saying which paths do).
fn watch_folders(
    folders: &[PathBuf],
    mode: RecursiveMode,
    keep: Option<PathFilter>,
    on_change: OnChange,
) -> Result<Subscription> {
    let failed = |e: notify::Error| Error::failed(format!("watching for changes: {e}"));
    let mut watcher = new_debouncer(SETTLE, None, move |result: DebounceEventResult| {
        if burst_counts(&result, keep.as_ref()) {
            on_change();
        }
    })
    .map_err(failed)?;
    for folder in folders.iter().filter(|f| f.is_dir()) {
        watcher.watch(folder, mode).map_err(failed)?;
    }
    Ok(Subscription::new(watcher))
}
