//! What a page shows of a project, and whether it changed (ATM-767, docs/memory-growth-analysis.md §3b): a change of
//! the project's folders that leaves it the same is no change for the page. Every atm command an agent runs renews its
//! lease, rewriting the claims store; the page shows a claim's holder, not its lease's end, so a renewal alone reloads
//! nothing. The app's subscriptions are told of a project's changes through [`on_shown_change`].

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use atm_common::CoordinationRecord;
use atm_common::subscription::OnChange;
use atm_db::StoreStamp;

use crate::project::Project;

/// What the page shows of a project, cheap to read: its store's stamp, but the claims store by what it holds, the
/// leases' ends and renewals left out ([`CoordinationRecord::without_leases`]), as the page doesn't show them.
#[derive(Debug, Clone, PartialEq)]
pub struct ShownStamp {
    /// The store's stamp, without the claims store's
    pub store: StoreStamp,
    pub claims: CoordinationRecord,
}

/// What the page shows of the project at `root`; none when it can't be opened.
#[must_use]
pub fn shown_stamp(root: &Path) -> Option<ShownStamp> {
    let project = Project::open(root).ok()?;
    let store = StoreStamp {
        claims: None,
        ..project.store().stamp()
    };
    Some(ShownStamp {
        store,
        claims: project.store().read_coordination().without_leases(),
    })
}

/// `on_change`, called only when what the page shows of the project at `root` changed since the last call (or the
/// subscription's start): a lease renewed, or a file written the same, calls nothing.
#[must_use]
pub fn on_shown_change(root: PathBuf, on_change: OnChange) -> OnChange {
    let last = Mutex::new(shown_stamp(&root));
    Arc::new(move || {
        let now = shown_stamp(&root);
        let changed = {
            let mut last = last
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let changed = *last != now;
            *last = now;
            changed
        };
        if changed {
            on_change();
        }
    })
}

#[cfg(test)]
mod tests;
