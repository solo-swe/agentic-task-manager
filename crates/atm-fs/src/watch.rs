//! Watching folders for changes, for the stores that keep their data in files (the task store's, ATM-555; the review
//! store's, ATM-563): which settled burst of changes counts ([`burst_counts`], unit-tested), and the watcher that
//! starts the system's (`watcher`, the adapter).

use std::path::PathBuf;
use std::time::Duration;

use notify_debouncer_full::DebounceEventResult;

mod watcher;
pub use watcher::{watch, watch_tree, watch_tree_where};

/// How long a file watcher waits for a burst of changes (an atm command writes a file or two, git many) to settle.
pub const SETTLE: Duration = Duration::from_millis(300);

/// Which changed paths count, for [`watch_tree_where`]: called with every path a settled burst touched.
pub type PathFilter = std::sync::Arc<dyn Fn(&[PathBuf]) -> bool + Send + Sync>;

/// Whether a settled burst (`result`) is told. Events missed (an error, or the system's queue overflowed: a rescan)
/// count, whatever `keep` would say (ATM-727): a watch that looks only when told mustn't miss one. Otherwise, without
/// `keep`, any change counts; with it, the paths the changes touched count when `keep` says so.
fn burst_counts(result: &DebounceEventResult, keep: Option<&PathFilter>) -> bool {
    let Ok(events) = result else {
        return true;
    };
    let Some(keep) = keep else {
        return events.iter().any(|e| is_change(e));
    };
    if events.iter().any(|e| e.need_rescan()) {
        return true;
    }
    let paths: Vec<PathBuf> = events
        .iter()
        .filter(|e| is_change(e))
        .flat_map(|e| e.paths.iter().cloned())
        .collect();
    !paths.is_empty() && keep(&paths)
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
