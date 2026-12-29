use atm_lib::workspaces::Member;
use axum::response::Response;

use super::query::Query;
use super::tasks::collection_of;
use super::{error_response, ok_json};

pub(super) fn get_task(project: &Member, key: &str, query: &Query) -> Response {
    match collection_of(query).and_then(|collection| project.task_detail(collection, key)) {
        Ok(answer) => ok_json(&answer, None),
        Err(e) => error_response(&e),
    }
}

const REVISIONS: u32 = 10;
const MAX_REVISIONS: u32 = 100;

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
