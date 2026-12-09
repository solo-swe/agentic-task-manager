//! Watching folders for changes, for the stores that keep their data in files (the task store's, ATM-555; the review
//! store's, ATM-563).

use std::path::PathBuf;
use std::time::Duration;

use atm_common::subscription::{OnChange, Subscription};
use atm_common::{Error, Result};
use notify::RecursiveMode;
use notify_debouncer_full::{DebounceEventResult, new_debouncer};

/// How long a file watcher waits for a burst of changes (an atm command writes a file or two, git many) to settle.
pub const SETTLE: Duration = Duration::from_millis(300);

/// Watch `folders` (those that are there; not their subfolders), calling `on_change` once each burst of changes in
/// them has settled ([`SETTLE`]), on the watcher's thread.
///
/// # Errors
/// The watcher can't be started, or a folder can't be watched.
pub fn watch(folders: &[PathBuf], on_change: OnChange) -> Result<Subscription> {
    watch_with(folders, RecursiveMode::NonRecursive, on_change)
}

/// [`watch`], with the folders' subfolders too: a store whose records are folders of files (the reviews').
///
/// # Errors
/// The watcher can't be started, or a folder can't be watched.
pub fn watch_tree(folders: &[PathBuf], on_change: OnChange) -> Result<Subscription> {
    watch_with(folders, RecursiveMode::Recursive, on_change)
}

/// Which changed paths count, for [`watch_tree_where`]: called with every path a settled burst touched.
pub type PathFilter = std::sync::Arc<dyn Fn(&[PathBuf]) -> bool + Send + Sync>;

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
    let failed = |e: notify::Error| Error::failed(format!("watching for changes: {e}"));
    let mut watcher = new_debouncer(SETTLE, None, move |result: DebounceEventResult| {
        // Events missed: whatever changed is unknown, so it counts, whatever `keep` would say (ATM-727)
        let Ok(events) = result else {
            on_change();
            return;
        };
        if events.iter().any(|e| e.need_rescan()) {
            on_change();
            return;
        }
        let paths: Vec<PathBuf> = events
            .iter()
            .filter(|e| is_change(e))
            .flat_map(|e| e.paths.iter().cloned())
            .collect();
        if !paths.is_empty() && keep(&paths) {
            on_change();
        }
    })
    .map_err(failed)?;
    for folder in folders.iter().filter(|f| f.is_dir()) {
        watcher
            .watch(folder, RecursiveMode::Recursive)
            .map_err(failed)?;
    }
    Ok(Subscription::new(watcher))
}

fn watch_with(
    folders: &[PathBuf],
    mode: RecursiveMode,
    on_change: OnChange,
) -> Result<Subscription> {
    let failed = |e: notify::Error| Error::failed(format!("watching for changes: {e}"));
    let mut watcher = new_debouncer(SETTLE, None, move |result: DebounceEventResult| {
        // Events missed (an error, or the system's queue overflowed: a rescan) count as a change (ATM-727): a watch
        // that looks only when told mustn't miss one
        if result.is_err() || result.is_ok_and(|events| events.iter().any(|e| is_change(e))) {
            on_change();
        }
    })
    .map_err(failed)?;
    for folder in folders.iter().filter(|f| f.is_dir()) {
        watcher.watch(folder, mode).map_err(failed)?;
    }
    Ok(Subscription::new(watcher))
}

/// Whether an event changed something. Linux reports a file opened, read or closed unwritten as an event too (access),
/// and what is told reads files: git checking the ignore rules reads `.gitignore` and `.git/`, a store reads its own
/// files. Counting those, a watch would wake itself, again and again.
fn is_change(event: &notify::Event) -> bool {
    !event.kind.is_access()
}

#[cfg(test)]
mod tests;

/// Folders watched for real
#[cfg(test)]
mod integration_tests;
