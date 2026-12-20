//! What is behind a project's lines (ADR-018 §4.8, ATM-1133, docs/multi-project-api.md §2.6a): the tasks that wrote
//! them, the reviews and rounds they went through, and the comments on them, through atm-lib, as the user.

use atm_lib::workspaces::Member;
use axum::response::Response;

use super::query::Query;
use super::{error_response, ok_json};

/// `GET …/projects/<p>/annotations?path=[&at=<commit>][&lines=<first>-<last>]`: with `lines`, each of them in full
/// (`{lines, tasks, reviews, comments}`: its task, the commits that changed it, the review rounds it went through, the
/// chains on it, and those tasks, reviews and chains named); without, every line of the file at a glance. `at` is a
/// full object ID only, as `documents?at=`. Never cached: a comment or a round anywhere changes it.
pub(super) fn get_annotations(project: &Member, query: &Query) -> Response {
    match project.annotations(
        query.parameter("path"),
        query.first("at"),
        query.first("lines"),
    ) {
        Ok(annotations) => ok_json(&annotations, None),
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
