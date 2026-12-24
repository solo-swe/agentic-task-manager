//! A project's tasks as the progress tab and the activity chart read them (ATM-1232, docs/multi-project-api.md
//! §2.5i): atm-lib's history of the working tasks and of the archive.

use atm_lib::workspaces::Member;
use axum::response::Response;

use super::{error_response, ok_json};

/// `GET …/projects/<p>/history`: each task's node with what its history counts, the working tasks' and the archive's.
/// No query. Not cached, as the graph isn't: the page asks again with each change.
pub(super) fn get_history(project: &Member) -> Response {
    match project.history() {
        Ok(answer) => ok_json(&answer, None),
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
