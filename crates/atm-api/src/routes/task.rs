use atm_lib::workspaces::{Member, too_large};
use axum::http::HeaderMap;
use axum::response::Response;

use super::query::Query;
use super::tasks::collection_of;
use super::{error_response, etag, not_modified, ok_json, unchanged};

pub(super) fn get_task(
    project: &Member,
    key: &str,
    query: &Query,
    request: &HeaderMap,
) -> Response {
    let collection = match collection_of(query) {
        Ok(collection) => collection,
        Err(e) => return error_response(&e),
    };
    let stamp = &project.stamp;
    if too_large(stamp)
        && let Err(e) = project.task_detail(collection, key)
    {
        return error_response(&e);
    }
    let tag = etag(&(
        &stamp.tasks,
        &stamp.head,
        key,
        query,
        project.others_version(),
        project.copies_version(),
    ));
    if unchanged(request, &tag) {
        return not_modified(&tag, &[]);
    }
    match project.task_detail(collection, key) {
        Ok(answer) => ok_json(&answer, Some(&tag)),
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
