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

/// How many revisions `…/changes` lists unless `?limit=` says, and the most it lists.
const REVISIONS: u32 = 10;
const MAX_REVISIONS: u32 = 100;

/// `GET …/projects/<p>/tasks/<key>/changes` (ATM-1246): the working task's latest revisions (`?limit=`, 1 to 100, 10
/// by default; `history` null where the store keeps none) and what an undo and a redo of it would do. Not cached: the
/// page asks again with each change atm tells of.
pub(super) fn get_task_changes(project: &Member, key: &str, query: &Query) -> Response {
    let text = query.parameter("limit");
    let limit = if text.is_empty() {
        std::num::NonZeroU32::new(REVISIONS)
    } else {
        text.parse::<u32>()
            .ok()
            .filter(|n| *n <= MAX_REVISIONS)
            .and_then(std::num::NonZeroU32::new)
    }
    .ok_or_else(|| {
        atm_common::Error::Invalid(format!(
            "limit: a number from 1 to {MAX_REVISIONS}, not {text}"
        ))
    });
    match limit
        .and_then(|limit| Ok((collection_of(query)?, limit)))
        .and_then(|(collection, limit)| project.task_changes(collection, key, limit))
    {
        Ok(answer) => ok_json(&answer, None),
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
