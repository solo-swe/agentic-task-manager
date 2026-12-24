use atm_lib::workspaces::Member;
use axum::response::Response;

use super::query::Query;
use super::tasks::{collection_of, task_filters};
use super::{error_response, ok_json};

pub(super) fn get_tally(project: &Member, query: &Query) -> Response {
    let answer = collection_of(query)
        .and_then(|collection| project.tallies(collection, &task_filters(query)?));
    match answer {
        Ok(answer) => ok_json(&answer, None),
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
