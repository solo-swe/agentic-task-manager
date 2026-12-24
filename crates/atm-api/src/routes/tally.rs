//! A project's tasks counted, for the page's header, scope bar and filters (ATM-1221, docs/multi-project-api.md §2.5d):
//! atm-lib's tally of the working tasks and of the archive.

use atm_lib::workspaces::Member;
use axum::response::Response;

use super::query::Query;
use super::tasks::collection_of;
use super::{error_response, ok_json};

/// `GET …/projects/<p>/tally`: the tasks of the collection `?collection=` names (the tasks by default, as the tasks
/// route's) by sprint and kind, and the values each filter offers. Not cached, as the stats aren't: the page asks again
/// on each load.
pub(super) fn get_tally(project: &Member, query: &Query) -> Response {
    match collection_of(query).and_then(|collection| project.tallies(collection)) {
        Ok(answer) => ok_json(&answer, None),
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
