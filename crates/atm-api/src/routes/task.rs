//! One task, for the page's details and task page (ATM-1222, docs/multi-project-api.md §2.5e): atm-lib's view of it,
//! by any reference, with what the details show of the tasks it links.

use atm_lib::workspaces::Member;
use axum::response::Response;

use super::query::Query;
use super::tasks::collection_of;
use super::{error_response, ok_json};

/// `GET …/projects/<p>/tasks/<key>`: the task of the collection `?collection=` names (the tasks by default, as the
/// tasks route's) that `key` names, from its working tasks or its archive; a key that names none is `404`. Not
/// cached: the page asks again with each change atm tells of.
pub(super) fn get_task(project: &Member, key: &str, query: &Query) -> Response {
    match collection_of(query).and_then(|collection| project.task_detail(collection, key)) {
        Ok(answer) => ok_json(&answer, None),
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
