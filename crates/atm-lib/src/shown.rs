use std::sync::{Arc, Mutex};

use atm_common::CoordinationRecord;
use atm_common::subscription::OnChange;
use atm_db::StoreStamp;

use crate::project::Project;

/// What the page shows of a project, cheap to read: its stamp without the claims' revision, and its local record by
/// what it holds, the leases' ends and renewals left out ([`CoordinationRecord::without_leases`]), as the page doesn't
/// show them.
#[derive(Debug, Clone, PartialEq)]
pub struct ShownStamp {
    /// The project's stamp, without the claims' revision (a renewed lease moves it)
    pub store: StoreStamp,
    pub claims: CoordinationRecord,
}

/// What the page shows of `project`.
#[must_use]
pub fn shown_stamp(project: &Project) -> ShownStamp {
    ShownStamp {
        store: StoreStamp {
            claims: None,
            ..project.stamp()
        },
        claims: project.local_record().read().without_leases(),
    }
}

/// `on_change`, called only when what the page shows of the project `open` opens (none: it can't be) changed since
/// the last call (or the subscription's start): a lease renewed, or data written the same, calls nothing.
#[must_use]
pub fn on_shown_change(
    open: impl Fn() -> Option<Project> + Send + Sync + 'static,
    on_change: OnChange,
) -> OnChange {
    let shown = move || open().as_ref().map(shown_stamp);
    let last = Mutex::new(shown());
    Arc::new(move || {
        let now = shown();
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
