//! A project's syncing, for the dashboard's sync line (ATM-1215, docs/multi-project-api.md §2.5b): atm-lib's answer,
//! none for a store that doesn't sync.

use atm_lib::workspaces::Member;
use axum::response::Response;

use super::{error_response, ok_json};

/// `GET …/projects/<p>/sync`: how the project's syncing has gone. Not cached: the store's record moves with each sync,
/// which changes no task, and the page asks again after each wait for changes.
pub(super) fn get_sync(project: &Member) -> Response {
    match project.sync() {
        Ok(answer) => ok_json(&answer, None),
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
