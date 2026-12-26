use std::path::PathBuf;
use std::time::Duration;

use notify_debouncer_full::DebounceEventResult;

mod listeners;
mod watcher;
pub use watcher::{watch, watch_tree, watch_tree_where};

/// How long a file watcher waits for a burst of changes (an atm command writes a file or two, git many) to settle.
pub const SETTLE: Duration = Duration::from_millis(300);

/// Which changed paths count, for [`watch_tree_where`]: called with every path a settled burst touched.
pub type PathFilter = std::sync::Arc<dyn Fn(&[PathBuf]) -> bool + Send + Sync>;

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

fn is_change(event: &notify::Event) -> bool {
    !event.kind.is_access()
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod integration_tests;
