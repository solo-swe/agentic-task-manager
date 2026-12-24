//! A project's tasks as the dependency graph draws them (ATM-1224, docs/multi-project-api.md §2.5f): atm-lib's graph
//! of the working tasks and of the archive.

use atm_lib::workspaces::Member;
use axum::response::Response;

use super::{error_response, ok_json};

/// `GET …/projects/<p>/graph`: each task's node (what the graph and its filters read of its view), the working tasks'
/// and the archive's. No query. Not cached, as the tally isn't: the page asks again with each change.
pub(super) fn get_graph(project: &Member) -> Response {
    match project.graph() {
        Ok(answer) => ok_json(&answer, None),
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
