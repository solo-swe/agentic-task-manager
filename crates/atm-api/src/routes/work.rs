//! A project's agent work as the Agents tab draws it (ATM-1231, docs/multi-project-api.md §2.5g): atm-lib's work of
//! the working tasks and of the archive.

use atm_lib::workspaces::Member;
use axum::response::Response;

use super::{error_response, ok_json};

/// `GET …/projects/<p>/work`: each task that holds work, its node with its work, the working tasks' and the archive's.
/// No query. Not cached, as the graph isn't: the page asks again with each change.
pub(super) fn get_work(project: &Member) -> Response {
    match project.work() {
        Ok(answer) => ok_json(&answer, None),
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
